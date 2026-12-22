package release

import (
	"context"
	"crypto/rand"
	"encoding/json"
	"net/http"
	"strings"
	"unicode/utf8"

	"github.com/jackc/pgx/v5"
)

const accountSummarySQL = `SELECT json_build_object(
 'id',a.id,'display_name',a.display_name,'username',c.username,'email',c.email,'active',a.active,
 'email_verified',c.email_verified_at IS NOT NULL,'invite_pending',COALESCE(c.invite_pending,false),
 'mfa_enrolled',c.totp_key IS NOT NULL,'revision',a.revision,
 'roles',ARRAY(SELECT role FROM account_roles WHERE account_id=a.id ORDER BY role),
 'web_sessions',(SELECT count(*) FROM web_sessions WHERE account_id=a.id AND expires_at>now()),
 'native_sessions',(SELECT count(*) FROM native_sessions WHERE account_id=a.id AND expires_at>now()),
 'support_active', EXISTS(SELECT FROM support_grants WHERE account_id=a.id AND revoked_at IS NULL AND starts_at<=now() AND (ends_at>now() OR ends_at IS NULL)),
 'support_until',(SELECT CASE WHEN bool_or(ends_at IS NULL) THEN NULL ELSE max(ends_at) END FROM support_grants WHERE account_id=a.id AND revoked_at IS NULL AND starts_at<=now() AND (ends_at>now() OR ends_at IS NULL))
 ) AS item,a.revision FROM accounts a LEFT JOIN local_credentials c ON c.account_id=a.id`

func (s *Service) readAccounts(w http.ResponseWriter, r *http.Request, id string, p principal) {
	ctx := r.Context()
	if id != "" {
		var item json.RawMessage
		var rev int64
		if err := s.DB.QueryRow(ctx, accountSummarySQL+" WHERE a.id=$1 AND a.issuer=$2", id, p.Issuer).Scan(&item, &rev); err != nil {
			dbFail(w, err)
			return
		}
		w.Header().Set("ETag", etag(rev))
		reply(w, 200, data{"data": item})
		return
	}
	query := strings.TrimSpace(r.URL.Query().Get("q"))
	if len(query) > 254 {
		fail(w, 400)
		return
	}
	rows, err := s.DB.Query(ctx, "SELECT item FROM ("+accountSummarySQL+`
 WHERE a.issuer=$1 AND ($2='' OR strpos(lower(a.display_name),lower($2))>0
 OR strpos(c.username,lower($2))>0 OR c.email=lower($2) OR a.id::text=$2)
 ORDER BY a.display_name,a.id LIMIT 100) AS listed`, p.Issuer, query)
	if err != nil {
		dbFail(w, err)
		return
	}
	list, err := pgx.CollectRows(rows, pgx.RowTo[json.RawMessage])
	if err != nil {
		dbFail(w, err)
		return
	}
	reply(w, 200, data{"data": list, "email_enabled": s.accountMail != nil})
}

type accountChange struct {
	id, action, emailPurpose, emailAddress string
	revision                               int64
	status                                 int
}

func changeAccount(ctx context.Context, tx pgx.Tx, p principal, id, match, action, name, username, address string, active *bool, mailEnabled bool) (accountChange, error) {
	reject := func(status int) (accountChange, error) { return accountChange{status: status}, nil }
	if p.Issuer != localIssuer {
		return reject(403)
	}
	if _, err := tx.Exec(ctx, "LOCK TABLE account_roles IN EXCLUSIVE MODE"); err != nil {
		return accountChange{}, err
	}
	var operatorActive bool
	err := tx.QueryRow(ctx, `SELECT EXISTS(SELECT FROM accounts a JOIN account_roles r ON a.id=r.account_id WHERE a.id=$1 AND a.active AND r.role='admin')`, p.ID).Scan(&operatorActive)
	if err != nil {
		return accountChange{}, err
	}
	if !operatorActive {
		return reject(403)
	}

	name = strings.TrimSpace(name)
	if id == "" {
		username = strings.ToLower(strings.TrimSpace(username))
		email, valid := accountEmail(address)
		if action != "invite" || !usernamePattern.MatchString(username) || !valid || utf8.RuneCountInString(name) > 80 {
			return reject(422)
		}
		if !mailEnabled {
			return reject(503)
		}
		if name == "" {
			name = username
		}
		var conflict bool
		if err := tx.QueryRow(ctx, "SELECT EXISTS(SELECT FROM local_credentials WHERE email=$1 AND (invite_pending OR email_verified_at IS NOT NULL))", email).Scan(&conflict); err != nil {
			return accountChange{}, err
		}
		if conflict {
			return reject(409)
		}
		// The invited user chooses their password after proving email ownership.
		salt, unused := make([]byte, 16), make([]byte, 32)
		rand.Read(salt)
		rand.Read(unused)
		err = tx.QueryRow(ctx, `WITH invited AS (
 INSERT INTO accounts(issuer,subject,display_name) VALUES($1,$2,$3) RETURNING id
) INSERT INTO local_credentials(account_id,username,salt,password_hash,email,invite_pending)
 SELECT id,$2,$4,$5,$6,true FROM invited RETURNING account_id`, localIssuer, username, name, salt, unused, email).Scan(&id)
		return accountChange{id: id, action: "account.invited", status: 201, revision: 1, emailPurpose: "invite", emailAddress: email}, err
	}

	if action == "delete" {
		if id == p.ID {
			return reject(409)
		}
		if _, err = tx.Exec(ctx, "SELECT revision FROM operations FOR UPDATE"); err != nil {
			return accountChange{}, err
		}
	}
	var email string
	var verified, pending, mfa bool
	err = tx.QueryRow(ctx, `SELECT COALESCE(email,''),email_verified_at IS NOT NULL,invite_pending,totp_key IS NOT NULL
 FROM local_credentials WHERE account_id=$1 FOR UPDATE`, id).Scan(&email, &verified, &pending, &mfa)
	if err != nil {
		return accountChange{}, err
	}
	var revision int64
	var enabled, staff bool
	err = tx.QueryRow(ctx, `SELECT active,revision, EXISTS(SELECT FROM account_roles WHERE account_id=a.id AND role='admin')
 FROM accounts a WHERE id=$1 AND issuer=$2 FOR NO KEY UPDATE OF a`, id, p.Issuer).Scan(&enabled, &revision, &staff)
	if err != nil {
		return accountChange{}, err
	}
	if match != etag(revision) {
		return reject(412)
	}
	res := accountChange{id: id, revision: revision + 1, status: 200}
	switch action {
	case "delete":
		if err = revokeAllSessions(ctx, tx, id); err != nil {
			return accountChange{}, err
		}
		if _, err = tx.Exec(ctx, "DELETE FROM account_roles WHERE account_id=$1", id); err != nil {
			return accountChange{}, err
		}
		if _, err = tx.Exec(ctx, "DELETE FROM local_credentials WHERE account_id=$1", id); err != nil {
			return accountChange{}, err
		}
		if _, err = tx.Exec(ctx, `WITH revoked AS (
 UPDATE support_grants SET revoked_at=now() WHERE account_id=$1 AND revoked_at IS NULL RETURNING id
) UPDATE operations SET revision=revision+1 WHERE EXISTS(SELECT FROM revoked)`, id); err != nil {
			return accountChange{}, err
		}
		// Keep the anonymized ID so audit and published releases retain their references.
		_, err = tx.Exec(ctx, `UPDATE accounts SET issuer='zoku:deleted',subject=id::text,
display_name='Akun dihapus',active=false,revision=$2 WHERE id=$1`, id, res.revision)
		res.action = "account.deleted"
		return res, err
	case "edit":
		if name == "" || utf8.RuneCountInString(name) > 80 || active == nil {
			return reject(422)
		}
		if !*active && enabled {
			var otherAdmin bool
			if err := tx.QueryRow(ctx, `SELECT EXISTS(SELECT FROM accounts a JOIN account_roles r ON r.account_id=a.id
JOIN local_credentials c ON c.account_id=a.id WHERE a.id<>$1 AND a.active AND a.issuer=$2
AND r.role='admin' AND (c.totp_key IS NOT NULL OR
 ($3 AND NOT c.invite_pending AND (c.email IS NULL OR c.email_verified_at IS NOT NULL))))`,
				id, p.Issuer, localPanelPasswordOnly(siteOrigin("PANEL"))).Scan(&otherAdmin); err != nil {
				return accountChange{}, err
			}
			if !otherAdmin {
				return reject(409)
			}
			if err = revokeAllSessions(ctx, tx, id); err != nil {
				return accountChange{}, err
			}
			if _, err = tx.Exec(ctx, "DELETE FROM account_email_tokens WHERE account_id=$1", id); err != nil {
				return accountChange{}, err
			}
		}
		_, err = tx.Exec(ctx, "UPDATE accounts SET display_name=$2,active=$3 WHERE id=$1", id, name, *active)
		res.action = "account.updated"
	case "revoke-sessions":
		err = revokeAllSessions(ctx, tx, id)
		res.action = "account.sessions_revoked"
	case "send-invite", "send-reset", "setup-mfa":
		if !mailEnabled {
			return reject(503)
		}
		if !enabled || email == "" {
			return reject(409)
		}
		res.emailAddress = email
		switch action {
		case "send-invite":
			if !pending {
				return reject(409)
			}
			res.action, res.emailPurpose = "account.invite_requested", "invite"
		case "send-reset":
			if !verified {
				return reject(409)
			}
			res.action, res.emailPurpose = "account.reset_requested", "reset"
		case "setup-mfa":
			if !verified || !staff || mfa {
				return reject(409)
			}
			res.action, res.emailPurpose = "account.mfa_setup_requested", "staff-mfa"
		}
	default:
		return reject(422)
	}
	if err == nil {
		_, err = tx.Exec(ctx, "UPDATE accounts SET revision=$2 WHERE id=$1", id, res.revision)
	}
	return res, err
}

func revokeAllSessions(ctx context.Context, tx pgx.Tx, id string) error {
	for _, q := range []string{
		"DELETE FROM account_login_challenges WHERE account_id=$1",
		"DELETE FROM device_requests WHERE account_id=$1",
		"DELETE FROM native_sessions WHERE account_id=$1",
		"DELETE FROM web_sessions WHERE account_id=$1",
	} {
		if _, err := tx.Exec(ctx, q, id); err != nil {
			return err
		}
	}
	return nil
}

func revokeStaffSessions(ctx context.Context, tx pgx.Tx, id string) error {
	for _, q := range []string{
		"DELETE FROM device_requests WHERE account_id=$1 AND audience='cli'",
		"DELETE FROM native_sessions WHERE account_id=$1 AND audience='cli'",
		"DELETE FROM web_sessions WHERE account_id=$1 AND authenticated_at IS NOT NULL",
		"DELETE FROM account_email_tokens WHERE account_id=$1 AND purpose='staff-mfa'",
	} {
		if _, err := tx.Exec(ctx, q, id); err != nil {
			return err
		}
	}
	return nil
}

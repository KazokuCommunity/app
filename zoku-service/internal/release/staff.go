package release

import (
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"
)

func (s *Service) manage(w http.ResponseWriter, r *http.Request) {
	ctx := r.Context()
	var p principal
	var code int
	if auth := r.Header.Get("Authorization"); auth != "" {
		p, code = s.bearer(ctx, auth)
	} else {
		app, ok := siteFor(r)
		if !ok || !app.panel {
			fail(w, 403)
			return
		}
		p, code = s.browser(r, app)
	}
	if code != 0 {
		fail(w, code)
		return
	}
	resource := strings.Split(strings.TrimPrefix(r.URL.Path, "/api/v1/staff/"), "/")[0]
	if !p.canPanel() {
		fail(w, 403)
		return
	}
	id := r.PathValue("id")
	if id != "" && !validID(id) {
		fail(w, 400)
		return
	}
	if r.Method == "GET" || r.Method == "HEAD" {
		s.readStaff(w, r, resource, id, p)
		return
	}
	if resource == "accounts" && time.Since(*p.AuthTime) > 5*time.Minute {
		fail(w, 403)
		return
	}
	key := r.Header.Get("Idempotency-Key")
	if !validID(key) {
		fail(w, 400)
		return
	}
	rev := r.Header.Get("If-Match")
	if id != "" && rev == "" {
		fail(w, 428)
		return
	}
	body, e := io.ReadAll(http.MaxBytesReader(w, r.Body, 4096))
	if e != nil {
		fail(w, 413)
		return
	}
	var in struct {
		Name, Reason            string
		Username, Email, Action string
		Confirm                 string
		Active                  *bool
		Roles                   []string
	}
	dec := json.NewDecoder(strings.NewReader(string(body)))
	dec.DisallowUnknownFields()
	if dec.Decode(&in) != nil || dec.Decode(new(any)) != io.EOF {
		fail(w, 400)
		return
	}
	in.Reason = strings.TrimSpace(in.Reason)
	if (id != "" || resource == "accounts") && (in.Reason == "" || len([]rune(in.Reason)) > 240) {
		fail(w, 422)
		return
	}
	if resource == "accounts" {
		if (r.Method == "PATCH" && in.Action != "edit") ||
			(r.Method == "POST" && id == "" && in.Action != "invite") ||
			(r.Method == "POST" && id != "" && (in.Action == "edit" || in.Action == "invite")) {
			fail(w, 422)
			return
		}
		if in.Action == "delete" && in.Confirm != "HAPUS" {
			fail(w, 422)
			return
		}
		switch in.Action {
		case "invite", "send-invite", "send-reset", "setup-mfa":
			if !s.limitAuth(w, r, "admin:account-mail:"+p.ID, 20) {
				return
			}
		}
	}
	tx, e := s.DB.Begin(ctx)
	if e != nil {
		fail(w, 503)
		return
	}
	defer tx.Rollback(ctx)
	route := r.Method + " " + r.URL.Path
	hash := fmt.Sprintf("%x", digest(rev+"\n"+string(body)))
	if _, e = tx.Exec(ctx, "SELECT pg_advisory_xact_lock(hashtextextended($1,0))", p.ID+key); e != nil {
		fail(w, 503)
		return
	}
	var old string
	var result json.RawMessage
	e = tx.QueryRow(ctx, "SELECT digest,status,result FROM request_results WHERE actor=$1 AND route=$2 AND key=$3", p.ID, route, key).Scan(&old, &code, &result)
	if e == nil {
		if old != hash {
			fail(w, 409)
			return
		}
		reply(w, code, result)
		return
	}
	if !errors.Is(e, pgx.ErrNoRows) {
		fail(w, 503)
		return
	}
	action := ""
	e = nil
	var version int64 = 1
	code = 200
	emailPurpose, emailAddress := "", ""
	if r.Method != "PUT" {
		change, err := changeAccount(ctx, tx, p, id, rev, in.Action, in.Name, in.Username, in.Email, in.Active, s.accountMail != nil)
		if err != nil {
			dbFail(w, err)
			return
		}
		if change.status >= 400 {
			fail(w, change.status)
			return
		}
		id, version, code, action = change.id, change.revision, change.status, change.action
		emailPurpose, emailAddress = change.emailPurpose, change.emailAddress
	} else {
		switch r.Method {
		case "PUT":
			if in.Roles == nil || len(in.Roles) > 1 || len(in.Roles) == 1 && in.Roles[0] != "admin" {
				fail(w, 422)
				return
			}
			if _, e = tx.Exec(ctx, "LOCK TABLE account_roles IN EXCLUSIVE MODE"); e != nil {
				fail(w, 503)
				return
			}
			var admin bool
			if tx.QueryRow(ctx, "SELECT EXISTS(SELECT FROM account_roles JOIN accounts ON id=account_id WHERE account_id=$1 AND role='admin' AND active)", p.ID).Scan(&admin) != nil || !admin {
				fail(w, 403)
				return
			}
			var before []string
			e = tx.QueryRow(ctx, "SELECT revision,ARRAY(SELECT role FROM account_roles WHERE account_id=$1 ORDER BY role) FROM accounts WHERE id=$1 AND issuer=$2 AND active FOR UPDATE", id, p.Issuer).Scan(&version, &before)
			if e != nil {
				dbFail(w, e)
				return
			}
			if rev != etag(version) {
				fail(w, 412)
				return
			}
			action = "roles.changed"
			in.Reason = fmt.Sprintf("%v → %v · %s", before, in.Roles, in.Reason)
			_, e = tx.Exec(ctx, "DELETE FROM account_roles WHERE account_id=$1", id)
			if e == nil {
				_, e = tx.Exec(ctx, "INSERT INTO account_roles SELECT $1,unnest($2::text[])", id, in.Roles)
			}
			if e == nil {
				e = tx.QueryRow(ctx, `SELECT EXISTS(SELECT FROM account_roles JOIN accounts ON id=account_id
LEFT JOIN local_credentials c USING(account_id)
WHERE role='admin' AND active AND issuer=$1 AND ($1<>$2 OR c.totp_key IS NOT NULL OR
 ($3 AND NOT c.invite_pending AND (c.email IS NULL OR c.email_verified_at IS NOT NULL))))`,
					p.Issuer, localIssuer, localPanelPasswordOnly(siteOrigin("PANEL"))).Scan(&admin)
			}
			if e == nil && !admin {
				fail(w, 409)
				return
			}
			version++
			if e == nil {
				_, e = tx.Exec(ctx, "UPDATE accounts SET revision=$2 WHERE id=$1", id, version)
			}
			if e == nil {
				e = revokeStaffSessions(ctx, tx, id)
			}
		}
	}
	if e != nil {
		dbFail(w, e)
		return
	}
	result, _ = json.Marshal(data{"data": data{"id": id, "revision": version}})
	_, e = tx.Exec(ctx, "INSERT INTO audit_events(actor,action,target,request_id,reason) VALUES($1,$2,$3,$4,$5)", p.ID, action, id, w.Header().Get("X-Request-ID"), in.Reason)
	if e == nil {
		_, e = tx.Exec(ctx, "INSERT INTO request_results VALUES($1,$2,$3,$4,$5,$6)", p.ID, route, key, hash, code, result)
	}
	if e == nil {
		e = tx.Commit(ctx)
	}
	if e != nil {
		dbFail(w, e)
		return
	}
	if emailPurpose != "" && !s.queueEmail(emailPurpose, id, emailAddress) {
		reply(w, code, data{"data": data{"id": id, "revision": version, "mail_queued": false}})
		return
	}
	reply(w, code, result)
}

func etag(v int64) string { return fmt.Sprintf("\"%d\"", v) }
func dbFail(w http.ResponseWriter, e error) {
	var pg *pgconn.PgError
	switch {
	case errors.Is(e, pgx.ErrNoRows):
		fail(w, 404)
	case errors.As(e, &pg) && pg.Code == "23505":
		fail(w, 409)
	default:
		fail(w, 503)
	}
}
func (s *Service) readStaff(w http.ResponseWriter, r *http.Request, resource, id string, p principal) {
	if resource == "accounts" {
		s.readAccounts(w, r, id, p)
		return
	}
	ctx := r.Context()
	q := r.URL.Query()
	for _, field := range []string{"from", "until"} {
		if value := q.Get(field); value != "" {
			if _, err := time.Parse(time.RFC3339, value); err != nil {
				fail(w, 400)
				return
			}
		}
	}
	rows, e := s.DB.Query(ctx, `SELECT row_to_json(a) FROM audit_events a WHERE ($1='' OR target=$1) AND ($2='' OR actor=$2) AND ($3='' OR action=$3) AND created_at>=COALESCE(NULLIF($4,'')::timestamptz,'-infinity') AND created_at<COALESCE(NULLIF($5,'')::timestamptz,'infinity') ORDER BY id DESC LIMIT 100`, q.Get("target"), q.Get("actor"), q.Get("action"), q.Get("from"), q.Get("until"))
	if e != nil {
		dbFail(w, e)
		return
	}
	list, e := pgx.CollectRows(rows, pgx.RowTo[json.RawMessage])
	if e != nil {
		dbFail(w, e)
		return
	}
	reply(w, 200, data{"data": list})
}

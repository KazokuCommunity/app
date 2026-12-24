package release

import (
	"context"
	"crypto/rand"
	"encoding/base32"
	"errors"
	"fmt"
	"strings"
	"unicode/utf8"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"
)

// Fungsi di berkas ini dipakai zokuManage. Yang memanggilnya sudah memegang server,
// jadi tidak ada sesi yang diperiksa; tiap perubahan tetap dicatat di audit.

type OperatorAccount struct {
	ID, Username, Email                    string
	Admin, Active, Verified, Authenticator bool
}

func (s *Service) OperatorAccounts(ctx context.Context) ([]OperatorAccount, error) {
	rows, _ := s.DB.Query(ctx, `SELECT a.id::text,c.username,coalesce(c.email,''),
 EXISTS(SELECT FROM account_roles WHERE account_id=a.id AND role='admin') AS admin,a.active,c.email_verified_at IS NOT NULL,c.totp_key IS NOT NULL
 FROM accounts a JOIN local_credentials c ON c.account_id=a.id WHERE a.issuer=$1 ORDER BY admin DESC,c.username LIMIT 1000`, localIssuer)
	return pgx.CollectRows(rows, pgx.RowToStructByPos[OperatorAccount])
}

func operatorAudit(ctx context.Context, tx pgx.Tx, action, id string) error {
	_, err := tx.Exec(ctx, "INSERT INTO audit_events(actor,action,target,request_id,reason) VALUES('operator',$1,$2,gen_random_uuid()::text,'lewat zokuManage')", action, id)
	if err == nil {
		_, err = tx.Exec(ctx, "UPDATE accounts SET revision=revision+1 WHERE id=$1", id)
	}
	return err
}

func newPassword(password string) (salt, hash []byte, err error) {
	if !validAccountPassword(password) {
		return nil, nil, fmt.Errorf("kata sandi minimal %d karakter", minAccountPasswordLength)
	}
	salt = make([]byte, 16)
	_, _ = rand.Read(salt)
	return salt, passwordHash(password, salt), nil
}

// MakeAdmin membuat akun admin, atau menjadikan akun yang sudah ada sebagai admin.
// Untuk akun yang sudah ada, email dan kata sandi kosong berarti tidak diubah.
// Emailnya dianggap terverifikasi, karena operator server sudah menjaminnya.
// Kunci autentikator selalu baru dan hanya dikembalikan di sini.
func (s *Service) MakeAdmin(ctx context.Context, username, email, password string) (string, error) {
	username = strings.ToLower(strings.TrimSpace(username))
	if !usernamePattern.MatchString(username) {
		return "", errors.New("nama pengguna 3 sampai 32 karakter: huruf kecil, angka, titik, strip, atau garis bawah")
	}
	if email != "" {
		var ok bool
		if email, ok = accountEmail(email); !ok {
			return "", errors.New("alamat email tidak valid")
		}
	}
	var salt, hash []byte
	var err error
	if password != "" {
		if salt, hash, err = newPassword(password); err != nil {
			return "", err
		}
	}
	key := make([]byte, 20)
	_, _ = rand.Read(key)
	err = pgx.BeginFunc(ctx, s.DB, func(tx pgx.Tx) error {
		if _, err := tx.Exec(ctx, "LOCK TABLE account_roles IN EXCLUSIVE MODE"); err != nil {
			return err
		}
		var id string
		var active bool
		err := tx.QueryRow(ctx, `SELECT a.id,a.active FROM local_credentials c JOIN accounts a ON a.id=c.account_id WHERE c.username=$1 AND a.issuer=$2 FOR UPDATE OF c`,
			username, localIssuer).Scan(&id, &active)
		switch {
		case errors.Is(err, pgx.ErrNoRows):
			if hash == nil {
				return errors.New("akun baru memerlukan kata sandi")
			}
			if err = tx.QueryRow(ctx, `WITH account AS (INSERT INTO accounts(issuer,subject,display_name) VALUES($1,$2,$2) RETURNING id)
INSERT INTO local_credentials(account_id,username,salt,password_hash) SELECT id,$2,$3,$4 FROM account RETURNING account_id`, localIssuer, username, salt, hash).Scan(&id); err != nil {
				return err
			}
		case err != nil:
			return err
		case !active:
			return errors.New("akun ini dinonaktifkan; aktifkan dulu lewat Panel")
		case hash != nil:
			if _, err = tx.Exec(ctx, "UPDATE local_credentials SET salt=$2,password_hash=$3 WHERE account_id=$1", id, salt, hash); err != nil {
				return err
			}
		}
		if _, err = tx.Exec(ctx, `UPDATE local_credentials SET email=coalesce(NULLIF($2,''),email),
 email_verified_at=CASE WHEN coalesce(NULLIF($2,''),email) IS NULL THEN NULL ELSE coalesce(email_verified_at,now()) END,
 invite_pending=false,totp_key=$3,last_totp_step=-1 WHERE account_id=$1`, id, email, key); err != nil {
			return err
		}
		if _, err = tx.Exec(ctx, "INSERT INTO account_roles VALUES($1,'admin') ON CONFLICT DO NOTHING", id); err != nil {
			return err
		}
		if err = revokeAllSessions(ctx, tx, id); err != nil {
			return err
		}
		if _, err = tx.Exec(ctx, "DELETE FROM account_email_tokens WHERE account_id=$1", id); err != nil {
			return err
		}
		return operatorAudit(ctx, tx, "account.admin_granted", id)
	})
	var pg *pgconn.PgError
	if errors.As(err, &pg) && pg.Code == "23505" {
		return "", errors.New("email ini sudah dipakai akun lain")
	}
	if err != nil {
		return "", err
	}
	return base32.StdEncoding.WithPadding(base32.NoPadding).EncodeToString(key), nil
}

func (s *Service) RevokeAdmin(ctx context.Context, id string) error {
	return pgx.BeginFunc(ctx, s.DB, func(tx pgx.Tx) error { return revokeAdmin(ctx, tx, id) })
}

func revokeAdmin(ctx context.Context, tx pgx.Tx, id string) error {
	if _, err := tx.Exec(ctx, "LOCK TABLE account_roles IN EXCLUSIVE MODE"); err != nil {
		return err
	}
	var other bool
	if err := tx.QueryRow(ctx, `SELECT EXISTS(SELECT FROM account_roles r JOIN accounts a ON a.id=r.account_id JOIN local_credentials c ON c.account_id=a.id
 WHERE r.role='admin' AND a.active AND c.totp_key IS NOT NULL AND a.id<>$1)`, id).Scan(&other); err != nil {
		return err
	}
	if !other {
		return errors.New("ini admin terakhir; buat admin lain dulu")
	}
	if _, err := tx.Exec(ctx, "DELETE FROM account_roles WHERE account_id=$1 AND role='admin'", id); err != nil {
		return err
	}
	if err := revokeStaffSessions(ctx, tx, id); err != nil {
		return err
	}
	return operatorAudit(ctx, tx, "account.admin_revoked", id)
}

// SetAccountPassword mengganti kata sandi dan mengeluarkan akun dari semua perangkat.
func (s *Service) SetAccountPassword(ctx context.Context, id, password string) error {
	salt, hash, err := newPassword(password)
	if err != nil {
		return err
	}
	return pgx.BeginFunc(ctx, s.DB, func(tx pgx.Tx) error {
		if tag, err := tx.Exec(ctx, "UPDATE local_credentials SET salt=$2,password_hash=$3 WHERE account_id=$1", id, salt, hash); err != nil || tag.RowsAffected() != 1 {
			return errors.Join(err, errors.New("kata sandi belum diganti"))
		}
		if err := revokeAllSessions(ctx, tx, id); err != nil {
			return err
		}
		return operatorAudit(ctx, tx, "account.password_set", id)
	})
}

// Connections adalah isian publik yang juga bisa diubah dari Panel.
type Connections struct{ Address, Discord, Maintenance string }

func (s *Service) Connections(ctx context.Context) (c Connections, err error) {
	err = s.DB.QueryRow(ctx, "SELECT game_status_addr,discord_invite,maintenance_message FROM operations").Scan(&c.Address, &c.Discord, &c.Maintenance)
	return
}

func (s *Service) SetConnections(ctx context.Context, address, discord, maintenance string) error {
	address, valid := gameAddress(address)
	if !valid {
		return errors.New("alamat server Minecraft tidak valid; contoh: play.example.net atau 192.168.1.5:25565")
	}
	invite := discordInvite(discord)
	if strings.TrimSpace(discord) != "" && invite == "" {
		return errors.New("undangan Discord harus seperti https://discord.gg/kode")
	}
	maintenance = strings.TrimSpace(maintenance)
	if utf8.RuneCountInString(maintenance) > 240 {
		return errors.New("pesan pemeliharaan paling panjang 240 karakter")
	}
	return pgx.BeginFunc(ctx, s.DB, func(tx pgx.Tx) error {
		if _, err := tx.Exec(ctx, "UPDATE operations SET game_status_addr=$1,discord_invite=$2,maintenance_message=$3,revision=revision+1", address, invite, maintenance); err != nil {
			return err
		}
		_, err := tx.Exec(ctx, "INSERT INTO audit_events(actor,action,target,request_id,reason) VALUES('operator','operations.connections','kazoku',gen_random_uuid()::text,'lewat zokuManage')")
		return err
	})
}

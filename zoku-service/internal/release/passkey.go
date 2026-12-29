package release

import (
	"context"
	"encoding/hex"
	"encoding/json"
	"errors"
	"io"
	"log"
	"net/http"
	"net/url"
	"strings"
	"time"
	"unicode/utf8"

	"github.com/go-webauthn/webauthn/protocol"
	"github.com/go-webauthn/webauthn/webauthn"
	"github.com/jackc/pgx/v5"
)

// Passkey hanya untuk admin di ZokuPanel. Verifikasi pengguna (sidik jari, wajah, atau PIN)
// diwajibkan, jadi satu passkey menggantikan kata sandi sekaligus kode autentikator.
const (
	passkeyCookie  = "__Host-zoku-passkey"
	passkeySeconds = 300
	passkeyLimit   = 10
)

type passkeyUser struct {
	id          []byte
	name, label string
	keys        []webauthn.Credential
}

func (u passkeyUser) WebAuthnID() []byte                         { return u.id }
func (u passkeyUser) WebAuthnName() string                       { return u.name }
func (u passkeyUser) WebAuthnDisplayName() string                { return u.label }
func (u passkeyUser) WebAuthnCredentials() []webauthn.Credential { return u.keys }

func passkeyParty(origin string) (*webauthn.WebAuthn, error) {
	u, err := url.Parse(origin)
	if err != nil {
		return nil, err
	}
	return webauthn.New(&webauthn.Config{RPID: u.Hostname(), RPDisplayName: "ZokuPanel", RPOrigins: []string{origin}})
}

type rowQuerier interface {
	Query(context.Context, string, ...any) (pgx.Rows, error)
	QueryRow(context.Context, string, ...any) pgx.Row
}

// passkeyAdmin memuat admin aktif beserta passkey-nya.
func passkeyAdmin(ctx context.Context, db rowQuerier, id string) (passkeyUser, error) {
	user := passkeyUser{id: []byte(id)}
	err := db.QueryRow(ctx, `SELECT c.username,a.display_name FROM local_credentials c JOIN accounts a ON a.id=c.account_id
WHERE a.id=$1 AND a.active AND EXISTS(SELECT FROM account_roles WHERE account_id=a.id AND role='admin')`, id).Scan(&user.name, &user.label)
	if err != nil {
		return user, err
	}
	rows, err := db.Query(ctx, "SELECT credential FROM passkeys WHERE account_id=$1", id)
	if err != nil {
		return user, err
	}
	user.keys, err = pgx.CollectRows(rows, func(row pgx.CollectableRow) (key webauthn.Credential, err error) {
		var text []byte
		if err = row.Scan(&text); err == nil {
			err = json.Unmarshal(text, &key)
		}
		return
	})
	return user, err
}

func (s *Service) savePasskeyChallenge(w http.ResponseWriter, r *http.Request, account *string, session *webauthn.SessionData) bool {
	text, err := json.Marshal(session)
	token := random()
	if err == nil {
		_, err = s.DB.Exec(r.Context(), `WITH expired AS (DELETE FROM passkey_challenges WHERE expires_at<=now())
INSERT INTO passkey_challenges(digest,account_id,session,expires_at) VALUES($1,$2,$3,now()+make_interval(secs=>$4))`, digest(token), account, text, passkeySeconds)
	}
	if err != nil {
		fail(w, 503)
		return false
	}
	cookie(w, passkeyCookie, token, passkeySeconds)
	return true
}

// takePasskeyChallenge menghapus tantangan, sehingga jawaban yang sama tidak bisa dipakai dua kali.
func takePasskeyChallenge(w http.ResponseWriter, r *http.Request, tx pgx.Tx, account *string) (session webauthn.SessionData, err error) {
	c, err := r.Cookie(passkeyCookie)
	if err != nil {
		return session, pgx.ErrNoRows
	}
	cookie(w, passkeyCookie, "", -1)
	var text []byte
	err = tx.QueryRow(r.Context(), "DELETE FROM passkey_challenges WHERE digest=$1 AND account_id IS NOT DISTINCT FROM $2 AND expires_at>now() RETURNING session", digest(c.Value), account).Scan(&text)
	if err == nil {
		err = json.Unmarshal(text, &session)
	}
	return
}

func passkeySite(w http.ResponseWriter, r *http.Request) (site, *webauthn.WebAuthn, bool) {
	app, ok := siteFor(r)
	if !ok || !app.panel {
		fail(w, 404)
		return app, nil, false
	}
	party, err := passkeyParty(app.origin)
	if err != nil {
		failCode(w, 503, "passkey_unavailable")
		return app, nil, false
	}
	return app, party, true
}

func (s *Service) passkeyLoginStart(w http.ResponseWriter, r *http.Request) {
	app, party, ok := passkeySite(w, r)
	if !ok {
		return
	}
	if r.Header.Get("Origin") != app.origin {
		fail(w, 403)
		return
	}
	if !s.limitAuth(w, r, "passkey:start", 300) {
		return
	}
	options, session, err := party.BeginDiscoverableLogin(webauthn.WithUserVerification(protocol.VerificationRequired))
	if err != nil {
		failCode(w, 503, "passkey_unavailable")
		return
	}
	if s.savePasskeyChallenge(w, r, nil, session) {
		reply(w, 200, data{"data": options})
	}
}

func (s *Service) passkeyLogin(w http.ResponseWriter, r *http.Request) {
	app, party, ok := passkeySite(w, r)
	if !ok {
		return
	}
	if r.Header.Get("Origin") != app.origin {
		fail(w, 403)
		return
	}
	if !s.limitAuth(w, r, "passkey:login", 120) {
		return
	}
	answer, err := protocol.ParseCredentialRequestResponseBody(http.MaxBytesReader(w, r.Body, 16384))
	if err != nil {
		fail(w, 400)
		return
	}
	ctx := r.Context()
	tx, err := s.DB.Begin(ctx)
	if err != nil {
		fail(w, 503)
		return
	}
	defer tx.Rollback(ctx)
	session, err := takePasskeyChallenge(w, r, tx, nil)
	if errors.Is(err, pgx.ErrNoRows) {
		failCode(w, 400, "passkey_expired")
		return
	}
	if err != nil {
		fail(w, 503)
		return
	}
	var id string
	_, key, err := party.ValidatePasskeyLogin(func(_, handle []byte) (webauthn.User, error) {
		if id = string(handle); !validID(id) {
			return nil, pgx.ErrNoRows
		}
		return passkeyAdmin(ctx, tx, id)
	}, session, answer)
	if err != nil || key.Authenticator.CloneWarning {
		// Tantangannya tetap hangus walaupun jawabannya salah.
		_ = tx.Commit(ctx)
		failCode(w, 401, "passkey_rejected")
		return
	}
	text, err := json.Marshal(key)
	if err == nil {
		_, err = tx.Exec(ctx, "UPDATE passkeys SET credential=$2,last_used_at=now() WHERE id=$1", key.ID, text)
	}
	if err != nil {
		fail(w, 503)
		return
	}
	now := time.Now()
	if startSession(w, r, tx, app, id, &now) {
		reply(w, 200, data{"data": data{"location": "/"}})
	}
}

// passkeys mengatur passkey milik admin yang sedang masuk.
func (s *Service) passkeys(w http.ResponseWriter, r *http.Request) {
	p, ok := s.staffRequest(w, r)
	if !ok {
		return
	}
	ctx := r.Context()
	if r.Method == "GET" {
		rows, err := s.DB.Query(ctx, `SELECT json_build_object('id',encode(id,'hex'),'name',name,'created_at',created_at,'last_used_at',last_used_at)
FROM passkeys WHERE account_id=$1 ORDER BY created_at`, p.ID)
		if err != nil {
			dbFail(w, err)
			return
		}
		list, err := pgx.CollectRows(rows, pgx.RowTo[json.RawMessage])
		if err != nil {
			dbFail(w, err)
			return
		}
		reply(w, 200, data{"data": list})
		return
	}
	if time.Since(*p.AuthTime) > 5*time.Minute {
		failCode(w, 403, "reauth_required")
		return
	}
	if r.Method == "DELETE" {
		id, err := hex.DecodeString(r.PathValue("id"))
		if err != nil {
			fail(w, 404)
			return
		}
		s.passkeyChange(w, r, p, "account.passkey_removed", func(tx pgx.Tx) (string, error) {
			var name string
			return name, tx.QueryRow(ctx, "DELETE FROM passkeys WHERE id=$1 AND account_id=$2 RETURNING name", id, p.ID).Scan(&name)
		})
		return
	}
	app, party, ok := passkeySite(w, r)
	if !ok {
		return
	}
	user, err := passkeyAdmin(ctx, s.DB, p.ID)
	if err != nil {
		dbFail(w, err)
		return
	}
	if len(user.keys) >= passkeyLimit {
		failCode(w, 409, "passkey_limit")
		return
	}
	if strings.HasSuffix(r.URL.Path, "/options") {
		options, session, err := party.BeginRegistration(user,
			webauthn.WithExclusions(webauthn.Credentials(user.keys).CredentialDescriptors()),
			webauthn.WithAuthenticatorSelection(protocol.AuthenticatorSelection{
				ResidentKey: protocol.ResidentKeyRequirementRequired, RequireResidentKey: protocol.ResidentKeyRequired(),
				UserVerification: protocol.VerificationRequired,
			}))
		if err != nil {
			failCode(w, 503, "passkey_unavailable")
			return
		}
		if s.savePasskeyChallenge(w, r, &p.ID, session) {
			reply(w, 200, data{"data": options})
		}
		return
	}
	var in struct {
		Name       string          `json:"name"`
		Credential json.RawMessage `json:"credential"`
	}
	body, err := io.ReadAll(http.MaxBytesReader(w, r.Body, 65536))
	if err != nil || json.Unmarshal(body, &in) != nil {
		fail(w, 400)
		return
	}
	name := strings.TrimSpace(in.Name)
	answer, err := protocol.ParseCredentialCreationResponseBytes(in.Credential)
	if err != nil || name == "" || utf8.RuneCountInString(name) > 60 {
		fail(w, 422)
		return
	}
	s.passkeyChange(w, r, p, "account.passkey_added", func(tx pgx.Tx) (string, error) {
		session, err := takePasskeyChallenge(w, r, tx, &p.ID)
		if err != nil {
			return "", err
		}
		key, err := party.CreateCredential(user, session, answer)
		if err != nil {
			log.Printf("Passkey ditolak untuk %s", app.origin)
			return "", pgx.ErrNoRows
		}
		text, err := json.Marshal(key)
		if err == nil {
			_, err = tx.Exec(ctx, "INSERT INTO passkeys(id,account_id,name,credential) VALUES($1,$2,$3,$4)", key.ID, p.ID, name, text)
		}
		return name, err
	})
}

func (s *Service) passkeyChange(w http.ResponseWriter, r *http.Request, p principal, action string, change func(pgx.Tx) (string, error)) {
	err := pgx.BeginFunc(r.Context(), s.DB, func(tx pgx.Tx) error {
		name, err := change(tx)
		if err == nil {
			_, err = tx.Exec(r.Context(), "INSERT INTO audit_events(actor,action,target,request_id,reason) VALUES($1,$2,$1,$3,$4)", p.ID, action, w.Header().Get("X-Request-ID"), name)
		}
		return err
	})
	if err != nil {
		dbFail(w, err)
		return
	}
	w.WriteHeader(204)
}

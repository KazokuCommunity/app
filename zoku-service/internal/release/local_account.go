package release

import (
	"context"
	"crypto/hmac"
	"crypto/rand"
	"crypto/sha1"
	"crypto/subtle"
	"encoding/base32"
	"encoding/binary"
	"encoding/hex"
	"errors"
	"fmt"
	"html/template"
	"net/http"
	"regexp"
	"strings"
	"time"
	"unicode/utf8"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"
	"golang.org/x/crypto/argon2"
)

const localIssuer = "zoku:local"
const minAccountPasswordLength = 8

var usernamePattern = regexp.MustCompile("^[a-z0-9][a-z0-9_.-]{2,31}$")
var deviceCodePattern = regexp.MustCompile("^[A-F0-9]{12}$")
var passwordWork = make(chan struct{}, 4)

var accountForm = template.Must(template.New("account").Parse(accountLayout + `
{{template "head" .}}
{{if .Panel}}<p class="context">{{.T "ZokuPanel admin access" "Akses admin ZokuPanel"}}</p>{{end}}
<h1>{{.Title}}</h1>
{{if .Message}}<p class="notice" {{if .Error}}role="alert"{{end}}>{{.Message}}</p>{{end}}
{{if .Passkey}}<div class="passkey" hidden>
<button type="button" id="passkey-login">{{.T "Sign in with a passkey" "Masuk dengan passkey"}}</button>
<p class="hint" id="passkey-status" role="status">{{.T "Fingerprint, face, or device PIN. No password or code." "Sidik jari, wajah, atau PIN perangkat. Tanpa kata sandi dan kode."}}</p>
<p class="divider"><span>{{.T "or with a password" "atau dengan kata sandi"}}</span></p>
</div>{{end}}
{{if .Form}}<form method="post">
<label for="username">{{.T "Username" "Nama pengguna"}}</label>
<input id="username" name="username" autocomplete="username" autocapitalize="none" spellcheck="false" maxlength="32" required {{if .Register}}aria-describedby="username-help"{{end}}>
{{if .Register}}<p class="hint" id="username-help">{{.T "3–32 characters. Use letters, numbers, dots, underscores, or hyphens." "3–32 karakter. Gunakan huruf, angka, titik, garis bawah, atau tanda hubung."}}</p>{{end}}
{{if .EmailInput}}<label for="email">Email</label><input id="email" type="email" name="email" autocomplete="email" maxlength="254" required>{{end}}
<label for="password">{{.T "Password" "Kata sandi"}}</label>
<div class="password-field">
<input id="password" name="password" type="password" autocomplete="{{if .Register}}new-password{{else}}current-password{{end}}" maxlength="128" required {{if .Register}}minlength="{{.PasswordMinimum}}" aria-describedby="password-help"{{end}}>
{{template "password-toggle" "password"}}
</div>
{{if .Register}}<p class="hint" id="password-help">{{.T "At least" "Minimal"}} {{.PasswordMinimum}} {{.T "characters." "karakter."}}</p>{{end}}
{{if .Device}}<label for="code">{{.T "Code from the app" "Kode dari aplikasi"}}</label><input id="code" name="code" maxlength="12" autocomplete="off" autocapitalize="characters" spellcheck="false" required>{{end}}
{{if .Device}}<details {{if .Error}}open{{end}}><summary>{{.T "Staff CLI sign-in" "Login CLI staf"}}</summary>{{end}}
{{if or .StaffAuthenticator .Device}}<label for="totp">{{.T "Staff authenticator code" "Kode autentikator staf"}}</label><input id="totp" name="totp" inputmode="numeric" autocomplete="one-time-code" maxlength="6" {{if .StaffAuthenticator}}required aria-describedby="totp-help"{{end}}>{{if .StaffAuthenticator}}<p id="totp-help">{{.T "Enter the 6-digit code from the authenticator app linked to your staff ZokuAccount." "Masukkan kode 6 digit dari aplikasi autentikator yang ditautkan ke ZokuAccount staf."}}</p>{{end}}{{end}}
{{if .Device}}</details>{{end}}
<button type="submit">{{if .Register}}{{.T "Create account" "Buat akun"}}{{else if .Device}}{{.T "Approve sign-in" "Setujui login"}}{{else}}{{.T "Sign in" "Masuk"}}{{end}}</button>
</form>{{end}}
<nav class="links" aria-label="{{.T "Account navigation" "Navigasi akun"}}">
{{if .Register}}<a href="/auth/login">{{.T "Already have an account? Sign in" "Sudah punya akun? Masuk"}}</a>{{else if .OfferRegister}}<a href="/auth/register">{{.T "Create account" "Buat akun"}}</a>{{end}}
{{if .EmailLinks}}<a href="/auth/recover">{{.T "Forgot password?" "Lupa kata sandi?"}}</a><a href="/auth/email">{{.T "Verify email" "Verifikasi email"}}</a>{{end}}
<a href="/">{{.T "Back" "Kembali"}}</a>
</nav>
{{template "foot"}}
`))

type accountScreen struct {
	page
	EmailInput, EmailLinks, Error, StaffAuthenticator bool
	Title, Message                                    string
	PasswordMinimum                                   int
	Form, Register, Device, Panel, OfferRegister      bool
	Passkey                                           bool
}

func renderAccount(w http.ResponseWriter, r *http.Request, code int, form accountScreen) {
	form.page = newPage(r)
	form.Title, form.Message = say(form.ID, form.Title), say(form.ID, form.Message)
	rememberLang(w, r)
	form.Error = code >= 400
	form.PasswordMinimum = minAccountPasswordLength
	writeAccountHTML(w, code)
	_ = accountForm.Execute(w, form)
}

func passwordHash(password string, salt []byte) []byte {
	return argon2.IDKey([]byte(password), salt, 2, 19*1024, 1, 32)
}

func validAccountPassword(password string) bool {
	return len(password) <= 128 && utf8.ValidString(password) && utf8.RuneCountInString(password) >= minAccountPasswordLength
}

func localLoginFields(r *http.Request) (string, string) {
	return strings.ToLower(strings.TrimSpace(r.PostForm.Get("username"))), r.PostForm.Get("password")
}

func admitPasswordWork(w http.ResponseWriter) bool {
	select {
	case passwordWork <- struct{}{}:
		return true
	default:
		w.Header().Set("Retry-After", "2")
		fail(w, 503)
		return false
	}
}

func (s *Service) authAllowance(ctx context.Context, scope string, limit int) (bool, error) {
	var hits int
	err := s.DB.QueryRow(ctx, `WITH expired AS (DELETE FROM auth_limits WHERE window_start < now()-interval '20 minutes')
INSERT INTO auth_limits(scope,window_start,hits)
VALUES($1,date_bin(interval '5 minutes',now(),timestamptz '2000-01-01 UTC'),1)
ON CONFLICT(scope,window_start) DO UPDATE SET hits=auth_limits.hits+1 WHERE auth_limits.hits<$2
RETURNING hits`, scope, limit).Scan(&hits)
	if errors.Is(err, pgx.ErrNoRows) {
		return false, nil
	}
	return err == nil, err
}

func (s *Service) limitAuth(w http.ResponseWriter, r *http.Request, scope string, limit int) bool {
	ok, err := s.authAllowance(r.Context(), scope, limit)
	if err != nil {
		fail(w, 503)
	} else if !ok {
		w.Header().Set("Retry-After", "300")
		fail(w, 429)
	}
	return ok
}

func (s *Service) registerLocal(ctx context.Context, username, password, email string) (string, error) {
	salt := make([]byte, 16)
	rand.Read(salt)
	var id string
	err := s.DB.QueryRow(ctx, `WITH account AS (
 INSERT INTO accounts(issuer,subject,display_name) VALUES($1,$2,$2) RETURNING id
)
INSERT INTO local_credentials(account_id,username,salt,password_hash,email)
SELECT id,$2,$3,$4,NULLIF($5,'') FROM account RETURNING account_id`,
		localIssuer, username, salt, passwordHash(password, salt), email).Scan(&id)
	return id, err
}

func (s *Service) passwordAccount(ctx context.Context, username, password string) (string, []byte, error) {
	var id string
	var active bool
	salt, hash := make([]byte, 16), make([]byte, 32)
	err := s.DB.QueryRow(ctx, `SELECT a.id,a.active,c.salt,c.password_hash FROM local_credentials c
JOIN accounts a ON a.id=c.account_id WHERE c.username=$1`, username).Scan(&id, &active, &salt, &hash)
	if err != nil && !errors.Is(err, pgx.ErrNoRows) {
		return "", nil, err
	}
	matches := subtle.ConstantTimeCompare(hash, passwordHash(password, salt)) == 1
	if !matches || !active {
		return "", nil, pgx.ErrNoRows
	}
	return id, hash, nil
}

func totpValue(key []byte, step int64) string {
	var counter [8]byte
	binary.BigEndian.PutUint64(counter[:], uint64(step))
	mac := hmac.New(sha1.New, key)
	mac.Write(counter[:])
	sum := mac.Sum(nil)
	offset := int(sum[len(sum)-1] & 15)
	return fmt.Sprintf("%06d", (binary.BigEndian.Uint32(sum[offset:offset+4])&0x7fffffff)%1000000)
}

func staffProof(ctx context.Context, tx pgx.Tx, id, code string) (*time.Time, error) {
	var key []byte
	var lastStep int64
	err := tx.QueryRow(ctx, `SELECT c.totp_key,c.last_totp_step FROM local_credentials c
WHERE c.account_id=$1 AND c.totp_key IS NOT NULL AND EXISTS(SELECT FROM account_roles WHERE account_id=$1 AND role='admin')
FOR UPDATE`, id).Scan(&key, &lastStep)
	if err != nil {
		return nil, err
	}
	now := time.Now()
	step := now.Unix() / 30
	for i := step - 1; i <= step+1; i++ {
		if i > lastStep && subtle.ConstantTimeCompare([]byte(totpValue(key, i)), []byte(code)) == 1 {
			_, err = tx.Exec(ctx, "UPDATE local_credentials SET last_totp_step=$2 WHERE account_id=$1", id, i)
			return &now, err
		}
	}
	return nil, pgx.ErrNoRows
}

// EnrollStaff replaces the authenticator secret and revokes existing staff sessions.
func (s *Service) EnrollStaff(ctx context.Context, username string) (string, error) {
	tx, err := s.DB.Begin(ctx)
	if err != nil {
		return "", err
	}
	defer tx.Rollback(ctx)
	key := make([]byte, 20)
	rand.Read(key)
	var id string
	err = tx.QueryRow(ctx, `UPDATE local_credentials c SET totp_key=$2,last_totp_step=-1
WHERE username=$1 AND EXISTS(SELECT FROM account_roles WHERE account_id=c.account_id AND role='admin') RETURNING account_id`, username, key).Scan(&id)
	if err != nil {
		return "", err
	}
	if _, err = tx.Exec(ctx, "DELETE FROM web_sessions WHERE account_id=$1 AND authenticated_at IS NOT NULL", id); err != nil {
		return "", err
	}
	if _, err = tx.Exec(ctx, "DELETE FROM device_requests WHERE account_id=$1 AND audience='cli'", id); err != nil {
		return "", err
	}
	if _, err = tx.Exec(ctx, "DELETE FROM native_sessions WHERE account_id=$1 AND audience='cli'", id); err != nil {
		return "", err
	}
	if _, err = tx.Exec(ctx, "INSERT INTO audit_events(actor,action,target,request_id) VALUES('operator','staff.authenticator_enrolled',$1,gen_random_uuid()::text)", id); err != nil {
		return "", err
	}
	if err = tx.Commit(ctx); err != nil {
		return "", err
	}
	return base32.StdEncoding.WithPadding(base32.NoPadding).EncodeToString(key), nil
}

func (s *Service) localForm(w http.ResponseWriter, r *http.Request, app site) {
	panelPasswordOnly := app.panel && localPanelPasswordOnly(app.origin)
	screen := accountScreen{Title: "Masuk ke ZokuAccount", Form: true, Panel: app.panel, Passkey: app.panel, StaffAuthenticator: app.panel && !panelPasswordOnly, OfferRegister: !app.panel, EmailLinks: !app.panel && s.accountMail != nil}
	switch r.URL.Path {
	case "/auth/register":
		if app.panel {
			fail(w, 404)
			return
		}
		if s.requireLoginEmail && s.accountMail == nil {
			renderAccount(w, r, 503, accountScreen{Title: "Pendaftaran belum tersedia", Message: "Email ZokuAccount belum dikonfigurasi."})
			return
		}
		screen.Title, screen.Register, screen.OfferRegister = "Buat ZokuAccount", true, false
		screen.EmailInput = s.accountMail != nil
	case "/auth/device":
		if app.panel {
			fail(w, 404)
			return
		}
		screen.Title, screen.Device = "Setujui login aplikasi", true
		screen.Message = "Masukkan kode yang tampil di launcher atau CLI."
	}
	if r.Method == "GET" {
		renderAccount(w, r, 200, screen)
		return
	}
	if r.Header.Get("Origin") != app.origin {
		screen.Message = "Formulir harus dikirim dari halaman ini. Muat ulang halaman dan coba lagi."
		renderAccount(w, r, 403, screen)
		return
	}
	r.Body = http.MaxBytesReader(w, r.Body, 4096)
	if err := r.ParseForm(); err != nil {
		fail(w, 400)
		return
	}
	username, password := localLoginFields(r)
	if !usernamePattern.MatchString(username) || !validAccountPassword(password) {
		screen.Message = "Periksa nama pengguna dan kata sandi."
		renderAccount(w, r, 400, screen)
		return
	}
	if !s.limitAuth(w, r, "password:global", 120) || !s.limitAuth(w, r, "password:"+username, 10) {
		return
	}
	if !admitPasswordWork(w) {
		return
	}
	defer func() { <-passwordWork }()
	ctx := r.Context()
	if screen.Register {
		email := ""
		if screen.EmailInput {
			var valid bool
			email, valid = accountEmail(r.PostForm.Get("email"))
			if !valid {
				screen.Message = "Periksa alamat email."
				renderAccount(w, r, 400, screen)
				return
			}
			if !s.limitAuth(w, r, "verify:recipient:"+hex.EncodeToString(digest(email)), 3) {
				return
			}
		}
		id, err := s.registerLocal(ctx, username, password, email)
		if err != nil {
			var pgErr *pgconn.PgError
			if errors.As(err, &pgErr) && pgErr.Code == "23505" {
				screen.Message = "Nama pengguna tidak tersedia."
				renderAccount(w, r, 409, screen)
			} else {
				fail(w, 503)
			}
			return
		}
		if screen.EmailInput {
			if !s.queueEmail("verify", id, email, indonesian(r)) {
				renderAccount(w, r, 201, accountScreen{Title: "Akun terdaftar", Message: "Pengiriman sedang sibuk. Gunakan formulir kirim ulang verifikasi.", EmailLinks: true})
				return
			}
			renderAccount(w, r, 201, accountScreen{Title: "Periksa email", Message: "Buka tautan untuk memverifikasi alamat Anda. Jika pesan belum tiba, kirim ulang dari halaman masuk.", EmailLinks: true})
			return
		}
		http.Redirect(w, r, "/auth/login", 303)
		return
	}
	id, hash, err := s.passwordAccount(ctx, username, password)
	if errors.Is(err, pgx.ErrNoRows) {
		screen.Message = "Nama pengguna atau kata sandi salah."
		renderAccount(w, r, 401, screen)
		return
	}
	if err != nil {
		fail(w, 503)
		return
	}
	tx, err := s.DB.Begin(ctx)
	if err != nil {
		fail(w, 503)
		return
	}
	defer tx.Rollback(ctx)
	var pendingEmail bool
	var email string
	err = tx.QueryRow(ctx, `SELECT c.email IS NOT NULL AND c.email_verified_at IS NULL,COALESCE(c.email,'')
FROM local_credentials c JOIN accounts a ON a.id=c.account_id
WHERE c.account_id=$1 AND c.password_hash=$2 AND a.active FOR UPDATE OF c`, id, hash).Scan(&pendingEmail, &email)
	if errors.Is(err, pgx.ErrNoRows) {
		fail(w, 401)
		return
	}
	if err != nil {
		fail(w, 503)
		return
	}
	if pendingEmail {
		screen.Message = "Verifikasi alamat email sebelum masuk."
		renderAccount(w, r, 403, screen)
		return
	}
	var authTime *time.Time
	var deviceDigest []byte
	var audience string
	if screen.Device {
		deviceCode := strings.ToUpper(strings.TrimSpace(r.PostForm.Get("code")))
		if !deviceCodePattern.MatchString(deviceCode) {
			fail(w, 400)
			return
		}
		err = tx.QueryRow(ctx, `SELECT audience,digest FROM device_requests WHERE user_code=$1 AND account_id IS NULL AND expires_at>now()`, deviceCode).Scan(&audience, &deviceDigest)
		if errors.Is(err, pgx.ErrNoRows) {
			fail(w, 400)
			return
		}
		if err != nil {
			fail(w, 503)
			return
		}
	}
	if panelPasswordOnly {
		var staff bool
		err = tx.QueryRow(ctx, "SELECT EXISTS(SELECT FROM account_roles WHERE account_id=$1 AND role='admin')", id).Scan(&staff)
		if err != nil {
			fail(w, 503)
			return
		}
		if !staff {
			screen.Message = "Akun ini memerlukan peran Admin untuk masuk ke ZokuPanel."
			renderAccount(w, r, 403, screen)
			return
		}
		now := time.Now()
		authTime = &now
	} else if app.panel || audience == "cli" {
		authTime, err = staffProof(ctx, tx, id, r.PostForm.Get("totp"))
		if errors.Is(err, pgx.ErrNoRows) {
			screen.Message = "Akses Admin atau kode autentikator tidak sah."
			renderAccount(w, r, 403, screen)
			return
		}
		if err != nil {
			fail(w, 503)
			return
		}
	}
	if !app.panel && audience != "cli" && (s.accountMail != nil || s.requireLoginEmail) {
		if s.accountMail == nil {
			renderAccount(w, r, 503, accountScreen{Title: "Email login belum tersedia", Message: "Hubungi pengelola ZokuAccount."})
			return
		}
		if email == "" {
			screen.Message = "Tambahkan dan verifikasi alamat email melalui tautan Verifikasi email sebelum masuk."
			renderAccount(w, r, 403, screen)
			return
		}
		s.startLoginEmail(w, r, tx, id, email, deviceDigest)
		return
	}
	finishAccountLogin(w, r, tx, app, id, deviceDigest, authTime)
}

func finishAccountLogin(w http.ResponseWriter, r *http.Request, tx pgx.Tx, app site, id string, deviceDigest []byte, authTime *time.Time) {
	ctx := r.Context()
	if deviceDigest != nil {
		tag, err := tx.Exec(ctx, "UPDATE device_requests SET account_id=$1,authenticated_at=$2 WHERE digest=$3 AND account_id IS NULL AND expires_at>now()", id, authTime, deviceDigest)
		if err != nil {
			fail(w, 503)
			return
		}
		if tag.RowsAffected() != 1 {
			fail(w, 400)
			return
		}
		if tx.Commit(ctx) != nil {
			fail(w, 503)
			return
		}
		renderAccount(w, r, 200, accountScreen{Title: "Login disetujui", Message: "Kembali ke aplikasi untuk melanjutkan."})
		return
	}
	if startSession(w, r, tx, app, id, authTime) {
		http.Redirect(w, r, "/", 303)
	}
}

// startSession menyimpan sesi browser baru dan menutup transaksinya. Galatnya ditulis sendiri.
func startSession(w http.ResponseWriter, r *http.Request, tx pgx.Tx, app site, id string, authTime *time.Time) bool {
	ctx := r.Context()
	seconds := 86400
	if app.panel {
		seconds = 1800
	}
	token := random()
	var previous []byte
	if old, err := r.Cookie(sessionName); err == nil {
		previous = digest(old.Value)
	}
	_, err := tx.Exec(ctx, "DELETE FROM web_sessions WHERE expires_at<=now() OR (host=$1 AND digest=$2)", app.origin, previous)
	if err == nil {
		_, err = tx.Exec(ctx, `INSERT INTO web_sessions(digest,account_id,host,csrf,authenticated_at,expires_at)
VALUES($1,$2,$3,$4,$5,now()+make_interval(secs=>$6))`, digest(token), id, app.origin, random(), authTime, seconds)
	}
	if err != nil || tx.Commit(ctx) != nil {
		fail(w, 503)
		return false
	}
	cookie(w, sessionName, token, seconds)
	return true
}

func (s *Service) deviceStart(w http.ResponseWriter, r *http.Request) {
	r.Body = http.MaxBytesReader(w, r.Body, 1024)
	if err := r.ParseForm(); err != nil {
		fail(w, 400)
		return
	}
	audience := r.PostForm.Get("client_id")
	if audience != "launcher" && audience != "cli" {
		fail(w, 400)
		return
	}
	if !s.limitAuth(w, r, "device:start", 120) {
		return
	}
	device := random()
	var code [6]byte
	rand.Read(code[:])
	userCode := strings.ToUpper(hex.EncodeToString(code[:]))
	_, err := s.DB.Exec(r.Context(), `WITH expired AS (DELETE FROM device_requests WHERE expires_at<=now())
INSERT INTO device_requests(digest,user_code,audience,expires_at) VALUES($1,$2,$3,now()+interval '5 minutes')`, digest(device), userCode, audience)
	if err != nil {
		fail(w, 503)
		return
	}
	reply(w, 200, data{"device_code": device, "user_code": userCode, "verification_uri": siteOrigin("WEB") + "/auth/device", "interval": 3, "expires_in": 300})
}

func (s *Service) deviceToken(w http.ResponseWriter, r *http.Request) {
	r.Body = http.MaxBytesReader(w, r.Body, 1024)
	if err := r.ParseForm(); err != nil {
		fail(w, 400)
		return
	}
	client, code := r.PostForm.Get("client_id"), r.PostForm.Get("device_code")
	if len(code) != 43 || (client != "launcher" && client != "cli") {
		fail(w, 400)
		return
	}
	if !s.limitAuth(w, r, "device:poll", 3000) || !s.limitAuth(w, r, "device:poll:"+hex.EncodeToString(digest(code)), 100) {
		return
	}
	token := random()
	tag, err := s.DB.Exec(r.Context(), `WITH approved AS (
 DELETE FROM device_requests d USING accounts a
 WHERE d.digest=$1 AND d.audience=$2 AND d.expires_at>now() AND d.account_id=a.id AND a.active
 AND (d.audience='launcher' OR (d.authenticated_at IS NOT NULL AND EXISTS(
  SELECT FROM account_roles WHERE account_id=a.id AND role='admin')))
 RETURNING d.account_id,d.audience,d.authenticated_at
), expired AS (DELETE FROM native_sessions WHERE expires_at<=now())
INSERT INTO native_sessions(digest,account_id,audience,authenticated_at,expires_at)
SELECT $3,account_id,audience,authenticated_at, now()+CASE WHEN audience='cli' THEN interval '30 minutes' ELSE interval '24 hours' END FROM approved`, digest(code), client, digest(token))
	if err != nil {
		fail(w, 503)
		return
	}
	if tag.RowsAffected() == 0 {
		var pending bool
		if err = s.DB.QueryRow(r.Context(), "SELECT EXISTS(SELECT FROM device_requests WHERE digest=$1 AND audience=$2 AND account_id IS NULL AND expires_at>now())", digest(code), client).Scan(&pending); err != nil {
			fail(w, 503)
			return
		}
		code := "expired_token"
		if pending {
			code = "authorization_pending"
		}
		reply(w, 400, data{"error": code})
		return
	}
	reply(w, 200, data{"access_token": token, "token_type": "Bearer"})
}

func (s *Service) nativeLogout(w http.ResponseWriter, r *http.Request) {
	token, ok := strings.CutPrefix(r.Header.Get("Authorization"), "Bearer ")
	if !ok || len(token) != 43 {
		fail(w, 401)
		return
	}
	_, err := s.DB.Exec(r.Context(), "DELETE FROM native_sessions WHERE digest=$1", digest(token))
	if err != nil {
		fail(w, 503)
		return
	}
	w.WriteHeader(204)
}

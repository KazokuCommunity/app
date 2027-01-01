package release

import (
	"context"
	"crypto/rand"
	"crypto/subtle"
	"encoding/base32"
	"encoding/hex"
	"errors"
	"fmt"
	"html/template"
	"log"
	"net/http"
	"net/url"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"
)

var emailWork = make(chan struct{}, 4)

var emailForm = template.Must(template.New("email").Parse(accountLayout + `
{{template "head" .}}
<h1>{{.Title}}</h1>
{{if .Message}}<p class="notice" {{if .Error}}role="alert"{{end}}>{{.Message}}</p>{{end}}
{{if .Secret}}
{{if .QRPath}}<p>{{.T "Scan this QR code in your authenticator app." "Pindai kode QR ini dengan aplikasi autentikator."}}</p>
<svg xmlns="http://www.w3.org/2000/svg" role="img" aria-label="{{.T "Authenticator QR code" "Kode QR autentikator"}}" width="224" height="224" viewBox="0 0 {{.QRSize}} {{.QRSize}}" shape-rendering="crispEdges">
<rect width="100%" height="100%" fill="white"/><path fill="black" d="{{.QRPath}}"/>
</svg>{{end}}
<p><code>{{.Secret}}</code></p><p>{{.T "Add this key to your authenticator app as a 6-digit TOTP with a 30-second period." "Tambahkan kunci ini ke aplikasi autentikator sebagai TOTP 6 digit, periode 30 detik."}}</p>{{end}}
{{if .Path}}<form method="post" action="{{.Path}}">
{{if .Token}}<input type="hidden" name="token" value="{{.Token}}">{{end}}
{{if .LoginCode}}<label for="code">{{.T "Email code" "Kode email"}}</label>
<input id="code" name="code" inputmode="numeric" autocomplete="one-time-code" maxlength="8" pattern="[0-9]{8}" required>{{end}}
{{if .Add}}<label>{{.T "Username" "Nama pengguna"}} <input required name="username" autocomplete="username" maxlength="32"></label>
<label for="password">{{.T "Password" "Kata sandi"}}</label>
<div class="password-field"><input id="password" required type="password" name="password" autocomplete="current-password" maxlength="128">{{template "password-toggle" "password"}}</div>{{end}}
{{if or .Add .Recover}}<label>Email <input required type="email" name="email" autocomplete="email" maxlength="254"></label>{{end}}
{{if .Reset}}<label for="password">{{.T "New password" "Kata sandi baru"}}</label>
<div class="password-field"><input id="password" required type="password" name="password" autocomplete="new-password" minlength="{{.PasswordMinimum}}" maxlength="128">{{template "password-toggle" "password"}}</div>
<label for="confirm-password">{{.T "Repeat password" "Ulangi kata sandi"}}</label>
<div class="password-field"><input id="confirm-password" required type="password" name="confirm" autocomplete="new-password" minlength="{{.PasswordMinimum}}" maxlength="128">{{template "password-toggle" "confirm-password"}}</div>{{end}}
{{if .MFA}}<label for="password">{{.T "Password" "Kata sandi"}}</label>
<div class="password-field"><input id="password" required type="password" name="password" autocomplete="current-password" maxlength="128">{{template "password-toggle" "password"}}</div>{{end}}
<button>{{.Title}}</button></form>{{end}}
<nav class="links" aria-label="{{.T "Account navigation" "Navigasi akun"}}"><a href="/auth/login">{{.T "Go to sign-in" "Ke halaman masuk"}}</a></nav>
{{template "foot"}}
`))

type emailScreen struct {
	page
	Title, Message, Path, Token, Secret string
	Add, Recover, Reset, MFA, Error     bool
	LoginCode                           bool
	PasswordMinimum                     int
	QRPath                              string
	QRSize                              int
}

func renderEmail(w http.ResponseWriter, r *http.Request, status int, screen emailScreen) {
	screen.page = newPage(r)
	screen.Title, screen.Message = say(screen.ID, screen.Title), say(screen.ID, screen.Message)
	rememberLang(w, r)
	screen.Error = status >= 400
	screen.PasswordMinimum = minAccountPasswordLength
	if screen.Secret != "" {
		w.Header().Set("Cache-Control", "no-store")
	}
	writeAccountHTML(w, status)
	_ = emailForm.Execute(w, screen)
}

func (s *Service) queueEmail(purpose, id, email string, indonesian bool) bool {
	select {
	case emailWork <- struct{}{}:
	default:
		return false
	}
	go func() {
		defer func() { <-emailWork }()
		ctx, cancel := context.WithTimeout(context.Background(), 20*time.Second)
		defer cancel()
		if purpose == "changed" {
			if err := s.accountMail(ctx, email, say(indonesian, "Kata sandi ZokuAccount telah diubah"), say(indonesian, "Kata sandi ZokuAccount Anda telah diperbarui. Hubungi pengelola Kazoku jika Anda tidak meminta perubahan ini.")+"\r\n"); err != nil {
				logMail("ZokuAccount: pengiriman pemberitahuan perubahan kata sandi gagal", err)
			}
			return
		}
		token := random()
		seconds, path, subject := 1800, "verify-email", "Verifikasi email ZokuAccount"
		switch purpose {
		case "reset":
			seconds, path, subject = 900, "reset-password", "Reset kata sandi ZokuAccount"
		case "invite":
			seconds, path, subject = 1800, "accept-invite", "Undangan ZokuAccount"
		case "staff-mfa":
			seconds, path, subject = 900, "staff-mfa", "Pasang autentikator ZokuAccount"
		}
		tag, err := s.DB.Exec(ctx, `WITH expired AS (DELETE FROM account_email_tokens WHERE expires_at<=now())
INSERT INTO account_email_tokens(digest,account_id,purpose,email,expires_at)
SELECT $1,c.account_id,$2,c.email,now()+make_interval(secs=>$3)
FROM local_credentials c JOIN accounts a ON a.id=c.account_id
WHERE a.active AND c.email=$4 AND ($5='' OR c.account_id=NULLIF($5,'')::uuid) AND
 (($2='verify' AND $5<>'' AND c.email_verified_at IS NULL AND NOT c.invite_pending)
 OR ($2='reset' AND c.email_verified_at IS NOT NULL)
 OR ($2='invite' AND $5<>'' AND c.invite_pending)
 OR ($2='staff-mfa' AND $5<>'' AND c.email_verified_at IS NOT NULL AND c.totp_key IS NULL
     AND EXISTS(SELECT FROM account_roles WHERE account_id=c.account_id AND role='admin')))`, digest(token), purpose, seconds, email, id)
		if err != nil {
			log.Print("ZokuAccount: gagal menyiapkan tautan email")
			return
		}
		if tag.RowsAffected() == 0 {
			return
		}
		link := siteOrigin("WEB") + "/auth/" + path + "?" + url.Values{"token": {token}, "lang": {map[bool]string{true: "id", false: "en"}[indonesian]}}.Encode()
		body := say(indonesian, "Buka tautan berikut untuk melanjutkan.") + "\r\n\r\n" + link + "\r\n\r\n" + say(indonesian, "Tautan berlaku sekali. Abaikan email ini jika Anda tidak memintanya.") + "\r\n"
		if purpose == "invite" {
			var username string
			if err := s.DB.QueryRow(ctx, "SELECT username FROM local_credentials WHERE account_id=$1", id).Scan(&username); err != nil {
				log.Print("ZokuAccount: gagal menyiapkan undangan")
				return
			}
			body = say(indonesian, "Nama pengguna yang diundang") + ": " + username + "\r\n\r\n" + body
		}
		if err := s.accountMail(ctx, email, say(indonesian, subject), body); err != nil {
			logMail("ZokuAccount: pengiriman email akun gagal", err)
		}
	}()
	return true
}

func (s *Service) accountEmailForm(w http.ResponseWriter, r *http.Request) {
	app, ok := siteFor(r)
	if !ok || app.panel {
		fail(w, 404)
		return
	}
	if s.accountMail == nil {
		renderEmail(w, r, 503, emailScreen{Title: "Email akun belum tersedia", Message: "Layanan email ZokuAccount belum dikonfigurasi."})
		return
	}
	screen := emailScreen{Path: r.URL.Path}
	switch r.URL.Path {
	case "/auth/email":
		screen.Title, screen.Add = "Kirim verifikasi email", true
	case "/auth/recover":
		screen.Title, screen.Recover = "Minta tautan reset", true
	case "/auth/verify-email":
		screen.Title = "Verifikasi email"
	case "/auth/reset-password":
		screen.Title, screen.Reset = "Simpan kata sandi baru", true
	case "/auth/accept-invite":
		screen.Title, screen.Reset = "Terima undangan dan buat kata sandi", true
	case "/auth/staff-mfa":
		screen.Title, screen.MFA = "Siapkan autentikator staf", true
	}
	usesToken := !screen.Add && !screen.Recover
	if r.Method == "GET" {
		if usesToken {
			screen.Token = r.URL.Query().Get("token")
			if len(screen.Token) != 43 {
				renderEmail(w, r, 400, emailScreen{Title: "Tautan tidak valid", Message: "Minta tautan baru dari halaman masuk."})
				return
			}
		}
		renderEmail(w, r, 200, screen)
		return
	}
	if r.Header.Get("Origin") != app.origin {
		fail(w, 403)
		return
	}
	r.Body = http.MaxBytesReader(w, r.Body, 4096)
	if r.ParseForm() != nil {
		fail(w, 400)
		return
	}
	if usesToken {
		screen.Token = r.PostForm.Get("token")
		if len(screen.Token) != 43 {
			fail(w, 400)
			return
		}
		s.consumeAccountEmail(w, r, screen)
		return
	}
	email, valid := accountEmail(r.PostForm.Get("email"))
	if !valid {
		screen.Message = "Periksa alamat email."
		renderEmail(w, r, 400, screen)
		return
	}
	if screen.Recover {
		if !s.limitAuth(w, r, "reset:global", 60) {
			return
		}
		// Keep the response the same for a known address and any other valid address.
		ok, err := s.authAllowance(r.Context(), "reset:recipient:"+hex.EncodeToString(digest(email)), 3)
		if err != nil {
			fail(w, 503)
			return
		}
		if ok && !s.queueEmail("reset", "", email, indonesian(r)) {
			fail(w, 503)
			return
		}
		renderEmail(w, r, 202, emailScreen{Title: "Periksa email", Message: "Jika alamat ini terverifikasi pada akun aktif, tautan reset akan dikirim."})
		return
	}
	username, password := localLoginFields(r)
	if !usernamePattern.MatchString(username) || !validAccountPassword(password) {
		fail(w, 400)
		return
	}
	if !s.limitAuth(w, r, "password:global", 120) || !s.limitAuth(w, r, "password:"+username, 10) {
		return
	}
	if !s.limitAuth(w, r, "verify:recipient:"+hex.EncodeToString(digest(email)), 3) {
		return
	}
	if !admitPasswordWork(w) {
		return
	}
	defer func() { <-passwordWork }()
	id, hash, err := s.passwordAccount(r.Context(), username, password)
	if errors.Is(err, pgx.ErrNoRows) {
		fail(w, 401)
		return
	}
	if err != nil {
		fail(w, 503)
		return
	}
	tag, err := s.DB.Exec(r.Context(), `UPDATE local_credentials SET email=$1
WHERE account_id=$2 AND password_hash=$3 AND email_verified_at IS NULL`, email, id, hash)
	if err != nil {
		fail(w, 503)
		return
	}
	if tag.RowsAffected() != 1 {
		renderEmail(w, r, 409, emailScreen{Title: "Email tidak diubah", Message: "Alamat yang sudah terverifikasi tidak dapat diubah dari formulir ini."})
		return
	}
	if !s.queueEmail("verify", id, email, indonesian(r)) {
		fail(w, 503)
		return
	}
	renderEmail(w, r, 202, emailScreen{Title: "Periksa email", Message: "Buka tautan verifikasi yang dikirim ke alamat Anda."})
}

func (s *Service) consumeAccountEmail(w http.ResponseWriter, r *http.Request, screen emailScreen) {
	purpose := "verify"
	var salt, hash []byte
	if screen.Reset {
		purpose = "reset"
		if screen.Path == "/auth/accept-invite" {
			purpose = "invite"
		}
		password := r.PostForm.Get("password")
		if !validAccountPassword(password) || password != r.PostForm.Get("confirm") {
			screen.Message = fmt.Sprintf("Gunakan kata sandi minimal %d karakter. Kedua isian harus sama.", minAccountPasswordLength)
			renderEmail(w, r, 400, screen)
			return
		}
	}
	if screen.MFA {
		purpose = "staff-mfa"
	}
	if !s.limitAuth(w, r, "email:consume", 240) {
		return
	}
	ctx := r.Context()
	tx, err := s.DB.Begin(ctx)
	if err != nil {
		fail(w, 503)
		return
	}
	defer tx.Rollback(ctx)
	var id, email string
	var savedSalt, savedHash []byte
	sum := digest(screen.Token)
	err = tx.QueryRow(ctx, `SELECT c.account_id,c.email,c.salt,c.password_hash FROM account_email_tokens t
JOIN local_credentials c ON c.account_id=t.account_id AND c.email=t.email
JOIN accounts a ON a.id=c.account_id
WHERE t.digest=$1 AND t.purpose=$2 AND t.expires_at>now() AND a.active
AND ((t.purpose='verify' AND c.email_verified_at IS NULL AND NOT c.invite_pending)
 OR (t.purpose='reset' AND c.email_verified_at IS NOT NULL)
 OR (t.purpose='invite' AND c.invite_pending)
 OR (t.purpose='staff-mfa' AND c.email_verified_at IS NOT NULL AND c.totp_key IS NULL
     AND EXISTS(SELECT FROM account_roles WHERE account_id=c.account_id AND role='admin')))
FOR UPDATE OF c`, sum, purpose).Scan(&id, &email, &savedSalt, &savedHash)
	if errors.Is(err, pgx.ErrNoRows) {
		renderEmail(w, r, 400, emailScreen{Title: "Tautan tidak valid", Message: "Tautan sudah dipakai atau kedaluwarsa. Minta tautan baru."})
		return
	}
	if err != nil {
		fail(w, 503)
		return
	}
	tag, err := tx.Exec(ctx, "DELETE FROM account_email_tokens WHERE digest=$1 AND purpose=$2 AND expires_at>now()", sum, purpose)
	if err != nil {
		fail(w, 503)
		return
	}
	if tag.RowsAffected() != 1 {
		fail(w, 400)
		return
	}
	var secret string
	if screen.MFA {
		password := r.PostForm.Get("password")
		if !validAccountPassword(password) {
			fail(w, 400)
			return
		}
		if !admitPasswordWork(w) {
			return
		}
		defer func() { <-passwordWork }()
		if subtle.ConstantTimeCompare(savedHash, passwordHash(password, savedSalt)) != 1 {
			fail(w, 401)
			return
		}
		key := make([]byte, 20)
		rand.Read(key)
		if _, err = tx.Exec(ctx, "UPDATE local_credentials SET totp_key=$2,last_totp_step=-1 WHERE account_id=$1", id, key); err != nil {
			fail(w, 503)
			return
		}
		secret = base32.StdEncoding.WithPadding(base32.NoPadding).EncodeToString(key)
	} else if screen.Reset {
		if !admitPasswordWork(w) {
			return
		}
		defer func() { <-passwordWork }()
		salt = make([]byte, 16)
		rand.Read(salt)
		hash = passwordHash(r.PostForm.Get("password"), salt)
		if _, err = tx.Exec(ctx, `UPDATE local_credentials SET salt=$2,password_hash=$3,
 email_verified_at=CASE WHEN $4='invite' THEN now() ELSE email_verified_at END,
 invite_pending=false WHERE account_id=$1`, id, salt, hash, purpose); err != nil {
			dbFail(w, err)
			return
		}
		if err = revokeAllSessions(ctx, tx, id); err != nil {
			fail(w, 503)
			return
		}
	} else {
		if _, err = tx.Exec(ctx, "UPDATE local_credentials SET email_verified_at=now() WHERE account_id=$1", id); err != nil {
			var pgErr *pgconn.PgError
			if errors.As(err, &pgErr) && pgErr.Code == "23505" {
				renderEmail(w, r, 409, emailScreen{Title: "Email tidak tersedia", Message: "Masukkan alamat lain dari formulir verifikasi."})
				return
			}
			fail(w, 503)
			return
		}
	}
	if purpose == "invite" || purpose == "staff-mfa" {
		if _, err = tx.Exec(ctx, "INSERT INTO audit_events(actor,action,target,request_id) VALUES($1,$2,$1,$3)", id, "account."+purpose+".accepted", w.Header().Get("X-Request-ID")); err != nil {
			fail(w, 503)
			return
		}
	}
	if _, err = tx.Exec(ctx, "DELETE FROM account_email_tokens WHERE account_id=$1 AND purpose=$2", id, purpose); err != nil || tx.Commit(ctx) != nil {
		fail(w, 503)
		return
	}
	if screen.MFA {
		bitmap := AuthenticatorQR(email, secret)
		var path strings.Builder
		for y, row := range bitmap {
			for x, dark := range row {
				if dark {
					fmt.Fprintf(&path, "M%d %dh1v1h-1z", x, y)
				}
			}
		}
		renderEmail(w, r, 200, emailScreen{Title: "Kunci autentikator staf", Message: "Simpan kunci ini sebelum meninggalkan halaman.", Secret: secret, QRSize: len(bitmap), QRPath: path.String()})
		return
	}
	if purpose == "invite" {
		renderEmail(w, r, 200, emailScreen{Title: "Undangan diterima", Message: "Alamat email terverifikasi. Anda dapat masuk dengan kata sandi baru."})
		return
	}
	if screen.Reset {
		s.queueEmail("changed", id, email, indonesian(r))
		renderEmail(w, r, 200, emailScreen{Title: "Kata sandi diperbarui", Message: "Sesi lama sudah dicabut. Masuk kembali dengan kata sandi baru."})
		return
	}
	renderEmail(w, r, 200, emailScreen{Title: "Email terverifikasi", Message: "Anda sekarang bisa masuk ke ZokuAccount."})
}

package release

import (
	"context"
	"crypto/rand"
	"encoding/hex"
	"errors"
	"fmt"
	"math/big"
	"net/http"
	"regexp"
	"time"

	"github.com/jackc/pgx/v5"
)

const loginEmailCookie = "__Host-zoku-login"
const loginEmailSeconds = 300

var loginEmailCode = regexp.MustCompile(`^[0-9]{8}$`)

func (s *Service) startLoginEmail(w http.ResponseWriter, r *http.Request, tx pgx.Tx, id, email string, device []byte) {
	select {
	case emailWork <- struct{}{}:
	default:
		fail(w, 503)
		return
	}
	handedOff := false
	defer func() {
		if !handedOff {
			<-emailWork
		}
	}()
	number, err := rand.Int(rand.Reader, big.NewInt(100_000_000))
	if err != nil {
		fail(w, 503)
		return
	}
	code, lang := fmt.Sprintf("%08d", number.Int64()), indonesian(r)
	browser := random()
	key := digest(browser)
	_, err = tx.Exec(r.Context(), `WITH expired AS (DELETE FROM account_login_challenges WHERE expires_at<=now())
INSERT INTO account_login_challenges(digest,proof,account_id,device_digest,expires_at)
VALUES($1,$2,$3,$4,now()+make_interval(secs=>$5))`, key, digest(browser+code), id, device, loginEmailSeconds)
	if err != nil || tx.Commit(r.Context()) != nil {
		fail(w, 503)
		return
	}
	handedOff = true
	go func() {
		defer func() { <-emailWork }()
		ctx, cancel := context.WithTimeout(context.Background(), 20*time.Second)
		defer cancel()
		body := say(lang, "Kode login ZokuAccount") + ": " + code + "\r\n\r\n" + say(lang, "Berlaku 5 menit. Abaikan email ini jika Anda tidak sedang masuk.") + "\r\n"
		if err := s.accountMail(ctx, email, say(lang, "Kode login ZokuAccount"), body); err != nil {
			_, _ = s.DB.Exec(ctx, "DELETE FROM account_login_challenges WHERE digest=$1", key)
			logMail("ZokuAccount: pengiriman kode login gagal", err)
		}
	}()
	cookie(w, loginEmailCookie, browser, loginEmailSeconds)
	http.Redirect(w, r, "/auth/login-email", http.StatusSeeOther)
}

func (s *Service) confirmLoginEmail(w http.ResponseWriter, r *http.Request) {
	app, ok := siteFor(r)
	if !ok || app.panel {
		fail(w, 404)
		return
	}
	if s.accountMail == nil {
		fail(w, 503)
		return
	}
	browser, err := r.Cookie(loginEmailCookie)
	if err != nil || len(browser.Value) != 43 {
		renderEmail(w, r, 400, emailScreen{Title: "Mulai login lagi", Message: "Sesi verifikasi tidak tersedia atau sudah kedaluwarsa."})
		return
	}
	screen := emailScreen{Title: "Verifikasi login", Path: "/auth/login-email", LoginCode: true, Message: "Masukkan kode delapan digit yang dikirim ke email ZokuAccount."}
	if r.Method == "GET" {
		renderEmail(w, r, 200, screen)
		return
	}
	if r.Header.Get("Origin") != app.origin {
		fail(w, 403)
		return
	}
	r.Body = http.MaxBytesReader(w, r.Body, 1024)
	if r.ParseForm() != nil {
		fail(w, 400)
		return
	}
	code := r.PostForm.Get("code")
	if !loginEmailCode.MatchString(code) {
		screen.Message = "Masukkan kode delapan digit."
		renderEmail(w, r, 400, screen)
		return
	}
	sum := digest(browser.Value)
	if !s.limitAuth(w, r, "login-email:global", 300) || !s.limitAuth(w, r, "login-email:"+hex.EncodeToString(sum), 5) {
		return
	}
	ctx := r.Context()
	tx, err := s.DB.Begin(ctx)
	if err != nil {
		fail(w, 503)
		return
	}
	defer tx.Rollback(ctx)
	var id string
	var device []byte
	err = tx.QueryRow(ctx, `SELECT c.account_id,t.device_digest FROM account_login_challenges t
JOIN local_credentials c ON c.account_id=t.account_id
JOIN accounts a ON a.id=c.account_id
WHERE t.digest=$1 AND t.proof=$2 AND t.expires_at>now()
AND a.active AND c.email_verified_at IS NOT NULL FOR UPDATE OF c`,
		sum, digest(browser.Value+code)).Scan(&id, &device)
	if errors.Is(err, pgx.ErrNoRows) {
		screen.Message = "Kode salah, sudah digunakan, atau sudah kedaluwarsa."
		renderEmail(w, r, 400, screen)
		return
	}
	if err != nil {
		fail(w, 503)
		return
	}
	tag, err := tx.Exec(ctx, "DELETE FROM account_login_challenges WHERE digest=$1 AND expires_at>now()", sum)
	if err != nil {
		fail(w, 503)
		return
	}
	if tag.RowsAffected() != 1 {
		fail(w, 400)
		return
	}
	cookie(w, loginEmailCookie, "", -1)
	finishAccountLogin(w, r, tx, app, id, device, nil)
}

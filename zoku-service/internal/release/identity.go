package release

import (
	"context"
	"crypto/rand"
	"crypto/sha256"
	"crypto/subtle"
	"encoding/base64"
	"errors"
	"net/http"
	"net/url"
	"os"
	"slices"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"
)

const sessionName = "__Host-zoku"

type site struct {
	origin string
	panel  bool
}

func siteOrigin(name string) string {
	if origin := os.Getenv(name + "_ORIGIN"); origin != "" {
		return origin
	}
	if name == "PANEL" {
		return "http://127.0.0.1:5174"
	}
	return "http://localhost:5173"
}

func localPanelPasswordOnly(origin string) bool {
	if os.Getenv("ZOKU_ENV") != "local" || os.Getenv("ZOKU_LOCAL_PANEL_PASSWORD_ONLY") != "1" {
		return false
	}
	u, err := url.Parse(origin)
	return err == nil && u.Scheme == "http" && u.User == nil && u.Path == "" &&
		u.RawQuery == "" && !u.ForceQuery && u.Fragment == "" &&
		(u.Hostname() == "localhost" || u.Hostname() == "127.0.0.1")
}

func siteFor(r *http.Request) (site, bool) {
	for _, name := range []string{"WEB", "PANEL"} {
		origin := siteOrigin(name)
		u, e := url.Parse(origin)
		if e == nil && u.Host == r.Host && u.Host != "" && (u.Scheme == "https" || u.Scheme == "http" && (u.Hostname() == "localhost" || u.Hostname() == "127.0.0.1")) {
			return site{origin, name == "PANEL"}, true
		}
	}
	return site{}, false
}
func random() string {
	var b [32]byte
	rand.Read(b[:])
	return base64.RawURLEncoding.EncodeToString(b[:])
}
func digest(value string) []byte { d := sha256.Sum256([]byte(value)); return d[:] }
func cookie(w http.ResponseWriter, name, value string, seconds int) {
	http.SetCookie(w, &http.Cookie{Name: name, Value: value, Secure: true, HttpOnly: true, Path: "/", SameSite: http.SameSiteLaxMode, MaxAge: seconds})
}

type principal struct {
	ID, Name, CSRF, Issuer string
	Roles                  []string
	AuthTime               *time.Time
}

func (p principal) canPanel() bool {
	return p.AuthTime != nil && slices.Contains(p.Roles, "admin")
}
func (s *Service) browser(r *http.Request, app site) (principal, int) {
	var p principal
	c, e := r.Cookie(sessionName)
	if e != nil {
		return p, 401
	}
	e = s.DB.QueryRow(r.Context(), `SELECT a.id,a.display_name,a.issuer,w.csrf,w.authenticated_at,
 ARRAY(SELECT role FROM account_roles WHERE account_id=a.id ORDER BY role)
 FROM web_sessions w JOIN accounts a ON a.id=w.account_id WHERE w.digest=$1 AND w.host=$2 AND w.expires_at>now() AND a.active AND a.issuer=$3`, digest(c.Value), app.origin, localIssuer).Scan(&p.ID, &p.Name, &p.Issuer, &p.CSRF, &p.AuthTime, &p.Roles)
	if errors.Is(e, pgx.ErrNoRows) {
		return p, 401
	}
	if e != nil {
		return p, 503
	}
	if app.panel && !p.canPanel() {
		return p, 403
	}
	if r.Method != "GET" && r.Method != "HEAD" && (r.Header.Get("Origin") != app.origin || subtle.ConstantTimeCompare([]byte(p.CSRF), []byte(r.Header.Get("X-CSRF-Token"))) != 1) {
		return p, 403
	}
	return p, 0
}

func (s *Service) nativePrincipal(ctx context.Context, token, audience string) (principal, int) {
	var p principal
	if len(token) != 43 {
		return p, 401
	}
	err := s.DB.QueryRow(ctx, `SELECT a.id,a.display_name,a.issuer,n.authenticated_at,
 ARRAY(SELECT role FROM account_roles WHERE account_id=a.id ORDER BY role)
 FROM native_sessions n JOIN accounts a ON a.id=n.account_id
 WHERE n.digest=$1 AND n.audience=$2 AND n.expires_at>now() AND a.active AND a.issuer=$3`, digest(token), audience, localIssuer).Scan(&p.ID, &p.Name, &p.Issuer, &p.AuthTime, &p.Roles)
	if errors.Is(err, pgx.ErrNoRows) {
		return p, 401
	}
	if err != nil {
		return p, 503
	}
	if audience == "cli" && !p.canPanel() {
		return p, 403
	}
	return p, 0
}
func (s *Service) bearer(ctx context.Context, auth string) (principal, int) {
	token, ok := strings.CutPrefix(auth, "Bearer ")
	if !ok {
		return principal{}, 401
	}
	if s.localToken == "" || subtle.ConstantTimeCompare([]byte(token), []byte(s.localToken)) != 1 {
		return s.nativePrincipal(ctx, token, "cli")
	}
	p := principal{Issuer: "local-lab"}
	now := time.Now()
	p.AuthTime = &now
	err := s.DB.QueryRow(ctx, `SELECT id,display_name,ARRAY(SELECT role FROM account_roles WHERE account_id=a.id ORDER BY role)
 FROM accounts a WHERE active AND issuer='local-lab' AND subject='operator'`).Scan(&p.ID, &p.Name, &p.Roles)
	if errors.Is(err, pgx.ErrNoRows) {
		return p, 403
	}
	if err != nil {
		return p, 503
	}
	return p, 0
}
func (s *Service) Staff(ctx context.Context, auth string) (string, int) {
	p, status := s.bearer(ctx, auth)
	if status != 0 {
		return "", status
	}
	if !p.canPanel() {
		return "", 403
	}
	return p.ID, 0
}
func (s *Service) identityRoutes(m *http.ServeMux) {
	m.HandleFunc("GET /auth/account.css", accountStyles)
	m.HandleFunc("GET /auth/account.js", accountScript)
	for _, path := range []string{"session", "check-staff"} {
		m.HandleFunc("GET /auth/"+path, s.auth)
	}
	for _, path := range []string{"login", "register", "device"} {
		for _, method := range []string{"GET", "POST"} {
			m.HandleFunc(method+" /auth/"+path, func(w http.ResponseWriter, r *http.Request) {
				app, ok := siteFor(r)
				if !ok {
					fail(w, 403)
					return
				}
				s.localForm(w, r, app)
			})
		}
	}
	for _, path := range []string{"email", "verify-email", "recover", "reset-password", "accept-invite", "staff-mfa"} {
		for _, method := range []string{"GET", "POST"} {
			m.HandleFunc(method+" /auth/"+path, s.accountEmailForm)
		}
	}
	m.HandleFunc("POST /auth/passkey/options", s.passkeyLoginStart)
	m.HandleFunc("POST /auth/passkey", s.passkeyLogin)
	m.HandleFunc("GET /api/v1/staff/passkeys", s.passkeys)
	m.HandleFunc("POST /api/v1/staff/passkeys", s.passkeys)
	m.HandleFunc("POST /api/v1/staff/passkeys/options", s.passkeys)
	m.HandleFunc("DELETE /api/v1/staff/passkeys/{id}", s.passkeys)
	m.HandleFunc("GET /auth/login-email", s.confirmLoginEmail)
	m.HandleFunc("POST /auth/login-email", s.confirmLoginEmail)
	m.HandleFunc("POST /api/v1/auth/device", s.deviceStart)
	m.HandleFunc("POST /api/v1/auth/token", s.deviceToken)
	m.HandleFunc("POST /api/v1/auth/logout", s.nativeLogout)
	m.HandleFunc("GET /api/v1/staff/accounts", s.manage)
	m.HandleFunc("POST /api/v1/staff/accounts", s.manage)
	m.HandleFunc("PATCH /api/v1/staff/accounts/{id}", s.manage)
	m.HandleFunc("POST /api/v1/staff/accounts/{id}/actions", s.manage)
	m.HandleFunc("POST /auth/logout", s.auth)
	m.HandleFunc("GET /api/v1/me", s.auth)
	m.HandleFunc("GET /api/v1/staff/session", func(w http.ResponseWriter, r *http.Request) {
		p, status := s.bearer(r.Context(), r.Header.Get("Authorization"))
		if status != 0 {
			fail(w, status)
			return
		}
		if !p.canPanel() {
			fail(w, 403)
			return
		}
		s.me(w, r, p)
	})
	for _, route := range []string{"GET /accounts/{id}", "PUT /accounts/{id}/roles", "GET /audit"} {
		m.HandleFunc(strings.Replace(route, " /", " /api/v1/staff/", 1), s.manage)
	}
}
func (s *Service) auth(w http.ResponseWriter, r *http.Request) {
	app, ok := siteFor(r)
	if r.URL.Path == "/api/v1/me" && r.Header.Get("Authorization") != "" {
		if player, status := s.launcher(r.Context(), r.Header.Get("Authorization")); status == 0 {
			s.me(w, r, player)
			return
		}
		p, code := s.bearer(r.Context(), r.Header.Get("Authorization"))
		if code != 0 {
			fail(w, code)
			return
		}
		s.me(w, r, p)
		return
	}
	if !ok {
		fail(w, 403)
		return
	}
	ctx := r.Context()
	p, code := s.browser(r, app)
	if code == 401 && app.panel && r.URL.Path == "/auth/check-staff" && os.Getenv("ZOKU_ENV") == "staging" {
		http.Redirect(w, r, "/auth/login", http.StatusSeeOther)
		return
	}
	if r.URL.Path == "/auth/session" && code == 401 {
		reply(w, 200, data{"authenticated": false, "configured": true, "email_enabled": s.accountMail != nil})
		return
	}
	if code != 0 {
		fail(w, code)
		return
	}
	switch r.URL.Path {
	case "/auth/session":
		session := data{"authenticated": true, "csrf_token": p.CSRF, "email_enabled": s.accountMail != nil}
		if app.panel {
			session["profile"] = data{"account_id": p.ID, "display_name": p.Name, "roles": p.Roles}
		}
		reply(w, 200, session)
	case "/auth/check-staff":
		if !app.panel {
			fail(w, 403)
			return
		}
		w.WriteHeader(204)
	case "/api/v1/me":
		s.me(w, r, p)
	case "/auth/logout":
		c, _ := r.Cookie(sessionName)
		if _, e := s.DB.Exec(ctx, "DELETE FROM web_sessions WHERE digest=$1", digest(c.Value)); e != nil {
			fail(w, 503)
			return
		}
		cookie(w, sessionName, "", -1)
		w.WriteHeader(204)
	}
}
func (s *Service) me(w http.ResponseWriter, r *http.Request, p principal) {
	var active bool
	if e := s.DB.QueryRow(r.Context(), "SELECT EXISTS(SELECT FROM support_grants WHERE account_id=$1 AND revoked_at IS NULL AND starts_at<=now() AND (ends_at IS NULL OR ends_at>now()))", p.ID).Scan(&active); e != nil {
		fail(w, 503)
		return
	}
	reply(w, 200, data{"data": data{"account_id": p.ID, "display_name": p.Name, "roles": p.Roles, "support_active": active}})
}

package release

import (
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"net/url"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/google/uuid"
	"github.com/jackc/pgx/v5/pgxpool"
)

func TestIdentity(t *testing.T) {
	dsn := os.Getenv("F2_TEST_DATABASE_URL")
	if dsn == "" {
		t.Skip("set F2_TEST_DATABASE_URL untuk uji integrasi")
	}
	ctx := context.Background()
	must := func(e error) {
		t.Helper()
		if e != nil {
			t.Fatal(e)
		}
	}
	cfg, e := pgxpool.ParseConfig(dsn)
	must(e)
	schema := "lab_" + strings.ReplaceAll(uuid.NewString(), "-", "")
	cfg.ConnConfig.RuntimeParams["search_path"] = schema
	db, e := pgxpool.NewWithConfig(ctx, cfg)
	must(e)
	defer db.Close()
	exec := func(query string, args ...any) { t.Helper(); _, e := db.Exec(ctx, query, args...); must(e) }
	exec("CREATE SCHEMA " + schema)
	defer exec("DROP SCHEMA " + schema + " CASCADE")
	migrations, e := filepath.Glob("../../db/migrations/*.sql")
	must(e)
	for _, f := range migrations {
		sql, e := os.ReadFile(f)
		must(e)
		exec(strings.Split(string(sql), "-- +goose Down")[0])
	}
	const web = "http://localhost:5173"
	const panel = "http://127.0.0.1:5174"
	t.Setenv("WEB_ORIGIN", web)
	t.Setenv("PANEL_ORIGIN", panel)
	t.Setenv("ZOKU_ENV", "staging")
	t.Setenv("ZOKU_LOCAL_PANEL_PASSWORD_ONLY", "1")
	s := &Service{DB: db}
	const password = "labpass8"
	for _, u := range []string{"player", "first"} {
		_, err := s.registerLocal(ctx, u, password, "")
		must(err)
	}
	h := s.Handler()
	type session struct{ origin, token, csrf, bearer, challenge string }
	call := func(a session, method, path, body, rev string, want int) *httptest.ResponseRecorder {
		t.Helper()
		req := httptest.NewRequest(method, a.origin+path, strings.NewReader(body))
		if a.token != "" {
			req.AddCookie(&http.Cookie{Name: sessionName, Value: a.token})
		}
		if a.challenge != "" {
			req.AddCookie(&http.Cookie{Name: loginEmailCookie, Value: a.challenge})
		}
		if a.bearer != "" {
			req.Header.Set("Authorization", "Bearer "+a.bearer)
		}
		req.Header.Set("Origin", a.origin)
		if strings.HasPrefix(path, "/auth/") || strings.HasPrefix(path, "/api/v1/auth/") {
			req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
		}
		req.Header.Set("X-CSRF-Token", a.csrf)
		req.Header.Set("Idempotency-Key", uuid.NewString())
		req.Header.Set("If-Match", rev)
		w := httptest.NewRecorder()
		h.ServeHTTP(w, req)
		if w.Code != want {
			t.Fatalf("%s %s: %d, ingin %d: %s", method, path, w.Code, want, w.Body.String())
		}
		return w
	}
	staffCode := func(sub string) string {
		var key []byte
		var last int64
		must(db.QueryRow(ctx, "SELECT totp_key,last_totp_step FROM local_credentials WHERE username=$1", sub).Scan(&key, &last))
		step := time.Now().Unix()/30 - 1
		if step <= last {
			step = last + 1
		}
		return totpValue(key, step)
	}
	login := func(origin, sub, code string, want int) session {
		a := session{origin: origin}
		body := url.Values{"username": {sub}, "password": {password}, "totp": {code}}.Encode()
		w := call(a, "POST", "/auth/login", body, "", want)
		if want != 303 {
			return a
		}
		for _, c := range w.Result().Cookies() {
			if c.Name == sessionName && c.Secure && c.HttpOnly && c.Domain == "" {
				a.token = c.Value
			}
		}
		var info struct {
			CSRF string `json:"csrf_token"`
		}
		must(json.Unmarshal(call(a, "GET", "/auth/session", "", "", 200).Body.Bytes(), &info))
		a.csrf = info.CSRF
		if a.csrf == "" {
			t.Fatal("missing CSRF")
		}
		return a
	}
	registration := call(session{origin: web}, "GET", "/auth/register", "", "", 200)
	if registration.Header().Get("Referrer-Policy") != "strict-origin" ||
		!strings.Contains(registration.Body.String(), `href="/auth/account.css"`) ||
		!strings.Contains(registration.Body.String(), `minlength="8"`) ||
		strings.Contains(registration.Body.String(), `name="totp"`) {
		t.Fatal("formulir pendaftaran harus mendukung POST dari browser tanpa autentikator staf")
	}
	styles := call(session{origin: web}, "GET", "/auth/account.css", "", "", 200)
	if styles.Header().Get("Content-Type") != "text/css; charset=utf-8" {
		t.Fatal("stylesheet akun harus dikirim sebagai CSS")
	}
	call(session{origin: panel}, "GET", "/auth/register", "", "", 404)
	signup := session{origin: web}
	shortForm := url.Values{"username": {"new-player"}, "password": {"seven77"}}.Encode()
	call(signup, "POST", "/auth/register", shortForm, "", 400)
	form := url.Values{"username": {"new-player"}, "password": {password}}.Encode()
	foreignSignup := httptest.NewRequest("POST", web+"/auth/register", strings.NewReader(form))
	foreignSignup.Header.Set("Origin", "null")
	foreignReply := httptest.NewRecorder()
	h.ServeHTTP(foreignReply, foreignSignup)
	if foreignReply.Code != 403 {
		t.Fatal("origin yang tidak dapat diverifikasi ditolak")
	}
	call(signup, "POST", "/auth/register", form, "", 303)
	call(signup, "POST", "/auth/register", form, "", 409)
	user := login(web, "player", "", 303)
	login(panel, "player", "", 403)
	must(s.Bootstrap(ctx, "first"))
	if s.Bootstrap(ctx, "player") == nil {
		t.Fatal("bootstrap berulang")
	}
	t.Setenv("ZOKU_ENV", "local")
	localPanel := call(session{origin: panel}, "GET", "/auth/login", "", "", 200)
	if strings.Contains(localPanel.Body.String(), `name="totp"`) {
		t.Fatal("panel loopback lab masih menampilkan autentikator")
	}
	localAdmin := login(panel, "first", "", 303)
	call(localAdmin, "GET", "/auth/check-staff", "", "", 204)
	login(panel, "player", "", 403)
	t.Setenv("ZOKU_ENV", "staging")
	stagingPanel := call(session{origin: panel}, "GET", "/auth/login", "", "", 200)
	if !strings.Contains(stagingPanel.Body.String(), `name="totp"`) {
		t.Fatal("staging harus tetap menampilkan autentikator staf")
	}
	_, err := s.EnrollStaff(ctx, "first")
	must(err)
	login(panel, "first", "", 403)
	code := staffCode("first")
	admin := login(panel, "first", code, 303)
	panelAdmin := admin
	login(panel, "first", code, 403)
	const staff = "/api/v1/staff/"
	call(user, "GET", staff+"audit", "", "", 403)
	call(user, "GET", "/auth/check-staff", "", "", 403)
	call(admin, "GET", "/auth/check-staff", "", "", 204)
	call(admin, "GET", staff+"audit?from=invalid", "", "", 400)
	badOrigin := httptest.NewRequest("POST", panel+"/auth/logout", nil)
	badOrigin.AddCookie(&http.Cookie{Name: sessionName, Value: admin.token})
	badOrigin.Header.Set("Origin", web)
	badOrigin.Header.Set("X-CSRF-Token", admin.csrf)
	response := httptest.NewRecorder()
	h.ServeHTTP(response, badOrigin)
	if response.Code != 403 {
		t.Fatal("origin lintas host diterima")
	}
	call(session{origin: panel, token: user.token}, "GET", staff+"audit", "", "", 401)
	call(session{origin: panel, token: admin.token}, "POST", staff+"accounts", "{}", "", 403)
	var playerID, adminID string
	must(db.QueryRow(ctx, "SELECT id FROM accounts WHERE subject='player'").Scan(&playerID))
	must(db.QueryRow(ctx, "SELECT id FROM accounts WHERE subject='first'").Scan(&adminID))
	setRoles := func(id, roles, rev string, want int) {
		call(admin, "PUT", staff+"accounts/"+id+"/roles", `{"roles":`+roles+`,"reason":"test"}`, rev, want)
	}
	setRoles(adminID, "[]", etag(1), 409)
	call(admin, "GET", staff+"accounts/"+playerID, "", "", 200)
	setRoles(playerID, `["moderator"]`, etag(1), 422)
	exec("INSERT INTO account_roles VALUES($1,'moderator'),($1,'release'),($1,'operator')", playerID)
	exec("UPDATE accounts SET revision=2 WHERE id=$1", playerID)
	exec("UPDATE local_credentials SET totp_key=(SELECT totp_key FROM local_credentials WHERE account_id=$2) WHERE account_id=$1", playerID, adminID)
	legacy := session{origin: panel, token: random(), bearer: random()}
	exec("INSERT INTO web_sessions VALUES($1,$2,$3,'legacy-csrf',now(),now()+interval '1 minute')", digest(legacy.token), playerID, panel)
	exec("INSERT INTO native_sessions VALUES($1,$2,'cli',now(),now()+interval '1 minute')", digest(legacy.bearer), playerID)
	login(panel, "player", staffCode("player"), 403)
	call(session{origin: panel, token: legacy.token}, "GET", "/auth/check-staff", "", "", 403)
	call(legacy, "GET", staff+"audit", "", "", 403)
	call(legacy, "GET", staff+"accounts", "", "", 403)
	call(legacy, "GET", staff+"accounts/"+adminID, "", "", 403)
	call(admin, "PUT", staff+"accounts/"+playerID+"/roles", `{"roles":[],"reason":"test"}`, etag(1), 412)
	device := call(session{origin: web}, "POST", "/api/v1/auth/device", "client_id=launcher", "", 200)
	var pair struct {
		Device string `json:"device_code"`
		User   string `json:"user_code"`
	}
	must(json.Unmarshal(device.Body.Bytes(), &pair))
	poll := url.Values{"client_id": {"launcher"}, "device_code": {pair.Device}}.Encode()
	call(session{origin: web}, "POST", "/api/v1/auth/token", poll, "", 400)
	approve := url.Values{"username": {"player"}, "password": {password}, "code": {pair.User}}.Encode()
	call(session{origin: web}, "POST", "/auth/device", approve, "", 200)
	grantToken := call(session{origin: web}, "POST", "/api/v1/auth/token", poll, "", 200)
	var token struct {
		Access string `json:"access_token"`
	}
	must(json.Unmarshal(grantToken.Body.Bytes(), &token))
	call(session{origin: web}, "POST", "/api/v1/auth/token", poll, "", 400)
	native := session{origin: web, bearer: token.Access}
	call(native, "GET", "/api/v1/me", "", "", 200)
	call(native, "GET", staff+"audit", "", "", 401)
	call(native, "GET", "/api/v1/servers/kazoku/active-release", "", "", 404)
	if os.Getenv("F3_RUST_TEST") != "" {
		exercisePack(t, s)
	}
	call(native, "POST", "/api/v1/auth/logout", "", "", 204)
	call(native, "GET", "/api/v1/me", "", "", 401)
	bearer := func(id string) session {
		token := random()
		exec("INSERT INTO native_sessions VALUES($1,$2,'cli',now(),now()+interval '10 minutes')", digest(token), id)
		return session{origin: web, bearer: token}
	}
	device = call(session{origin: web}, "POST", "/api/v1/auth/device", "client_id=cli", "", 200)
	must(json.Unmarshal(device.Body.Bytes(), &pair))
	cliPoll := url.Values{"client_id": {"cli"}, "device_code": {pair.Device}}
	cliApprove := url.Values{"username": {"first"}, "password": {password}, "code": {pair.User}}
	call(session{origin: web}, "POST", "/auth/device", cliApprove.Encode(), "", 403)
	cliApprove.Set("totp", staffCode("first"))
	call(session{origin: web}, "POST", "/auth/device", cliApprove.Encode(), "", 200)
	cliPoll.Set("client_id", "launcher")
	call(session{origin: web}, "POST", "/api/v1/auth/token", cliPoll.Encode(), "", 400)
	cliPoll.Set("client_id", "cli")
	grantToken = call(session{origin: web}, "POST", "/api/v1/auth/token", cliPoll.Encode(), "", 200)
	must(json.Unmarshal(grantToken.Body.Bytes(), &token))
	cli := session{origin: web, bearer: token.Access}
	call(cli, "GET", staff+"audit", "", "", 200)
	call(cli, "POST", "/api/v1/auth/logout", "", "", 204)
	call(cli, "GET", staff+"session", "", "", 401)
	setRoles(playerID, "[]", etag(2), 200)
	call(admin, "POST", staff+"operations", `{"action":"grant","id":"`+playerID+`","plan":"monthly","reason":"uji"}`, etag(1), 403)

	// Alamat server Minecraft dan undangan Discord diisi dari Panel.
	t.Setenv("GAME_STATUS_ADDR", "127.0.0.1:2")
	t.Setenv("DISCORD_INVITE", "https://discord.gg/cadangan")
	publicStatus := func() string {
		return call(session{origin: web}, "GET", "/api/v1/public/servers/kazoku", "", "", 200).Body.String()
	}
	connections := func(address, invite string, revision int64, want int) {
		body, _ := json.Marshal(map[string]string{"action": "connections", "address": address, "discord": invite, "reason": "uji"})
		call(admin, "POST", staff+"operations", string(body), etag(revision), want)
	}
	if got := publicStatus(); !strings.Contains(got, "discord.gg/cadangan") || !strings.Contains(got, `"join_address":""`) || strings.Contains(got, "127.0.0.1:2") {
		t.Fatal("tanpa isian Panel harus memakai variabel lingkungan: " + got)
	}
	t.Setenv("GAME_STATUS_ADDR", "")
	connections("mc.example.test", "https://jahat.example/x", 1, 422)
	connections("bukan alamat", "", 1, 422)
	connections("mc.example.test:99999", "", 1, 422)
	connections("127.0.0.1:1", "https://discord.gg/panel", 1, 204)
	if got := publicStatus(); !strings.Contains(got, "discord.gg/panel") || !strings.Contains(got, `"status":"offline"`) || !strings.Contains(got, `"join_address":"127.0.0.1:1"`) {
		t.Fatal("isian Panel harus langsung berlaku: " + got)
	}
	saved := call(admin, "GET", staff+"operations", "", "", 200).Body.String()
	for _, want := range []string{`127.0.0.1:1`, `https://discord.gg/panel`} {
		if !strings.Contains(saved, want) {
			t.Fatal(saved)
		}
	}
	connections("mc.example.test", "", 2, 204)
	if saved = call(admin, "GET", staff+"operations", "", "", 200).Body.String(); !strings.Contains(saved, "mc.example.test:25565") {
		t.Fatal("port bawaan tidak ditambahkan: " + saved)
	}
	connections("", "", 3, 204)
	if got := publicStatus(); !strings.Contains(got, "discord.gg/cadangan") || !strings.Contains(got, `"status":"unknown"`) {
		t.Fatal("isian kosong harus kembali ke variabel lingkungan: " + got)
	}
	if audit := call(admin, "GET", staff+"audit?target="+playerID, "", "", 200); !strings.Contains(audit.Body.String(), "roles.changed") {
		t.Fatal(audit.Body.String())
	}
	call(admin, "GET", staff+"members", "", "", 404)
	call(admin, "GET", staff+"servers/kazoku/whitelist", "", "", 404)
	call(legacy, "GET", staff+"audit", "", "", 401)
	call(bearer(playerID), "GET", staff+"audit", "", "", 403)
	exec("UPDATE web_sessions SET expires_at=now() WHERE digest=$1", digest(user.token))
	call(user, "GET", "/api/v1/me", "", "", 401)
	user = login(web, "player", "", 303)
	call(user, "POST", "/auth/logout", "", "", 204)
	call(user, "GET", "/api/v1/me", "", "", 401)
	exec("UPDATE web_sessions SET authenticated_at=now()-interval '10 minutes'")
	setRoles(playerID, `["admin"]`, etag(3), 403)
	if old := call(admin, "POST", staff+"accounts", `{"action":"invite","reason":"uji"}`, "", 403); !strings.Contains(old.Body.String(), "reauth_required") {
		t.Fatal("Panel harus tahu bahwa admin perlu masuk ulang: " + old.Body.String())
	}

	s.requireLoginEmail = true
	login(web, "player", "", 503)
	mail := make(chan string, 8)
	s.accountMail = func(_ context.Context, recipient, subject, body string) error {
		mail <- recipient + "\n" + body
		return nil
	}
	waitMail := func(recipient string) string {
		t.Helper()
		select {
		case message := <-mail:
			if !strings.HasPrefix(message, recipient+"\n") {
				t.Fatal("alamat penerima salah")
			}
			return message
		case <-time.After(5 * time.Second):
			t.Fatal("email simulasi tidak terkirim")
			return ""
		}
	}
	linkToken := func(path, recipient string) string {
		t.Helper()
		for _, part := range strings.Fields(waitMail(recipient)) {
			if strings.HasPrefix(part, web+path+"?") {
				link, err := url.Parse(part)
				must(err)
				return link.Query().Get("token")
			}
		}
		t.Fatal("tautan email tidak ditemukan")
		return ""
	}
	const email = "mail-user@example.test"
	const username = "mail-user"
	startEmail := func(path string, fields url.Values) (session, string) {
		t.Helper()
		out := call(signup, "POST", path, fields.Encode(), "", 303)
		if out.Header().Get("Location") != "/auth/login-email" {
			t.Fatal("login harus menuju verifikasi email")
		}
		pending := session{origin: web}
		for _, c := range out.Result().Cookies() {
			if c.Name == loginEmailCookie && c.Secure && c.HttpOnly {
				pending.challenge = c.Value
			}
			if c.Name == sessionName {
				t.Fatal("sesi dibuat sebelum kode email diperiksa")
			}
		}
		_, body, _ := strings.Cut(waitMail(email), "ZokuAccount sign-in code: ")
		code, _, _ := strings.Cut(body, "\r\n")
		if pending.challenge == "" || !loginEmailCode.MatchString(code) {
			t.Fatal("cookie tantangan atau kode email tidak valid")
		}
		return pending, url.Values{"code": {code}}.Encode()
	}
	mailForm := url.Values{"username": {username}, "password": {password}, "email": {email}}
	call(signup, "POST", "/auth/register", mailForm.Encode(), "", 201)
	login(web, username, "", 403)
	verify := linkToken("/auth/verify-email", email)
	call(signup, "GET", "/auth/verify-email?token="+verify, "", "", 200)
	login(web, username, "", 403)
	call(signup, "POST", "/auth/verify-email", "token="+verify, "", 200)
	call(signup, "POST", "/auth/verify-email", "token="+verify, "", 400)
	pending, verifyLogin := startEmail("/auth/login", mailForm)
	call(pending, "GET", "/auth/login-email", "", "", 200)
	call(pending, "GET", "/api/v1/me", "", "", 401)
	call(signup, "POST", "/auth/login-email", verifyLogin, "", 400)
	wrongCode := "code=11111111"
	if wrongCode == verifyLogin {
		wrongCode = "code=22222222"
	}
	call(pending, "POST", "/auth/login-email", wrongCode, "", 400)
	out := call(pending, "POST", "/auth/login-email", verifyLogin, "", 303)
	emailSession := session{origin: web}
	for _, c := range out.Result().Cookies() {
		if c.Name == sessionName {
			emailSession.token = c.Value
		}
	}
	call(emailSession, "GET", "/api/v1/me", "", "", 200)
	call(pending, "POST", "/auth/login-email", verifyLogin, "", 400)

	device = call(signup, "POST", "/api/v1/auth/device", "client_id=launcher", "", 200)
	must(json.Unmarshal(device.Body.Bytes(), &pair))
	poll = url.Values{"client_id": {"launcher"}, "device_code": {pair.Device}}.Encode()
	devicePending, deviceVerification := startEmail("/auth/device", url.Values{"username": {username}, "password": {password}, "code": {pair.User}})
	if out := call(signup, "POST", "/api/v1/auth/token", poll, "", 400); !strings.Contains(out.Body.String(), "authorization_pending") {
		t.Fatal("Launcher belum boleh memperoleh token")
	}
	call(devicePending, "POST", "/auth/login-email", deviceVerification, "", 200)
	call(signup, "POST", "/api/v1/auth/token", poll, "", 200)
	var emailID string
	must(db.QueryRow(ctx, "SELECT account_id FROM local_credentials WHERE username=$1", username).Scan(&emailID))
	emailNative := session{origin: web, bearer: random()}
	exec("INSERT INTO native_sessions VALUES($1,$2,'launcher',NULL,now()+interval '10 minutes')", digest(emailNative.bearer), emailID)

	recover := call(signup, "POST", "/auth/recover", "email="+email, "", 202)
	unknown := call(signup, "POST", "/auth/recover", "email=unknown@example.test", "", 202)
	if recover.Body.String() != unknown.Body.String() {
		t.Fatal("respons permintaan reset berbeda untuk email tak dikenal")
	}
	reset := linkToken("/auth/reset-password", email)
	beforeReset, oldVerification := startEmail("/auth/login", mailForm)
	call(signup, "POST", "/auth/verify-email", "token="+reset, "", 400)
	call(emailSession, "GET", "/api/v1/me", "", "", 200)
	resetForm := url.Values{"token": {reset}, "password": {"kata sandi fixture pengganti"}, "confirm": {"berbeda"}}
	call(signup, "POST", "/auth/reset-password", resetForm.Encode(), "", 400)
	resetForm.Set("confirm", resetForm.Get("password"))
	call(signup, "POST", "/auth/reset-password", resetForm.Encode(), "", 200)
	waitMail(email)
	call(signup, "POST", "/auth/reset-password", resetForm.Encode(), "", 400)
	call(emailSession, "GET", "/api/v1/me", "", "", 401)
	call(emailNative, "GET", "/api/v1/me", "", "", 401)
	call(beforeReset, "POST", "/auth/login-email", oldVerification, "", 400)
	login(web, username, "", 401)
	mailForm.Set("password", resetForm.Get("password"))
	next, nextCode := startEmail("/auth/login", mailForm)
	call(next, "POST", "/auth/login-email", nextCode, "", 303)

	admin = bearer(adminID)
	exerciseLauncherRelease(t, s, "windows-x86_64", "9.0.0", func(r *http.Request) { r.Header.Set("Authorization", "Bearer "+admin.bearer) })
	authorizePanel := func(r *http.Request) {
		r.Host = strings.TrimPrefix(panel, "http://")
		r.AddCookie(&http.Cookie{Name: sessionName, Value: panelAdmin.token})
		r.Header.Set("Origin", panel)
		r.Header.Set("X-CSRF-Token", panelAdmin.csrf)
	}
	exerciseLauncherRelease(t, s, "windows-x86_64", "9.1.0", authorizePanel)
	exerciseLauncherRelease(t, s, debLauncher, "9.1.0", authorizePanel)
	exercisePlayers(t, s, admin.bearer)
	accounts := staff + "accounts"
	result := call(admin, "GET", accounts+"?q="+email, "", "", 200)
	if !strings.Contains(result.Body.String(), emailID) || strings.Contains(result.Body.String(), "password_hash") {
		t.Fatal("data direktori akun salah")
	}
	detail := func(id string) string { return call(admin, "GET", accounts+"/"+id, "", "", 200).Header().Get("ETag") }
	call(admin, "PATCH", accounts+"/"+adminID, `{"action":"edit","name":"Admin","active":false,"reason":"uji"}`, detail(adminID), 409)
	call(admin, "PATCH", accounts+"/"+emailID, `{"action":"edit","name":"Nama baru","active":false,"reason":"uji"}`, etag(999), 412)
	call(admin, "PATCH", accounts+"/"+emailID, `{"action":"edit","name":"Nama baru","active":false,"reason":"uji"}`, detail(emailID), 200)
	call(signup, "POST", "/auth/login", mailForm.Encode(), "", 401)
	call(admin, "PATCH", accounts+"/"+emailID, `{"action":"edit","name":"Nama baru","active":true,"reason":"uji"}`, detail(emailID), 200)
	next, nextCode = startEmail("/auth/login", mailForm)
	call(next, "POST", "/auth/login-email", nextCode, "", 303)
	call(admin, "POST", accounts+"/"+emailID+"/actions", `{"action":"revoke-sessions","reason":"uji"}`, detail(emailID), 200)
	var sessions int
	must(db.QueryRow(ctx, "SELECT count(*) FROM web_sessions WHERE account_id=$1", emailID).Scan(&sessions))
	if sessions != 0 {
		t.Fatal("sesi tidak dicabut")
	}
	call(admin, "POST", accounts+"/"+emailID+"/actions", `{"action":"send-reset","reason":"uji"}`, detail(emailID), 200)
	_ = linkToken("/auth/reset-password", email)

	const inviteAddress = "invited-staff@example.test"
	invited := call(admin, "POST", accounts, `{"action":"invite","username":"invited-staff","email":"invited-staff@example.test","name":"Staf baru","reason":"uji"}`, "", 201)
	var invitedAccount struct{ Data struct{ ID string } }
	must(json.Unmarshal(invited.Body.Bytes(), &invitedAccount))
	invitee := invitedAccount.Data.ID
	invite := linkToken("/auth/accept-invite", inviteAddress)
	inviteForm := url.Values{"token": {invite}, "password": {password}, "confirm": {password}}.Encode()
	call(signup, "POST", "/auth/accept-invite", inviteForm, "", 200)
	call(signup, "POST", "/auth/accept-invite", inviteForm, "", 400)
	call(admin, "PUT", accounts+"/"+invitee+"/roles", `{"roles":["admin"],"reason":"uji"}`, detail(invitee), 200)
	call(admin, "POST", accounts+"/"+invitee+"/actions", `{"action":"setup-mfa","reason":"uji"}`, detail(invitee), 200)
	mfaToken := linkToken("/auth/staff-mfa", inviteAddress)
	mfaForm := url.Values{"token": {mfaToken}, "password": {password}}.Encode()
	mfaResult := call(signup, "POST", "/auth/staff-mfa", mfaForm, "", 200)
	if !strings.Contains(mfaResult.Body.String(), "<code>") {
		t.Fatal("kunci tidak tampil pada pemilik akun")
	}
	call(admin, "POST", accounts+"/"+invitee+"/actions", `{"action":"setup-mfa","reason":"uji"}`, detail(invitee), 409)
	login(panel, "invited-staff", staffCode("invited-staff"), 303)
	deleteForm := `{"action":"delete","reason":"uji penghapusan","confirm":"HAPUS"}`
	deletePath := accounts + "/" + emailID + "/actions"
	call(admin, "POST", accounts+"/"+adminID+"/actions", deleteForm, detail(adminID), 409)
	call(admin, "POST", deletePath, `{"action":"delete","reason":"tanpa konfirmasi"}`, detail(emailID), 422)
	call(admin, "POST", deletePath, deleteForm, etag(999), 412)
	exec("INSERT INTO support_grants(account_id,granted_by,reason) VALUES($1,$2,'fixture')", emailID, adminID)
	deletedBrowser := session{origin: web, token: random()}
	deletedNative := session{origin: web, bearer: random()}
	exec("INSERT INTO web_sessions VALUES($1,$2,$3,'test',NULL,now()+interval '1 minute')", digest(deletedBrowser.token), emailID, web)
	exec("INSERT INTO native_sessions VALUES($1,$2,'launcher',NULL,now()+interval '1 minute')", digest(deletedNative.bearer), emailID)
	call(admin, "POST", deletePath, deleteForm, detail(emailID), 200)
	call(admin, "GET", accounts+"/"+emailID, "", "", 404)
	call(deletedBrowser, "GET", "/api/v1/me", "", "", 401)
	call(deletedNative, "GET", "/api/v1/me", "", "", 401)
	var removed bool
	must(db.QueryRow(ctx, `SELECT a.issuer='zoku:deleted' AND NOT a.active
AND NOT EXISTS(SELECT FROM local_credentials WHERE account_id=a.id)
AND NOT EXISTS(SELECT FROM account_roles WHERE account_id=a.id)
AND NOT EXISTS(SELECT FROM account_email_tokens WHERE account_id=a.id)
AND EXISTS(SELECT FROM support_grants WHERE account_id=a.id AND revoked_at IS NOT NULL)
AND EXISTS(SELECT FROM audit_events WHERE target=a.id::text AND action='account.deleted')
FROM accounts a WHERE a.id=$1`, emailID).Scan(&removed))
	if !removed {
		t.Fatal("akun belum terhapus atau referensi audit hilang")
	}
	_, err = s.registerLocal(ctx, username, password, email)
	must(err)
	exerciseOperator(t, s)
	func() {
		const path = "/api/v1/staff/server-update"
		const target = "server-v0.4.9"
		body := `{"version":"server-v0.4.9","reason":"installer integration test"}`
		files, err := os.OpenRoot(t.TempDir())
		must(err)
		s.files = files
		defer func() { s.files = nil; files.Close() }()
		call(panelAdmin, "POST", path, body, "", 403)
		exec("UPDATE web_sessions SET authenticated_at=now() WHERE digest=$1", digest(panelAdmin.token))
		defer exec("UPDATE web_sessions SET authenticated_at=now()-interval '10 minutes' WHERE digest=$1", digest(panelAdmin.token))
		call(panelAdmin, "POST", path, body, "", 409)
		state, err := json.Marshal(hostUpdate{Current: "server-v0.4.8", Latest: target, State: "available", Checked: time.Now().Unix()})
		must(err)
		must(files.WriteFile("panel-update.json", state, 0644))
		call(session{origin: panel, token: panelAdmin.token}, "POST", path, body, "", 403)
		call(panelAdmin, "POST", path, `{"version":"https://other.invalid/update.sh","reason":"integration test"}`, "", 422)
		call(panelAdmin, "POST", path, body, "", 202)
		queued, err := files.ReadFile(panelUpdateRequest)
		must(err)
		if string(queued) != target+"\n" {
			t.Fatalf("queued update: %q", queued)
		}
		call(panelAdmin, "POST", path, body, "", 409)
	}()
	exerciseZipPublication(t, s, panel, panelAdmin.token, panelAdmin.csrf)
	exerciseCurseForge(t, s)
	exercisePasskey(t, s, adminID, panelAdmin.token, panelAdmin.csrf)
}

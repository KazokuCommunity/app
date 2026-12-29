package release

import (
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	"github.com/descope/virtualwebauthn"
	"github.com/google/uuid"
)

// exercisePasskey mendaftarkan passkey lalu masuk ke Panel hanya dengan passkey itu.
func exercisePasskey(t *testing.T, s *Service, account, session, csrf string) {
	t.Helper()
	const panel = "http://localhost:5174"
	previous := siteOrigin("PANEL")
	t.Setenv("PANEL_ORIGIN", panel)
	defer t.Setenv("PANEL_ORIGIN", previous)
	exec := func(query string, args ...any) {
		t.Helper()
		if _, err := s.DB.Exec(t.Context(), query, args...); err != nil {
			t.Fatal(err)
		}
	}
	exec("UPDATE web_sessions SET host=$1,authenticated_at=now() WHERE digest=$2", panel, digest(session))
	defer s.DB.Exec(t.Context(), "UPDATE web_sessions SET host=$1 WHERE digest=$2", previous, digest(session))

	call := func(method, path, body, session, challenge string, want int) *httptest.ResponseRecorder {
		t.Helper()
		req := httptest.NewRequest(method, panel+path, strings.NewReader(body))
		req.Header.Set("Origin", panel)
		req.Header.Set("X-CSRF-Token", csrf)
		if session != "" {
			req.AddCookie(&http.Cookie{Name: sessionName, Value: session})
		}
		if challenge != "" {
			req.AddCookie(&http.Cookie{Name: passkeyCookie, Value: challenge})
		}
		w := httptest.NewRecorder()
		s.Handler().ServeHTTP(w, req)
		if w.Code != want {
			t.Fatalf("%s %s: %d, ingin %d: %s", method, path, w.Code, want, w.Body)
		}
		return w
	}
	picked := func(w *httptest.ResponseRecorder, name string) string {
		for _, c := range w.Result().Cookies() {
			if c.Name == name {
				return c.Value
			}
		}
		return ""
	}
	options := func(w *httptest.ResponseRecorder) string {
		var reply struct{ Data json.RawMessage }
		if err := json.Unmarshal(w.Body.Bytes(), &reply); err != nil {
			t.Fatal(err)
		}
		return string(reply.Data)
	}

	party := virtualwebauthn.RelyingParty{Name: "ZokuPanel", ID: "localhost", Origin: panel}
	device := virtualwebauthn.NewAuthenticatorWithOptions(virtualwebauthn.AuthenticatorOptions{UserHandle: []byte(account)})
	key := virtualwebauthn.NewCredential(virtualwebauthn.KeyTypeEC2)
	list := "/api/v1/staff/passkeys"

	start := call("POST", list+"/options", "", session, "", 200)
	creation, err := virtualwebauthn.ParseAttestationOptions(options(start))
	if err != nil {
		t.Fatal(err)
	}
	if creation.RelyingPartyID != "localhost" || creation.UserID != account {
		t.Fatalf("%+v", creation)
	}
	answer := virtualwebauthn.CreateAttestationResponse(party, device, key, *creation)
	add := func(name string) string {
		body, _ := json.Marshal(map[string]any{"name": name, "credential": json.RawMessage(answer)})
		return string(body)
	}
	challenge := picked(start, passkeyCookie)
	call("POST", list, add(" "), session, challenge, 422)
	call("POST", list, add("Laptop"), session, "", 404)
	call("POST", list, add("Laptop"), session, challenge, 204)
	call("POST", list, add("Lagi"), session, challenge, 404)
	device.AddCredential(key)
	var id string
	if w := call("GET", list, "", session, "", 200); true {
		var reply struct{ Data []struct{ ID, Name string } }
		if json.Unmarshal(w.Body.Bytes(), &reply) != nil || len(reply.Data) != 1 || reply.Data[0].Name != "Laptop" {
			t.Fatalf("daftar: %s", w.Body)
		}
		id = reply.Data[0].ID
	}

	login := func(device virtualwebauthn.Authenticator, origin string) (string, string) {
		t.Helper()
		start := call("POST", "/auth/passkey/options", "", "", "", 200)
		request, err := virtualwebauthn.ParseAssertionOptions(options(start))
		if err != nil {
			t.Fatal(err)
		}
		from := party
		from.Origin = origin
		return virtualwebauthn.CreateAssertionResponse(from, device, key, *request), picked(start, passkeyCookie)
	}
	good, challenge := login(device, panel)
	call("POST", "/auth/passkey", good, "", "", 400)
	key.Counter++
	in := call("POST", "/auth/passkey", good, "", challenge, 200)
	fresh := picked(in, sessionName)
	if fresh == "" {
		t.Fatal("sesi tidak dibuat")
	}
	call("GET", "/auth/check-staff", "", fresh, "", 204)
	call("POST", "/auth/passkey", good, "", challenge, 400) // jawaban lama tidak bisa diulang

	other, challenge := login(device, "https://panel.jahat.example")
	call("POST", "/auth/passkey", other, "", challenge, 401)
	stranger := virtualwebauthn.NewAuthenticatorWithOptions(virtualwebauthn.AuthenticatorOptions{UserHandle: []byte(uuid.NewString())})
	wrong, challenge := login(stranger, panel)
	call("POST", "/auth/passkey", wrong, "", challenge, 401)
	unverified := virtualwebauthn.NewAuthenticatorWithOptions(virtualwebauthn.AuthenticatorOptions{UserHandle: []byte(account), UserNotVerified: true})
	weak, challenge := login(unverified, panel)
	call("POST", "/auth/passkey", weak, "", challenge, 401)

	// Passkey tidak memberi akses kepada akun yang bukan admin lagi.
	exec("DELETE FROM account_roles WHERE account_id=$1", account)
	revoked, challenge := login(device, panel)
	call("POST", "/auth/passkey", revoked, "", challenge, 401)
	exec("INSERT INTO account_roles VALUES($1,'admin')", account)

	exec("UPDATE web_sessions SET authenticated_at=now()-interval '10 minutes' WHERE digest=$1", digest(session))
	call("POST", list+"/options", "", session, "", 403)
	exec("UPDATE web_sessions SET authenticated_at=now() WHERE digest=$1", digest(session))
	call("DELETE", list+"/00", "", session, "", 404)
	call("DELETE", list+"/"+id, "", session, "", 204)
	gone, challenge := login(device, panel)
	call("POST", "/auth/passkey", gone, "", challenge, 401)
}

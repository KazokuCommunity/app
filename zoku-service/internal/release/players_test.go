package release

import (
	"encoding/base64"
	"encoding/json"
	"net/http/httptest"
	"strings"
	"testing"

	"github.com/google/uuid"
)

// Alur zokuLoginSystem: buat token, sinkron daftar pemain, lalu ganti password dari Panel.
func exercisePlayers(t *testing.T, s *Service, staffToken string) {
	t.Helper()
	h := s.Handler()
	call := func(token, method, path, body string, want int) string {
		t.Helper()
		req := httptest.NewRequest(method, path, strings.NewReader(body))
		if token != "" {
			req.Header.Set("Authorization", "Bearer "+token)
		}
		req.Header.Set("Idempotency-Key", uuid.NewString())
		out := httptest.NewRecorder()
		h.ServeHTTP(out, req)
		if out.Code != want {
			t.Fatalf("%s %s: %d, ingin %d: %s", method, path, out.Code, want, out.Body.String())
		}
		return out.Body.String()
	}
	const sync, players = "/api/v1/game/sync", "/api/v1/staff/players"
	snapshot := func(applied string, names ...string) string {
		list := []data{}
		for _, name := range names {
			list = append(list, data{"name": name, "uuid": uuid.NewString(), "temporary": false, "devices": 2,
				"first_seen": 1700000000, "last_seen": 1700000100, "online": name == "Sakura"})
		}
		body, _ := json.Marshal(data{"players": list, "applied": strings.Fields(applied)})
		return string(body)
	}
	call("", "POST", sync, snapshot(""), 401)
	call(random(), "POST", sync, snapshot(""), 401)
	call("", "GET", players, "", 403)
	call(staffToken, "POST", "/api/v1/staff/game-token", `{"reason":" "}`, 422)

	var made struct{ Data struct{ Token string } }
	if json.Unmarshal([]byte(call(staffToken, "POST", "/api/v1/staff/game-token", `{"reason":"uji"}`, 201)), &made) != nil || len(made.Data.Token) != 43 {
		t.Fatal("token server tidak dibuat")
	}
	game := made.Data.Token
	call(game, "GET", players, "", 401)
	call(game, "POST", sync, snapshot("", "Sakura", "bukan nama"), 422)
	call(game, "POST", sync, snapshot("", "Sakura", "Hanami"), 200)
	listed := call(staffToken, "GET", players, "", 200)
	if !strings.Contains(listed, `"name":"Sakura"`) || !strings.Contains(listed, `"connected":true`) || strings.Contains(listed, game) {
		t.Fatal(listed)
	}
	if found := call(staffToken, "GET", players+"?q=hana", "", 200); strings.Contains(found, "Sakura") || !strings.Contains(found, "Hanami") {
		t.Fatal(found)
	}

	call(staffToken, "POST", players+"/Sakura/password", `{"password":"tujuh77","reason":"lupa"}`, 422)
	call(staffToken, "POST", players+"/TidakAda/password", `{"password":"sementara1","reason":"lupa"}`, 404)
	call(staffToken, "POST", players+"/Sakura/password", `{"password":"sementara1","reason":"lupa"}`, 202)
	reply := call(game, "POST", sync, snapshot("", "Sakura", "Hanami"), 200)
	var pending struct {
		Data struct {
			Resets []struct{ ID, Player, Salt, Hash string }
		}
	}
	if json.Unmarshal([]byte(reply), &pending) != nil || len(pending.Data.Resets) != 1 || strings.Contains(reply, "sementara1") {
		t.Fatal(reply)
	}
	reset := pending.Data.Resets[0]
	salt, _ := base64.StdEncoding.DecodeString(reset.Salt)
	if reset.Player != "Sakura" || base64.StdEncoding.EncodeToString(passwordHash("sementara1", salt)) != reset.Hash {
		t.Fatal("hash reset tidak cocok dengan password")
	}
	if !strings.Contains(call(staffToken, "GET", players, "", 200), `"reset_pending":true`) {
		t.Fatal("reset yang menunggu harus terlihat")
	}
	if after := call(game, "POST", sync, snapshot(reset.ID, "Sakura"), 200); !strings.Contains(after, `"resets":[]`) {
		t.Fatal(after)
	}
	if left := call(staffToken, "GET", players, "", 200); strings.Contains(left, "Hanami") || strings.Contains(left, `"reset_pending":true`) {
		t.Fatal(left)
	}
	audit := call(staffToken, "GET", "/api/v1/staff/audit?target=Sakura", "", 200)
	if !strings.Contains(audit, "player.password_reset") || strings.Contains(audit, "sementara1") {
		t.Fatal(audit)
	}
	// Token baru mematikan yang lama; server yang diam dianggap terputus.
	call(staffToken, "POST", "/api/v1/staff/game-token", `{"reason":"uji"}`, 201)
	call(game, "POST", sync, snapshot(""), 401)
	if _, err := s.DB.Exec(t.Context(), "UPDATE game_link SET last_sync=now()-interval '10 minutes'"); err != nil {
		t.Fatal(err)
	}
	if stale := call(staffToken, "GET", players, "", 200); !strings.Contains(stale, `"connected":false`) || strings.Contains(stale, `"online":true`) {
		t.Fatal(stale)
	}
}

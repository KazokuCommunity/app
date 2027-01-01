package release

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"net/http"
	"net/http/httptest"
	"os"
	"testing"

	"github.com/google/uuid"
)

// Rilis launcher tanpa tanda tangan: unggah, validasi checksum, lalu muncul di feed updater.
// authorize memasang token CLI atau sesi browser Panel pada permintaan.
func exerciseLauncherRelease(t *testing.T, s *Service, target, version string, authorize func(*http.Request)) {
	t.Helper()
	files, err := os.OpenRoot(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	s.files = files
	defer func() { s.files = nil; files.Close() }()
	h := s.Handler()
	const staff = "/api/v1/staff/"
	call := func(method, path string, body []byte, want int) map[string]any {
		t.Helper()
		req := httptest.NewRequest(method, path, bytes.NewReader(body))
		authorize(req)
		req.Header.Set("Idempotency-Key", uuid.NewString())
		if method == "POST" && path == staff+"operations" {
			var revision int64
			if err := s.DB.QueryRow(t.Context(), "SELECT revision FROM operations").Scan(&revision); err != nil {
				t.Fatal(err)
			}
			req.Header.Set("If-Match", etag(revision))
		}
		out := httptest.NewRecorder()
		h.ServeHTTP(out, req)
		if out.Code != want {
			t.Fatalf("%s %s: %d, ingin %d: %s", method, path, out.Code, want, out.Body.String())
		}
		var reply struct{ Data map[string]any }
		if out.Code != http.StatusNoContent {
			if err := json.Unmarshal(out.Body.Bytes(), &reply); err != nil {
				t.Fatal(err)
			}
		}
		return reply.Data
	}
	id := call("POST", staff+"releases", []byte(`{"target":"`+target+`","version":"`+version+`"}`), 201)["id"].(string)
	artifactPath := staff + "releases/" + id + "/artifacts"
	body := []byte("installer")
	if target == debLauncher {
		call("POST", staff+"releases", []byte(`{"target":"linux-x86_64","version":"`+version+`"}`), 201)
		call("POST", artifactPath, body, 422)
		body = []byte(fmt.Sprintf("!<arch>\n%-16s%-12d%-6d%-6d%-8s%-10d`\n2.0\n", "debian-binary", 0, 0, 0, "100644", 4))
	}
	uploaded := call("POST", artifactPath, body, 201)
	call("POST", staff+"releases/"+id+"/validate", nil, 202)
	if err := s.Work(context.Background()); err != nil {
		t.Fatal(err)
	}
	if target == debLauncher {
		call("POST", staff+"operations", []byte(`{"action":"notes","id":"`+id+`","reason":"uji","summary":"Paket Debian","body":"Rilis uji"}`), 204)
		call("POST", staff+"operations", []byte(`{"action":"promote","id":"`+id+`","reason":"uji"}`), 204)
		req := httptest.NewRequest("GET", "/api/v1/public/downloads/"+uploaded["artifact_id"].(string), nil)
		out := httptest.NewRecorder()
		h.ServeHTTP(out, req)
		if out.Code != 200 || !bytes.Equal(out.Body.Bytes(), body) ||
			out.Header().Get("Content-Disposition") != `attachment; filename="ZokuLauncher-linux-x86_64.deb"` {
			t.Fatalf("unduhan deb: %d %v %q", out.Code, out.Header(), out.Body.String())
		}
		out = httptest.NewRecorder()
		h.ServeHTTP(out, httptest.NewRequest("GET", "/api/v1/public/launcher-releases?channel=stable", nil))
		if out.Code != 200 || !bytes.Contains(out.Body.Bytes(), []byte(debLauncher)) {
			t.Fatalf("daftar launcher publik: %d %s", out.Code, out.Body.String())
		}
		call("GET", "/updates/linux/x86_64/0.0.1", nil, 204)
		return
	}
	if _, err := s.DB.Exec(context.Background(), "UPDATE channels SET release_id=$1 WHERE id='windows-x86_64-stable'", id); err != nil {
		t.Fatal(err)
	}
	item := call("GET", "/updates/windows/x86_64/0.0.1", nil, 200)
	if item["version"] != version || item["artifact_id"] != uploaded["artifact_id"] || item["sha256"] != uploaded["sha256"] {
		t.Fatalf("feed updater: %v", item)
	}
	call("GET", "/updates/windows/x86_64/"+version, nil, 204)
	call("POST", staff+"releases/"+id+"/withdraw", []byte(`{"reason":"uji"}`), 200)
	call("GET", "/updates/windows/x86_64/0.0.1", nil, 204)
}

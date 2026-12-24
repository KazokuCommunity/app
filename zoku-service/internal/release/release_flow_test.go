package release

import (
	"bytes"
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"os"
	"testing"

	"github.com/google/uuid"
)

// Rilis launcher tanpa tanda tangan: unggah, validasi checksum, lalu muncul di feed updater.
// authorize memasang token CLI atau sesi browser Panel pada permintaan.
func exerciseLauncherRelease(t *testing.T, s *Service, version string, authorize func(*http.Request)) {
	t.Helper()
	files, err := os.OpenRoot(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	s.files = files
	defer func() { s.files = nil; files.Close() }()
	h := s.Handler()
	call := func(method, path string, body []byte, want int) map[string]any {
		t.Helper()
		req := httptest.NewRequest(method, path, bytes.NewReader(body))
		authorize(req)
		req.Header.Set("Idempotency-Key", uuid.NewString())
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
	const staff = "/api/v1/staff/"
	id := call("POST", staff+"releases", []byte(`{"target":"windows-x86_64","version":"`+version+`"}`), 201)["id"].(string)
	uploaded := call("POST", staff+"releases/"+id+"/artifacts", []byte("installer"), 201)
	call("POST", staff+"releases/"+id+"/validate", nil, 202)
	if err := s.Work(context.Background()); err != nil {
		t.Fatal(err)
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

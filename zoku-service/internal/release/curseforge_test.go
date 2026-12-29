package release

import (
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
)

func TestCurseForgePath(t *testing.T) {
	mux := http.NewServeMux()
	var path string
	var ok bool
	keep := func(_ http.ResponseWriter, r *http.Request) { path, ok = curseForgePath(r) }
	mux.HandleFunc("GET /search", keep)
	mux.HandleFunc("GET /mods/{id}", keep)
	mux.HandleFunc("GET /mods/{id}/{part}", keep)
	ask := func(target string) (string, bool) {
		path, ok = "", false
		mux.ServeHTTP(httptest.NewRecorder(), httptest.NewRequest("GET", target, nil))
		return path, ok
	}
	for target, want := range map[string][]string{
		"/search?kind=mod&q=jade&index=20":           {"/v1/mods/search?", "classId=6&", "gameId=432", "modLoaderType=6", "searchFilter=jade", "index=20"},
		"/search?kind=shader&sort=downloads":         {"classId=6552", "sortField=6"},
		"/search?kind=resourcepack&q=a%26gameId%3D1": {"classId=12", "gameId=432", "searchFilter=a%26gameId%3D1"},
		"/mods/238222":                {"/v1/mods/238222"},
		"/mods/238222/description":    {"/v1/mods/238222/description"},
		"/mods/238222/files?kind=mod": {"/v1/mods/238222/files?", "gameVersion=1.21.1", "modLoaderType=6"},
	} {
		got, ok := ask(target)
		if !ok {
			t.Errorf("%s ditolak", target)
		}
		for _, part := range want {
			if !strings.Contains(got, part) {
				t.Errorf("%s: %q tidak ada di %s", target, part, got)
			}
		}
	}
	if got, _ := ask("/search?kind=shader"); strings.Contains(got, "modLoaderType") {
		t.Errorf("shader tidak punya loader: %s", got)
	}
	for _, bad := range []string{"/search", "/search?kind=world", "/search?kind=mod&index=-1", "/search?kind=mod&sort=x", "/search?kind=mod&q=" + strings.Repeat("a", 81),
		"/mods/abc", "/mods/1/changelog", "/mods/1/files", "/mods/01"} {
		if got, ok := ask(bad); ok {
			t.Errorf("%s diterima: %s", bad, got)
		}
	}
}

// exerciseCurseForge memakai CurseForge tiruan: kuncinya tidak pernah sampai ke launcher.
func exerciseCurseForge(t *testing.T, s *Service) {
	t.Helper()
	asked := 0
	fake := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		asked++
		if r.Header.Get("x-api-key") != "kunci-uji" {
			t.Errorf("kunci tidak dikirim")
		}
		switch r.URL.Path {
		case "/v1/mods/search":
			w.Write([]byte(`{"data":[{"id":1,"name":"Jade"}]}`))
		case "/v1/mods/7":
			w.WriteHeader(403)
		default:
			w.WriteHeader(404)
		}
	}))
	defer fake.Close()
	get := func(path string) *httptest.ResponseRecorder {
		w := httptest.NewRecorder()
		s.Handler().ServeHTTP(w, httptest.NewRequest("GET", "/api/v1/public/curseforge/"+path, nil))
		return w
	}
	if w := get("search?kind=mod"); w.Code != 503 || !strings.Contains(w.Body.String(), "curseforge_unavailable") {
		t.Fatalf("tanpa kunci: %d %s", w.Code, w.Body)
	}
	s.curse = &curseForge{key: "kunci-uji", base: fake.URL, saved: map[string]curseForgeReply{}}
	defer func() { s.curse = nil }()
	for range 2 {
		if w := get("search?kind=mod&q=jade"); w.Code != 200 || !strings.Contains(w.Body.String(), `"Jade"`) || strings.Contains(w.Body.String(), "kunci-uji") {
			t.Fatalf("pencarian: %d %s", w.Code, w.Body)
		}
	}
	if asked != 1 {
		t.Fatalf("pencarian yang sama ditanyakan %d kali", asked)
	}
	for path, want := range map[string]int{"mods/7": 502, "mods/8": 404, "mods/x": 400} {
		if w := get(path); w.Code != want {
			t.Errorf("%s: %d, ingin %d", path, w.Code, want)
		}
	}
}

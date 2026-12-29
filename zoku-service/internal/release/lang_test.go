package release

import (
	"net/http/httptest"
	"os"
	"regexp"
	"strings"
	"testing"
)

// Setiap judul dan pesan halaman akun harus punya terjemahan.
func TestPesanDiterjemahkan(t *testing.T) {
	texts := regexp.MustCompile(`(?:Title|Message)(?:, screen\.\w+)?(?:: | = )"([^"]+)"|say\(\w+, "([^"]+)"\)|zip(?:Layout|Entry)Error\("([^"]+)"[,)]|finishFailed\("([^"]+)"\)|detail='([^']+)'|path, subject :?= \d+, "[^"]+", "([^"]+)"`)
	found := 0
	for _, name := range []string{"local_account.go", "account_email.go", "account_login_email.go", "pack_zip.go"} {
		source, err := os.ReadFile(name)
		if err != nil {
			t.Fatal(err)
		}
		for _, match := range texts.FindAllStringSubmatch(string(source), -1) {
			text := strings.Join(match[1:], "")
			if found++; say(false, text) == text {
				t.Errorf("%s: belum diterjemahkan: %q", name, text)
			}
			if say(true, text) != text {
				t.Errorf("bahasa Indonesia berubah: %q", text)
			}
		}
	}
	if found < 60 {
		t.Fatalf("hanya %d pesan ditemukan", found)
	}
	if got := say(false, "Isi ZIP rusak: mods/a: b.jar"); got != "The ZIP contents are damaged: mods/a: b.jar" {
		t.Fatal(got)
	}
}

func TestBahasaHalamanAkun(t *testing.T) {
	s := &Service{}
	open := func(path, cookie string) *httptest.ResponseRecorder {
		r := httptest.NewRequest("GET", "http://localhost:5173"+path, nil)
		if cookie != "" {
			r.Header.Set("Cookie", langCookie+"="+cookie)
		}
		w := httptest.NewRecorder()
		s.Handler().ServeHTTP(w, r)
		return w
	}
	for _, c := range []struct{ path, cookie, want, link string }{
		{"/auth/login", "", "Sign in to ZokuAccount", "lang=id"},
		{"/auth/login", "id", "Masuk ke ZokuAccount", "lang=en"},
		{"/auth/login?lang=en", "id", "Sign in to ZokuAccount", "lang=id"},
		{"/auth/login", "lain", "Sign in to ZokuAccount", "lang=id"},
	} {
		w := open(c.path, c.cookie)
		if body := w.Body.String(); !strings.Contains(body, c.want) || !strings.Contains(body, c.link) {
			t.Errorf("%s dengan cookie %q: %s", c.path, c.cookie, body)
		}
	}
	if set := open("/auth/login?lang=id", "").Header().Get("Set-Cookie"); !strings.HasPrefix(set, "zoku_lang=id;") {
		t.Error(set)
	}
}

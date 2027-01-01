package manage

import (
	"context"
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

const caddyTemplate = "{$WEB_HOST} {\n    web\n}\n\n{$PANEL_HOST} {\n    panel\n}\n\n{$API_HOST} {\n    api\n}\n"

func installed(t *testing.T) *Install {
	t.Helper()
	root, dir := t.TempDir(), t.TempDir()
	write(t, root, map[string]string{"ops/staging/Caddyfile": caddyTemplate})
	write(t, dir, map[string]string{
		"install-root": root + "\n", "components": "1 1 1\n", "Caddyfile": caddyTemplate,
		"compose.env":  "SERVICE_UID='65534'\nWEB_HOST='zokuy.net'\nPANEL_HOST='panel.zokuy.net'\nAPI_HOST='api.zokuy.net'\nZOKU_TLS_DIR=''\n",
		"api.env":      "# catatan\nDATABASE_URL='postgres://zoku:lama@127.0.0.1:55432/data?sslmode=disable'\nWEB_ORIGIN='https://zokuy.net'\nPANEL_ORIGIN='https://panel.zokuy.net'\nZOKU_STORAGE_DIR='/storage'\n",
		"worker.env":   "DATABASE_URL='x'\nWEB_ORIGIN='https://zokuy.net'\nPANEL_ORIGIN='https://panel.zokuy.net'\n",
		"migrator.env": "DATABASE_URL='postgres://zoku:lama@127.0.0.1:55432/data?sslmode=disable'\n",
		"postgres.env": "POSTGRES_USER='zoku'\nPOSTGRES_PASSWORD='lama'\nPOSTGRES_DB='data'\n",
	})
	install, err := Load(dir)
	if err != nil {
		t.Fatal(err)
	}
	return install
}

func TestPengaturanDibacaDanDihitung(t *testing.T) {
	i := installed(t)
	old, err := i.Settings()
	if err != nil || old.HTTPS != HTTPSAuto || old.Custom || !old.Website || old.WebHost != "zokuy.net" {
		t.Fatalf("%+v %v", old, err)
	}
	if files, err := i.files(old, old); err != nil || len(files) != 0 {
		t.Fatalf("tanpa perubahan: %v %v", files, err)
	}
	next := old
	next.HTTPS, next.TunnelPort, next.Sender, next.AppPassword, next.APIHost, next.CurseForge = HTTPSTunnel, 8100, "zoku@gmail.com", "it's", "api2.zokuy.net", "$2a$10$abc"
	files, err := i.files(old, next)
	if err != nil {
		t.Fatal(err)
	}
	if err = i.change(t.Context(), files, func(context.Context, bool) error { return nil }); err != nil {
		t.Fatal(err)
	}
	got, err := i.Settings()
	if err != nil || got != next {
		t.Fatalf("\n%+v\n%+v %v", got, next, err)
	}
	caddy, _ := os.ReadFile(filepath.Join(i.Dir, "Caddyfile"))
	if strings.Count(string(caddy), "}:8100 {\n    bind 127.0.0.1\n") != 3 || !strings.HasPrefix(string(caddy), "http://{$WEB_HOST}:8100 {") {
		t.Fatal(string(caddy))
	}
	api, _ := os.ReadFile(filepath.Join(i.Dir, "api.env"))
	worker, _ := os.ReadFile(filepath.Join(i.Dir, "worker.env"))
	if !strings.HasPrefix(string(api), "# catatan\nDATABASE_URL=") || strings.Contains(string(worker), "SMTP_") {
		t.Fatal(string(api), string(worker))
	}
	// Kembali ke sertifikat sendiri, dan Website dilepas.
	last := got
	last.HTTPS, last.CertDir, last.Website = HTTPSCert, "/sertifikat", false
	if files, err = i.files(got, last); err != nil {
		t.Fatal(err)
	}
	if err = i.change(t.Context(), files, func(context.Context, bool) error { return nil }); err != nil {
		t.Fatal(err)
	}
	caddy, _ = os.ReadFile(filepath.Join(i.Dir, "Caddyfile"))
	if strings.Contains(string(caddy), "WEB_HOST") || strings.Count(string(caddy), "tls /certs/") != 2 || !strings.Contains(strings.Join(i.ComposeArgs(), " "), "tls.override.yaml") || i.Env["ZOKU_TUNNEL"] != "" {
		t.Fatal(string(caddy))
	}
}

func TestPengaturanGagalDikembalikan(t *testing.T) {
	i := installed(t)
	old, _ := i.Settings()
	next := old
	next.WebHost = "baru.net"
	files, err := i.files(old, next)
	if err != nil {
		t.Fatal(err)
	}
	broken := errors.New("tidak menyala")
	undone := false
	err = i.change(t.Context(), files, func(_ context.Context, undo bool) error {
		if undo {
			undone = true
			return nil
		}
		if i.Env["WEB_HOST"] != "baru.net" {
			t.Fatal("berkas baru belum dipakai")
		}
		return broken
	})
	if !errors.Is(err, broken) || !undone || !strings.Contains(err.Error(), "dikembalikan") {
		t.Fatal(err)
	}
	if got, _ := i.Settings(); got != old || i.Env["WEB_HOST"] != "zokuy.net" {
		t.Fatalf("%+v", got)
	}
	if exists(filepath.Join(i.Dir, ".maintenance.lock")) {
		t.Fatal("kunci tertinggal")
	}
	if err = os.Mkdir(filepath.Join(i.Dir, ".maintenance.lock"), 0o700); err != nil {
		t.Fatal(err)
	}
	if err = i.change(t.Context(), files, func(context.Context, bool) error { return nil }); err == nil {
		t.Fatal("berjalan bersamaan dengan update")
	}
}

func TestS3DapatDitambahkanKeInstalasiLama(t *testing.T) {
	i := installed(t)
	old, err := i.Settings()
	if err != nil || old.S3 != (S3Settings{}) {
		t.Fatalf("pengaturan instalasi lama: %v", err)
	}
	next := old
	next.S3 = S3Settings{
		Endpoint: "https://storage.example.net", Bucket: "kazoku-releases", Region: "auto",
		AccessKey: "test-access", SecretKey: "test-secret",
	}
	if err := next.Check(); err != nil {
		t.Fatal(err)
	}
	files, err := i.files(old, next)
	if err != nil {
		t.Fatal(err)
	}
	if len(files) != 2 {
		t.Fatalf("perubahan S3 seharusnya hanya menyentuh kedua berkas env, didapat %d berkas", len(files))
	}
	if err := i.change(t.Context(), files, func(context.Context, bool) error { return nil }); err != nil {
		t.Fatal(err)
	}
	for _, name := range []string{"api.env", "worker.env"} {
		env, err := readEnv(filepath.Join(i.Dir, name))
		if err != nil {
			t.Fatal(err)
		}
		for key, value := range next.S3.env() {
			if env[key] != value {
				t.Errorf("%s tidak menyimpan %s", name, key)
			}
		}
		if env["DATABASE_URL"] == "" {
			t.Errorf("%s kehilangan DATABASE_URL", name)
		}
	}
}

func TestCaddyfileBuatanTanganDikenali(t *testing.T) {
	i := installed(t)
	write(t, i.Dir, map[string]string{"Caddyfile": caddyTemplate + "# tambahan saya\n"})
	old, err := i.Settings()
	if err != nil || !old.Custom {
		t.Fatalf("%+v %v", old, err)
	}
	next := old
	next.WebHost = "lain.net"
	files, err := i.files(old, next)
	if err != nil {
		t.Fatal(err)
	}
	if _, touched := files[filepath.Join(i.Dir, "Caddyfile")]; touched {
		t.Fatal("domain ada di compose.env, jadi Caddyfile tidak perlu ditimpa")
	}
}

func TestIsianPengaturanDiperiksa(t *testing.T) {
	good := Settings{Website: true, Panel: true, Service: true, WebHost: "a.net", PanelHost: "p.a.net", APIHost: "api.a.net", HTTPS: HTTPSTunnel, TunnelPort: 8100}
	if err := good.Check(); err != nil {
		t.Fatal(err)
	}
	for name, edit := range map[string]func(*Settings){
		"domain sama":    func(s *Settings) { s.PanelHost = s.WebHost },
		"domain salah":   func(s *Settings) { s.APIHost = "https://api.a.net" },
		"port API":       func(s *Settings) { s.TunnelPort = 8080 },
		"tanpa layanan":  func(s *Settings) { s.Website, s.Panel, s.Service = false, false, false },
		"email separuh":  func(s *Settings) { s.Sender = "a@gmail.com" },
		"folder relatif": func(s *Settings) { s.HTTPS, s.CertDir = HTTPSCert, "certs" },
	} {
		bad := good
		edit(&bad)
		if bad.Check() == nil {
			t.Errorf("%s diterima", name)
		}
	}
}

func TestLoginDatabase(t *testing.T) {
	i := installed(t)
	if login := i.OwnerLogin(); login != (Login{"zoku", "lama", "data"}) || i.DatabaseHost() != "127.0.0.1:55432" {
		t.Fatalf("%+v", login)
	}
	dsn, err := DatabaseURLFor("db.example.net", "zoku", "p@ss/w ord", "data")
	if err != nil || dsn != "postgres://zoku:p%40ss%2Fw%20ord@db.example.net:5432/data?sslmode=verify-full" {
		t.Fatal(dsn, err)
	}
	files, err := i.databaseFiles(dsn, "baru")
	if err != nil {
		t.Fatal(err)
	}
	if err = i.change(t.Context(), files, func(context.Context, bool) error { return nil }); err != nil {
		t.Fatal(err)
	}
	if login := i.OwnerLogin(); login.Password != "p@ss/w ord" {
		t.Fatalf("%+v", login)
	}
	if text, _ := os.ReadFile(filepath.Join(i.Dir, "postgres.env")); !strings.Contains(string(text), "POSTGRES_PASSWORD='baru'") {
		t.Fatal(string(text))
	}
}

func TestSertifikatDiperiksaSebelumDipakai(t *testing.T) {
	dir := t.TempDir()
	if err := checkCert(dir); err == nil || !strings.Contains(err.Error(), "fullchain.pem tidak bisa dibaca") {
		t.Fatal(err)
	}
	write(t, dir, map[string]string{"fullchain.pem": "rusak", "privkey.pem": "rusak"})
	if err := checkCert(dir); err == nil || !strings.Contains(err.Error(), "rusak") {
		t.Fatal(err)
	}
}

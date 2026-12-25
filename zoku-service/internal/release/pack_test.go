package release

import (
	"net"
	"net/http"
	"os"
	"os/exec"
	"testing"
)

func TestPackPaths(t *testing.T) {
	for _, p := range []string{"mods/../save", "mods/CON.jar", "/mods/test.jar", "config/x./bad", "config/a\\b", "../options.txt", "C:/options.txt", "",
		"config/..", "config/./a", "config//a", "config/akhir /x.json", "config/a:b", "config/a?.json", "config/CONIN$", "config/CON .txt", "config/a\nb", "config/a\xff"} {
		if validPackPath(p) {
			t.Errorf("%q", p)
		}
	}
	for _, p := range []string{"config/sample/config.json", "config/jei/world/server/Minecraft Server (a_b)/lookupHistory.json",
		"config/bank_features/.guide_version", "mods/sodium-neoforge-0.6.13+mc1.21.1.jar", "mods/[1.21.1] Contoh's Mod.jar",
		"options.txt", "servers.dat", "mods/khusus/tambahan.jar", "mods/daftar.txt", "resourcepacks/Latar §6Emas é.zip", "shaderpacks/a.zip"} {
		if !validPackPath(p) {
			t.Error(p)
		}
	}
}

// Opt-in: membutuhkan probe Rust (F3_RUST_TEST) dan port 8080 bebas.
func exercisePack(t *testing.T, s *Service) {
	t.Helper()
	must := func(e error) {
		t.Helper()
		if e != nil {
			t.Fatal(e)
		}
	}
	files, e := os.OpenRoot(t.TempDir())
	must(e)
	s.files = files
	defer func() { s.files = nil; files.Close() }()
	t.Setenv("ZOKU_ENV", "local")
	// Bila diganti, bangun biner uji launcher dengan ZOKU_API_ORIGIN yang sama.
	addr := os.Getenv("F3_API_ADDR")
	if addr == "" {
		addr = "127.0.0.1:8080"
	}
	listener, e := net.Listen("tcp", addr)
	must(e)
	server := http.Server{Handler: s.Handler()}
	go server.Serve(listener)
	defer server.Close()
	dir, profile := t.TempDir(), t.TempDir()
	must(os.Mkdir(dir+"/mods", 0700))
	must(os.Mkdir(dir+"/config", 0700))
	jar, e := os.ReadFile("../../integrations/neoforge/build/libs/zokuLoginSystem-1.0.0.jar")
	must(e)
	must(os.WriteFile(dir+"/mods/zokuLoginSystem.jar", jar, 0600))
	for _, version := range []string{"1.0.0", "1.0.1"} {
		must(os.WriteFile(dir+"/config/version.txt", []byte(version), 0600))
		must(s.PublishPack(t.Context(), dir, version))
		if s.PublishPack(t.Context(), dir, version) == nil {
			t.Fatal("duplicate")
		}
		cmd := exec.Command(os.Getenv("F3_RUST_TEST"), "--ignored", "--exact", "pack::tests::from_service", "--nocapture")
		cmd.Env = []string{"LAB_PROFILE=" + profile, "LAB_VERSION=" + version}
		cmd.Stdout = os.Stdout
		cmd.Stderr = os.Stderr
		must(cmd.Run())
	}
}

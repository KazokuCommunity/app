package release

import (
	"crypto/ed25519"
	"encoding/base64"
	"net"
	"net/http"
	"os"
	"os/exec"
	"testing"

	"github.com/minio/minio-go/v7"
	"github.com/minio/minio-go/v7/pkg/credentials"
)

func TestPackPaths(t *testing.T) {
	for _, p := range []string{"mods/../save", "mods/CON.jar", "/mods/test.jar", "config/x./bad", "config/a\\b", "world/save.dat"} {
		if validPackPath(p) {
			t.Fatal(p)
		}
	}
	if !validPackPath("config/sample/config.json") {
		t.Fatal("config")
	}
	if offlineID("Steve") != "5627dd98-e6be-3c21-b8a8-e92344183641" {
		t.Fatal("uuid offline")
	}
}

// Opt-in, using the disposable local S3rver lab only.
func exercisePack(t *testing.T, s *Service, token string) {
	t.Helper()
	must := func(e error) {
		t.Helper()
		if e != nil {
			t.Fatal(e)
		}
	}
	key, priv, e := ed25519.GenerateKey(nil)
	must(e)
	s.key = key
	t.Setenv("RELEASE_PRIVATE_SEED", base64.StdEncoding.EncodeToString(priv.Seed()))
	store, e := minio.New("127.0.0.1:19000", &minio.Options{Creds: credentials.NewStaticV4("S3RVER", "S3RVER", ""), Region: "us-east-1", BucketLookup: minio.BucketLookupPath})
	must(e)
	s.store = store
	s.bucket = Bucket
	t.Setenv("ZOKU_ENV", "local")
	listener, e := net.Listen("tcp", "127.0.0.1:8080")
	must(e)
	server := http.Server{Handler: s.Handler()}
	go server.Serve(listener)
	defer server.Close()
	dir, profile := t.TempDir(), t.TempDir()
	must(os.Mkdir(dir+"/mods", 0700))
	must(os.Mkdir(dir+"/config", 0700))
	jar, e := os.ReadFile("../../integrations/neoforge/build/libs/kazoku-login-0.0.2.jar")
	must(e)
	must(os.WriteFile(dir+"/mods/kazoku-login.jar", jar, 0600))
	for _, version := range []string{"1.0.0", "1.0.1"} {
		must(os.WriteFile(dir+"/config/version.txt", []byte(version), 0600))
		must(s.PublishPack(t.Context(), dir, version))
		if s.PublishPack(t.Context(), dir, version) == nil {
			t.Fatal("duplicate")
		}
		cmd := exec.Command(os.Getenv("F3_RUST_TEST"), "--ignored", "--exact", "pack::tests::from_service", "--nocapture")
		cmd.Env = []string{"RELEASE_PUBLIC_KEY=" + base64.StdEncoding.EncodeToString(key), "LAB_PROFILE=" + profile, "LAB_VERSION=" + version, "LAB_LAUNCHER_TOKEN=" + token}
		cmd.Stdout = os.Stdout
		cmd.Stderr = os.Stderr
		must(cmd.Run())
	}
}

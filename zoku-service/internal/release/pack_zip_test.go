package release

import (
	"archive/zip"
	"bytes"
	"crypto/ed25519"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"net/http/httputil"
	"net/url"
	"os"
	"strings"
	"testing"

	"github.com/minio/minio-go/v7"
	"github.com/minio/minio-go/v7/pkg/credentials"
)

func makePackZIP(t *testing.T, paths ...string) []byte {
	t.Helper()
	var buf bytes.Buffer
	writer := zip.NewWriter(&buf)
	for _, path := range paths {
		entry, err := writer.Create(path)
		if err != nil {
			t.Fatal(err)
		}
		if _, err = entry.Write([]byte("fixture")); err != nil {
			t.Fatal(err)
		}
	}
	if err := writer.Close(); err != nil {
		t.Fatal(err)
	}
	return buf.Bytes()
}

func exerciseZipPublication(t *testing.T, s *Service, endpoint, panel, session, csrf, playerID string) {
	t.Helper()
	ctx := t.Context()
	// S3rver stores AWS streaming signature frames as object data. Use the SDK's
	// normal TLS transport through a loopback proxy for this emulator.
	var proxy *httptest.Server
	versionOK, versionBad := "2.1.0", "2.1.1"
	if endpoint == "" {
		files, err := os.OpenRoot(t.TempDir())
		if err != nil {
			t.Fatal(err)
		}
		s.files = files
		defer func() { s.files = nil; files.Close() }()
	} else {
		versionOK, versionBad = "2.0.0", "2.0.1"
		proxy = httptest.NewTLSServer(httputil.NewSingleHostReverseProxy(&url.URL{Scheme: "http", Host: endpoint}))
		defer proxy.Close()
		store, err := minio.New(strings.TrimPrefix(proxy.URL, "https://"), &minio.Options{
			Creds: credentials.NewStaticV4("S3RVER", "S3RVER", ""), Region: "us-east-1",
			BucketLookup: minio.BucketLookupPath, Secure: true, Transport: proxy.Client().Transport,
		})
		if err != nil {
			t.Fatal(err)
		}
		s.store, s.bucket = store, Bucket
		if err = store.MakeBucket(ctx, s.bucket, minio.MakeBucketOptions{}); err != nil {
			t.Fatal(err)
		}
	}
	pub, priv, err := ed25519.GenerateKey(nil)
	if err != nil {
		t.Fatal(err)
	}
	s.key = pub
	t.Setenv("RELEASE_PRIVATE_SEED", base64.StdEncoding.EncodeToString(priv.Seed()))
	h := s.Handler()
	upload := func(version string, payload []byte) {
		t.Helper()
		req := httptest.NewRequest("POST", panel+"/api/v1/staff/modpack-zips?version="+version, bytes.NewReader(payload))
		req.Header.Set("Origin", panel)
		req.Header.Set("Content-Type", "application/zip")
		req.Header.Set("X-CSRF-Token", csrf)
		req.AddCookie(&http.Cookie{Name: sessionName, Value: session})
		out := httptest.NewRecorder()
		h.ServeHTTP(out, req)
		if out.Code != 202 {
			t.Fatalf("upload %s: %d %s", version, out.Code, out.Body.String())
		}
		s.WorkZipPack(ctx)
	}
	upload(versionOK, makePackZIP(t, "mods/core.jar", "config/options.toml"))
	upload(versionBad, makePackZIP(t, "wrong-root/core.jar"))
	var id, version string
	var payload, signature []byte
	if err = s.DB.QueryRow(ctx, "SELECT id,version,payload,signature FROM packs WHERE stable").Scan(&id, &version, &payload, &signature); err != nil {
		t.Fatal(err)
	}
	var published pack
	if version != versionOK || !ed25519.Verify(pub, payload, signature) || json.Unmarshal(payload, &published) != nil || published.Archive == nil {
		t.Fatal("ZIP valid tidak terbit atau ZIP tidak valid mengganti rilis aktif")
	}
	token := random()
	if _, err = s.DB.Exec(ctx, "INSERT INTO native_sessions VALUES($1,$2,'launcher',NULL,now()+interval '1 minute')", digest(token), playerID); err != nil {
		t.Fatal(err)
	}
	request := httptest.NewRequest("POST", "/api/v1/releases/"+id+"/download-links", bytes.NewBufferString(`{"hashes":["`+published.Archive.SHA+`"]}`))
	request.Header.Set("Authorization", "Bearer "+token)
	out := httptest.NewRecorder()
	h.ServeHTTP(out, request)
	if out.Code != 200 {
		t.Fatalf("tautan ZIP: %d %s", out.Code, out.Body.String())
	}
	var links struct{ Data map[string]string }
	if err := json.Unmarshal(out.Body.Bytes(), &links); err != nil {
		t.Fatal(err)
	}
	link := links.Data[published.Archive.SHA]
	var response *http.Response
	if proxy == nil {
		if link != "/api/v1/releases/"+id+"/files/"+published.Archive.SHA || published.Min != "0.0.3" {
			t.Fatalf("tautan atau versi minimum disk salah: %s %s", link, published.Min)
		}
		download := func(bearer, byteRange string) *httptest.ResponseRecorder {
			req := httptest.NewRequest("GET", link, nil)
			if bearer != "" {
				req.Header.Set("Authorization", "Bearer "+bearer)
			}
			if byteRange != "" {
				req.Header.Set("Range", byteRange)
			}
			out := httptest.NewRecorder()
			h.ServeHTTP(out, req)
			return out
		}
		if got := download("", ""); got.Code != 401 {
			t.Fatalf("unduh anonim: %d", got.Code)
		}
		if got := download(token, "bytes=0-3"); got.Code != 206 || got.Body.String() != "PK\x03\x04" {
			t.Fatalf("unduh parsial: %d %q", got.Code, got.Body.Bytes())
		}
		response = download(token, "").Result()
	} else {
		response, err = proxy.Client().Get(link)
		if err != nil {
			t.Fatal(err)
		}
	}
	defer response.Body.Close()
	hash := sha256.New()
	n, err := io.Copy(hash, io.LimitReader(response.Body, published.Archive.Size+1))
	if err != nil || response.StatusCode != 200 || n != published.Archive.Size ||
		hex.EncodeToString(hash.Sum(nil)) != published.Archive.SHA {
		t.Fatalf("ZIP yang diunduh tidak cocok. HTTP %d, byte %d, galat %v", response.StatusCode, n, err)
	}
	var status string
	if err = s.DB.QueryRow(ctx, "SELECT state FROM zip_pack_uploads WHERE version=$1", versionBad).Scan(&status); err != nil || status != "failed" {
		t.Fatalf("status ZIP gagal: %q %v", status, err)
	}
}

func TestZipPackLayout(t *testing.T) {
	validated := func(paths ...string) ([]packFile, error) {
		raw := makePackZIP(t, paths...)
		z, err := zip.NewReader(bytes.NewReader(raw), int64(len(raw)))
		if err != nil {
			t.Fatal(err)
		}
		return validateZipPack(z, "test")
	}
	files, err := validated("mods/core.jar", "config/nested/options.toml")
	if err != nil || len(files) != 2 || files[0].Size != 7 || files[0].SHA == "" {
		t.Fatalf("manifest ZIP: %v (%d)", err, len(files))
	}
	for _, paths := range [][]string{
		{"instance/mods/core.jar"},
		{"mods/core.jar", "mods/CORE.jar"},
		{"mods/core.jar", "config/../options.toml"},
		{"mods/core.jar", "config/a", "config/a/b"},
		{"config/options.toml"},
	} {
		if _, err := validated(paths...); err == nil {
			t.Errorf("jalur tidak valid diterima: %v", paths)
		}
	}
}

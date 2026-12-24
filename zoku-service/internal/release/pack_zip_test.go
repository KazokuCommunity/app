package release

import (
	"archive/zip"
	"bytes"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"os"
	"testing"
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

func exerciseZipPublication(t *testing.T, s *Service, panel, session, csrf string) {
	t.Helper()
	ctx := t.Context()
	versionOK, versionBad := "2.1.0", "2.1.1"
	files, err := os.OpenRoot(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	s.files = files
	defer func() { s.files = nil; files.Close() }()
	h := s.Handler()
	send := func(query string, payload []byte, want int) {
		t.Helper()
		req := httptest.NewRequest("POST", panel+"/api/v1/staff/modpack-zips?"+query, bytes.NewReader(payload))
		req.Header.Set("Origin", panel)
		req.Header.Set("Content-Type", "application/zip")
		req.Header.Set("X-CSRF-Token", csrf)
		req.AddCookie(&http.Cookie{Name: sessionName, Value: session})
		out := httptest.NewRecorder()
		h.ServeHTTP(out, req)
		if out.Code != want {
			t.Fatalf("upload %s: %d, ingin %d: %s", query, out.Code, want, out.Body.String())
		}
		s.WorkZipPack(ctx)
	}
	upload := func(version string, payload []byte) { t.Helper(); send("version="+version, payload, 202) }
	upload(versionOK, makePackZIP(t, "mods/core.jar", "config/options.toml"))
	upload(versionBad, makePackZIP(t, "wrong-root/core.jar"))
	var id, version string
	var payload []byte
	if err = s.DB.QueryRow(ctx, "SELECT id,version,payload FROM packs WHERE stable").Scan(&id, &version, &payload); err != nil {
		t.Fatal(err)
	}
	var published pack
	if version != versionOK || json.Unmarshal(payload, &published) != nil || published.Archive == nil {
		t.Fatal("ZIP valid tidak terbit atau ZIP tidak valid mengganti rilis aktif")
	}
	request := httptest.NewRequest("POST", "/api/v1/releases/"+id+"/download-links", bytes.NewBufferString(`{"hashes":["`+published.Archive.SHA+`"]}`))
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
	if link != "/api/v1/releases/"+id+"/files/"+published.Archive.SHA || published.Min != "0.0.3" {
		t.Fatalf("tautan atau versi minimum disk salah: %s %s", link, published.Min)
	}
	download := func(path, byteRange string) *httptest.ResponseRecorder {
		req := httptest.NewRequest("GET", path, nil)
		if byteRange != "" {
			req.Header.Set("Range", byteRange)
		}
		out := httptest.NewRecorder()
		h.ServeHTTP(out, req)
		return out
	}
	info := download("/api/v1/public/modpack", "")
	var public struct {
		Data struct {
			Version string
			Size    int64  `json:"size_bytes"`
			SHA     string `json:"sha256"`
		}
	}
	if info.Code != 200 || json.Unmarshal(info.Body.Bytes(), &public) != nil || public.Data.Version != versionOK ||
		public.Data.Size != published.Archive.Size || public.Data.SHA != published.Archive.SHA {
		t.Fatalf("info modpack publik: %d %s", info.Code, info.Body.String())
	}
	zipped := download("/api/v1/public/modpack/download", "")
	if zipped.Code != 200 || int64(zipped.Body.Len()) != published.Archive.Size ||
		zipped.Header().Get("Content-Disposition") != `attachment; filename="Zoku-Modpack-`+versionOK+`.zip"` {
		t.Fatalf("unduh ZIP publik: %d %q", zipped.Code, zipped.Header().Get("Content-Disposition"))
	}
	if got := download("/api/v1/servers/kazoku/active-release", ""); got.Code != 200 {
		t.Fatalf("rilis aktif tanpa akun: %d", got.Code)
	}
	var manifest struct{ Data pack }
	if got := download("/api/v1/releases/"+id+"/manifest", ""); got.Code != 200 ||
		json.Unmarshal(got.Body.Bytes(), &manifest) != nil || manifest.Data.ID != id || manifest.Data.Archive == nil {
		t.Fatalf("manifest tanpa tanda tangan: %d %s", got.Code, got.Body.String())
	}
	if got := download(link, "bytes=0-3"); got.Code != 206 || got.Body.String() != "PK\x03\x04" {
		t.Fatalf("unduh parsial: %d %q", got.Code, got.Body.Bytes())
	}
	response := download(link, "").Result()
	defer response.Body.Close()
	hash := sha256.New()
	n, err := io.Copy(hash, io.LimitReader(response.Body, published.Archive.Size+1))
	if err != nil || response.StatusCode != 200 || n != published.Archive.Size ||
		hex.EncodeToString(hash.Sum(nil)) != published.Archive.SHA {
		t.Fatalf("ZIP yang diunduh tidak cocok. HTTP %d, byte %d, galat %v", response.StatusCode, n, err)
	}
	// Varian minimal boleh memakai nomor versi yang sama dan tidak menggeser regular.
	if got := download("/api/v1/servers/kazoku/active-release?variant=minimal", ""); got.Code != 404 {
		t.Fatalf("minimal belum diterbitkan: %d", got.Code)
	}
	send("variant=raksasa&version="+versionOK, makePackZIP(t, "mods/core.jar"), 422)
	send("variant=minimal&version="+versionOK, makePackZIP(t, "mods/inti.jar"), 202)
	send("variant=minimal&version="+versionOK, makePackZIP(t, "mods/inti.jar"), 409)
	active := func(variant string) string {
		t.Helper()
		var item struct {
			Data struct {
				ID      string `json:"release_id"`
				Variant string
			}
		}
		got := download("/api/v1/servers/kazoku/active-release?variant="+variant, "")
		if got.Code != 200 || json.Unmarshal(got.Body.Bytes(), &item) != nil || item.Data.Variant != variant {
			t.Fatalf("rilis aktif %s: %d %s", variant, got.Code, got.Body.String())
		}
		return item.Data.ID
	}
	minimal := active("minimal")
	if active("regular") != id || minimal == id {
		t.Fatal("menerbitkan minimal mengganti regular")
	}
	for _, each := range []string{id, minimal} {
		if got := download("/api/v1/releases/"+each+"/manifest", ""); got.Code != 200 {
			t.Fatalf("manifest %s: %d", each, got.Code)
		}
	}
	if got := download("/api/v1/servers/kazoku/active-release?variant=raksasa", ""); got.Code != 400 {
		t.Fatalf("varian asing: %d", got.Code)
	}
	var offered struct {
		Data []struct{ Variant, Version string }
	}
	if got := download("/api/v1/public/modpacks", ""); got.Code != 200 ||
		json.Unmarshal(got.Body.Bytes(), &offered) != nil || len(offered.Data) != 2 ||
		offered.Data[0].Variant != "minimal" || offered.Data[1].Variant != "regular" {
		t.Fatalf("daftar modpack: %d %s", got.Code, got.Body.String())
	}
	if got := download("/api/v1/public/modpack/download?variant=minimal", ""); got.Header().Get("Content-Disposition") != `attachment; filename="Zoku-Modpack-minimal-`+versionOK+`.zip"` {
		t.Fatalf("nama ZIP minimal: %q", got.Header().Get("Content-Disposition"))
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

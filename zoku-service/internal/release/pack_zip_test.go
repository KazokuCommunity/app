package release

import (
	"archive/zip"
	"bytes"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"net/http/httptest"
	"os"
	"strings"
	"testing"

	"github.com/google/uuid"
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
		if strings.HasSuffix(path, "/") || strings.Contains(path, "kosong") {
			continue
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
	part := func(method, query string, payload []byte, want int) (reply struct {
		Data struct {
			ID       string
			Received int64
			State    string
		}
	}) {
		t.Helper()
		req := httptest.NewRequest(method, panel+"/api/v1/staff/modpack-zips/uploads"+query, bytes.NewReader(payload))
		req.Header.Set("Origin", panel)
		req.Header.Set("Content-Type", "application/octet-stream")
		req.Header.Set("X-CSRF-Token", csrf)
		req.AddCookie(&http.Cookie{Name: sessionName, Value: session})
		out := httptest.NewRecorder()
		h.ServeHTTP(out, req)
		if out.Code != want {
			t.Fatalf("%s %s: %d, ingin %d: %s", method, query, out.Code, want, out.Body.String())
		}
		if want < 300 {
			if err := json.Unmarshal(out.Body.Bytes(), &reply); err != nil {
				t.Fatal(err)
			}
		}
		return
	}
	// send memulai unggahan lalu mengirimnya dalam dua bagian; want adalah kode saat memulai.
	notes := []byte(`{"summary":" Mod baru ","body":"Menambah Jade."}`)
	send := func(query string, payload []byte, want int) {
		t.Helper()
		started := part("POST", fmt.Sprintf("?%s&size=%d", query, len(payload)), notes, want)
		if want != 201 {
			return
		}
		half, chunk := len(payload)/2, "/"+started.Data.ID+"?offset="
		if got := part("PUT", chunk+"0", payload[:half], 200); got.Data.Received != int64(half) || got.Data.State != "uploading" {
			t.Fatalf("bagian pertama: %+v", got)
		}
		s.WorkZipPack(ctx)
		// Bagian yang terkirim ulang atau terlalu maju tidak ditulis; posisinya dikembalikan.
		for _, offset := range []string{"0", fmt.Sprint(half + 1)} {
			if got := part("PUT", chunk+offset, payload[:half], 200); got.Data.Received != int64(half) {
				t.Fatalf("offset %s: %+v", offset, got)
			}
		}
		part("PUT", chunk+fmt.Sprint(half), append(bytes.Clone(payload[half:]), 'x'), 413)
		if got := part("PUT", chunk+fmt.Sprint(half), payload[half:], 200); got.Data.Received != int64(len(payload)) || got.Data.State != "pending" {
			t.Fatalf("bagian terakhir: %+v", got)
		}
		part("PUT", chunk+fmt.Sprint(len(payload)), []byte("x"), 409)
		s.WorkZipPack(ctx)
	}
	part("POST", "?version=3.0.0&size=0", notes, 413)
	part("POST", fmt.Sprintf("?version=3.0.0&size=%d", zipPackLimit+1), notes, 413)
	part("POST", "?version=3.0.1&size=1073741824", notes, 201)
	part("POST", "?version=3.0.0&size=10", nil, 400)
	part("POST", "?version=3.0.0&size=10", []byte(`{"summary":" ","body":"isi"}`), 422)
	part("POST", "?version=3.0.0&size=10", []byte(`{"summary":"a","body":"`+strings.Repeat("b", 3001)+`"}`), 422)
	part("PUT", "/"+uuid.NewString()+"?offset=0", []byte("x"), 404)
	// Halaman yang dimuat ulang boleh memulai versi yang sama dari awal.
	abandoned := part("POST", "?version=3.0.0&size=10", notes, 201).Data.ID
	part("PUT", "/"+abandoned+"?offset=0", []byte("12345"), 200)
	fresh := part("POST", "?version=3.0.0&size=10", notes, 201).Data.ID
	part("PUT", "/"+abandoned+"?offset=5", []byte("67890"), 409)
	part("PUT", "/"+fresh+"?offset=0", []byte("12345"), 200)
	if _, err := s.DB.Exec(ctx, "UPDATE zip_pack_uploads SET touched_at=now()-interval '20 minutes' WHERE id=$1", fresh); err != nil {
		t.Fatal(err)
	}
	s.WorkZipPack(ctx)
	part("PUT", "/"+fresh+"?offset=5", []byte("67890"), 409)
	for _, id := range []string{abandoned, fresh} {
		if _, err := files.Stat("pack-uploads/" + id); !os.IsNotExist(err) {
			t.Fatalf("sisa unggahan %s tidak dihapus: %v", id, err)
		}
	}
	upload := func(version string, payload []byte) { t.Helper(); send("version="+version, payload, 201) }
	upload(versionOK, makePackZIP(t, "mods/core.jar", "config/options.toml"))
	upload(versionBad, makePackZIP(t, "wrong-root/core.jar"))
	var id, version string
	var payload []byte
	if err = s.DB.QueryRow(ctx, "SELECT id,version,payload FROM packs WHERE stable").Scan(&id, &version, &payload); err != nil {
		t.Fatal(err)
	}
	var summary, body string
	if err = s.DB.QueryRow(ctx, "SELECT summary,body FROM public_notes WHERE release_id=$1", id).Scan(&summary, &body); err != nil || summary != "Mod baru" || body != "Menambah Jade." {
		t.Fatalf("catatan rilis: %q %q %v", summary, body, err)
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
	send("variant=minimal&version="+versionOK, makePackZIP(t, "mods/inti.jar"), 201)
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
	if got := download("/api/v1/servers/kazoku/active-release?variant=highend", ""); got.Code != 404 {
		t.Fatalf("High End belum diterbitkan: %d", got.Code)
	}
	send("variant=highend&version="+versionOK, makePackZIP(t, "mods/inti.jar", "options.txt", "shaderpacks/a.zip"), 201)
	highend := active("highend")
	if active("regular") != id || active("minimal") != minimal || minimal == id || highend == minimal {
		t.Fatal("varian saling mengganti")
	}
	for _, each := range []string{id, minimal, highend} {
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
		json.Unmarshal(got.Body.Bytes(), &offered) != nil || len(offered.Data) != 3 ||
		offered.Data[0].Variant != "minimal" || offered.Data[1].Variant != "regular" || offered.Data[2].Variant != "highend" {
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
	free := []string{"mods/", "mods/core.jar", "mods/khusus/tambahan.jar", "mods/daftar.txt", "options.txt", "servers.dat",
		"config/", "config/kosong.toml", "resourcepacks/Paket é.zip", "shaderpacks/a.zip", "kubejs/startup_scripts/a.js"}
	if files, err = validated(free...); err != nil || len(files) != 9 {
		t.Fatalf("isi bebas ditolak: %v (%d)", err, len(files))
	}
	for _, f := range files {
		if want := map[bool]string{true: "both", false: "client"}[f.Path == "mods/core.jar"]; f.Side != want {
			t.Errorf("sisi %s: %s", f.Path, f.Side)
		}
	}
	for _, paths := range [][]string{
		{"instance/mods/core.jar"},
		{"mods/core.jar", "mods/CORE.jar"},
		{"mods/core.jar", "config/../options.toml"},
		{"mods/core.jar", "config/a", "config/a/b"},
		{"mods/core.jar", "Mods/lain.jar"},
		{"mods/khusus/core.jar"},
		{"config/options.toml"},
	} {
		if _, err := validated(paths...); err == nil {
			t.Errorf("jalur tidak valid diterima: %v", paths)
		}
	}
	for path, want := range map[string]string{
		"config/salah?.json": "config/salah?.json",
		"config/../a.json":   "config/../a.json",
	} {
		if _, err := validated("mods/core.jar", path); err == nil || !strings.Contains(err.Error(), want) {
			t.Errorf("galat tidak menyebut %s: %v", want, err)
		}
	}
	if _, err := validated("modpack/mods/core.jar", "modpack/config/a.json"); err == nil || !strings.Contains(err.Error(), "modpack/") {
		t.Errorf("folder pembungkus tidak disebut: %v", err)
	}
	old := packFile{Path: "mods/core.jar", Size: 1}
	if got := packMinLauncher([]packFile{old, {Path: "config/a/b.toml", Size: 1}}); got != "0.0.3" {
		t.Errorf("isi lama menuntut launcher %s", got)
	}
	for _, f := range []packFile{{Path: "options.txt", Size: 1}, {Path: "config/.versi", Size: 1}, {Path: "config/kosong.toml"},
		{Path: "mods/a/b.jar", Size: 1}, {Path: "mods/a.txt", Size: 1}, {Path: "mods/besar.jar", Size: 129 << 20}} {
		if got := packMinLauncher([]packFile{old, f}); got != "0.1.1" {
			t.Errorf("%s hanya menuntut launcher %s", f.Path, got)
		}
	}
}

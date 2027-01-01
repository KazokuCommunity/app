package release

import (
	"cmp"
	"context"
	"crypto/sha256"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"net/http"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"unicode"
	"unicode/utf8"

	"github.com/google/uuid"
	"github.com/jackc/pgx/v5"
)

type packFile struct {
	Path     string `json:"path"`
	Side     string `json:"side"`
	Source   string `json:"source_id"`
	Size     int64  `json:"size_bytes"`
	SHA      string `json:"sha256"`
	Required bool   `json:"required"`
}
type pack struct {
	Schema    int          `json:"schema_version"`
	ID        string       `json:"release_id"`
	Version   string       `json:"pack_version"`
	Minecraft string       `json:"minecraft"`
	NeoForge  string       `json:"neoforge"`
	Java      int          `json:"java_major"`
	Min       string       `json:"min_launcher"`
	Server    string       `json:"server_id"`
	Files     []packFile   `json:"files"`
	Archive   *packArchive `json:"archive,omitempty"`
}
type packArchive struct {
	Size   int64  `json:"size_bytes"`
	SHA    string `json:"sha256"`
	Source string `json:"source_id"`
}

var packVersion = regexp.MustCompile(`^(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})$`)

// packFileLimit dan packEntryLimit membatasi isi satu modpack; harus sama dengan parse di launcher.
const (
	packFileLimit  = 10000
	packEntryLimit = 512 << 20
	packTotalLimit = 4 << 30
)

// Bentuk yang diterima ZokuLauncher sebelum 0.1.1, dipakai untuk menentukan versi launcher minimum.
var oldPackPath = regexp.MustCompile(`^(mods/[A-Za-z0-9_-][A-Za-z0-9._-]*\.jar|config/([A-Za-z0-9_-][A-Za-z0-9._-]*/)*[A-Za-z0-9_-][A-Za-z0-9._-]*)$`)
var reserved = regexp.MustCompile(`(?i)^(con|prn|aux|nul|com[0-9]|lpt[0-9]|conin\$|conout\$) *(\.|$)`)

// packMinLauncher menaikkan versi minimum hanya bila isinya ditolak launcher lama.
func packMinLauncher(files []packFile) string {
	if len(files) > 1024 {
		return "0.1.1"
	}
	for _, f := range files {
		if !oldPackPath.MatchString(f.Path) || f.Size < 1 || f.Size > 128<<20 {
			return "0.1.1"
		}
	}
	return "0.0.3"
}

// validPackPath hanya menolak jalur yang keluar dari folder game atau tidak bisa dibuat
// di Windows; harus sama dengan safe_path di launcher.
func validPackPath(path string) bool {
	if !utf8.ValidString(path) {
		return false
	}
	for _, part := range strings.Split(path, "/") {
		if part == "" || strings.HasSuffix(part, " ") || strings.HasSuffix(part, ".") || reserved.MatchString(part) ||
			strings.ContainsFunc(part, func(r rune) bool { return unicode.IsControl(r) || strings.ContainsRune(`<>:"|?*\`, r) }) {
			return false
		}
	}
	return true
}

// packSide: hanya JAR langsung di mods/ yang juga dipakai server Minecraft.
func packSide(path string) string {
	if strings.HasPrefix(path, "mods/") && strings.Count(path, "/") == 1 && strings.HasSuffix(path, ".jar") {
		return "both"
	}
	return "client"
}

// PublishPack reads only an operator-curated tree of redistributable files.
func (s *Service) PublishPack(ctx context.Context, dir, version string) error {
	if !packVersion.MatchString(version) {
		return errors.New("versi modpack harus x.y.z")
	}
	m := pack{1, uuid.NewString(), version, "1.21.1", "21.1.268", 21, "", "kazoku", nil, nil}
	seen := map[string]bool{}
	hasMod := false
	var total int64
	e := filepath.WalkDir(dir, func(path string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if d.IsDir() {
			return nil
		}
		rel, e := filepath.Rel(dir, path)
		if e != nil {
			return e
		}
		rel = filepath.ToSlash(rel)
		lower := strings.ToLower(rel)
		if !d.Type().IsRegular() || !validPackPath(rel) || seen[lower] || len(m.Files) >= packFileLimit {
			return fmt.Errorf("berkas tidak valid: %s", rel)
		}
		seen[lower] = true
		side := packSide(rel)
		hasMod = hasMod || side == "both"
		f, e := os.Open(path)
		if e != nil {
			return e
		}
		defer f.Close()
		h := sha256.New()
		n, e := io.Copy(h, io.LimitReader(f, packEntryLimit+1))
		total += n
		if e != nil || n > packEntryLimit || total > packTotalLimit {
			return errors.New("ukuran modpack tidak valid")
		}
		sum := fmt.Sprintf("%x", h.Sum(nil))
		source := "packs/" + m.ID + "/" + sum
		if _, e = f.Seek(0, 0); e != nil {
			return e
		}
		if e = s.putObject(ctx, source, f, n); e != nil {
			return e
		}
		obj, e := s.openObject(ctx, source)
		if e != nil {
			return e
		}
		h.Reset()
		count, e := io.Copy(h, io.LimitReader(obj, n+1))
		obj.Close()
		if e != nil || count != n || fmt.Sprintf("%x", h.Sum(nil)) != sum {
			return errors.New("isi objek berubah")
		}
		m.Files = append(m.Files, packFile{rel, side, source, n, sum, true})
		return nil
	})
	if e != nil {
		return e
	}
	if !hasMod {
		return errors.New("tambahkan setidaknya satu mods/nama.jar")
	}
	m.Min = packMinLauncher(m.Files)
	payload, e := json.Marshal(m)
	if e != nil {
		return e
	}
	tx, e := s.DB.Begin(ctx)
	if e != nil {
		return e
	}
	defer tx.Rollback(ctx)
	stable := os.Getenv("ZOKU_ENV") == "local" && os.Getenv("PACK_CANDIDATE") != "1"
	if stable {
		if _, e = tx.Exec(ctx, "UPDATE packs SET stable=false WHERE stable AND variant='regular'"); e != nil {
			return e
		}
	}
	if _, e = tx.Exec(ctx, "INSERT INTO packs(id,version,payload,stable) VALUES($1,$2,$3,$4)", m.ID, version, payload, stable); e != nil {
		return e
	}
	if _, e = tx.Exec(ctx, "INSERT INTO audit_events(actor,action,target,request_id,reason) VALUES('local-operator',$4,$1,$2,$3)", m.ID, uuid.NewString(), version, map[bool]string{true: "pack.stable", false: "pack.candidate"}[stable]); e != nil {
		return e
	}
	return tx.Commit(ctx)
}

func (s *Service) launcher(ctx context.Context, auth string) (principal, int) {
	token, ok := strings.CutPrefix(auth, "Bearer ")
	if !ok {
		return principal{}, 401
	}
	p, status := s.nativePrincipal(ctx, token, "launcher")
	p.Roles = []string{}
	return p, status
}

// packVariants diurutkan dari yang paling ringan.
var packVariants = []string{"minimal", "regular", "highend"}

// packVariant membaca ?variant=; kosong berarti regular.
func packVariant(r *http.Request) (string, bool) {
	variant := cmp.Or(r.URL.Query().Get("variant"), "regular")
	return variant, slices.Contains(packVariants, variant)
}

// stablePack memuat modpack aktif, menurut ID bila ada di jalur atau menurut
// varian, dan menulis galatnya sendiri bila gagal.
func (s *Service) stablePack(w http.ResponseWriter, r *http.Request) (m pack, variant string, payload []byte, ok bool) {
	variant, valid := packVariant(r)
	if !valid {
		fail(w, 400)
		return
	}
	var id string
	var e error
	if wanted := r.PathValue("id"); wanted != "" {
		if !validID(wanted) {
			fail(w, 410)
			return
		}
		e = s.DB.QueryRow(r.Context(), "SELECT id,variant,payload FROM packs WHERE stable AND id=$1", wanted).Scan(&id, &variant, &payload)
		if errors.Is(e, pgx.ErrNoRows) {
			fail(w, 410)
			return
		}
	} else {
		e = s.DB.QueryRow(r.Context(), "SELECT id,payload FROM packs WHERE stable AND variant=$1", variant).Scan(&id, &payload)
	}
	if e != nil {
		dbFail(w, e)
		return
	}
	if json.Unmarshal(payload, &m) != nil || m.ID != id {
		fail(w, 503)
		return
	}
	ok = true
	return
}

func packInfo(m pack, variant string) data {
	return data{"variant": variant, "version": m.Version, "size_bytes": m.Archive.Size, "sha256": m.Archive.SHA, "minecraft": m.Minecraft, "neoforge": m.NeoForge}
}

// publicModpacks mendaftar varian yang bisa diunduh, yang paling ringan lebih dulu.
func (s *Service) publicModpacks(w http.ResponseWriter, r *http.Request) {
	rows, e := s.DB.Query(r.Context(), "SELECT variant,payload FROM packs WHERE stable ORDER BY array_position($1::text[],variant)", packVariants)
	if e != nil {
		dbFail(w, e)
		return
	}
	defer rows.Close()
	list := []data{}
	for rows.Next() {
		var variant string
		var payload []byte
		var m pack
		if rows.Scan(&variant, &payload) != nil || json.Unmarshal(payload, &m) != nil {
			fail(w, 503)
			return
		}
		if m.Archive != nil {
			list = append(list, packInfo(m, variant))
		}
	}
	if rows.Err() != nil {
		fail(w, 503)
		return
	}
	reply(w, 200, data{"data": list})
}

// publicModpack melayani ZIP yang diunggah dari Panel untuk pemain tanpa launcher.
func (s *Service) publicModpack(w http.ResponseWriter, r *http.Request) {
	m, variant, _, ok := s.stablePack(w, r)
	if !ok {
		return
	}
	if m.Archive == nil {
		fail(w, 404)
		return
	}
	if !strings.HasSuffix(r.URL.Path, "/download") {
		reply(w, 200, data{"data": packInfo(m, variant)})
		return
	}
	name := "Zoku-Modpack-" + m.Version + ".zip"
	if variant != "regular" {
		name = "Zoku-Modpack-" + variant + "-" + m.Version + ".zip"
	}
	w.Header().Set("Content-Disposition", fmt.Sprintf("attachment; filename=%q", name))
	s.serveReleaseObject(w, r, m.Archive.Source, name, m.Archive.SHA)
}

// gamePack terbuka tanpa akun; launcher mencocokkan ukuran dan SHA-256 dari manifest.
func (s *Service) gamePack(w http.ResponseWriter, r *http.Request) {
	m, variant, payload, ok := s.stablePack(w, r)
	if !ok {
		return
	}
	id := m.ID
	if r.PathValue("id") == "" {
		reply(w, 200, data{"data": data{"release_id": id, "variant": variant, "pack_version": m.Version, "min_launcher": m.Min}})
		return
	}
	hash := r.PathValue("hash")
	if r.Method != "POST" && hash == "" {
		reply(w, 200, data{"data": json.RawMessage(payload)})
		return
	}
	sources := map[string]string{}
	if m.Archive != nil {
		sources[m.Archive.SHA] = m.Archive.Source
	} else {
		for _, f := range m.Files {
			sources[f.SHA] = f.Source
		}
	}
	if r.Method != "POST" {
		if !validHash(hash) || sources[hash] != "packs/"+id+"/"+hash {
			fail(w, 404)
			return
		}
		s.serveReleaseObject(w, r, sources[hash], "modpack", hash)
		return
	}
	var in struct {
		Hashes []string `json:"hashes"`
	}
	body, e := io.ReadAll(http.MaxBytesReader(w, r.Body, 8192))
	if e != nil || json.Unmarshal(body, &in) != nil || len(in.Hashes) == 0 || len(in.Hashes) > 64 {
		fail(w, 400)
		return
	}
	links := map[string]string{}
	for _, h := range in.Hashes {
		if !validHash(h) || sources[h] != "packs/"+id+"/"+h {
			fail(w, 404)
			return
		}
		links[h] = "/api/v1/releases/" + id + "/files/" + h
	}
	reply(w, 200, data{"data": links, "expires_in": 300})
}

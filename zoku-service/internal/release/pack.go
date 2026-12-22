package release

import (
	"context"
	"crypto/ed25519"
	"crypto/sha256"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"net/http"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"time"

	"github.com/google/uuid"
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

var packPath = regexp.MustCompile(`^(mods|config)/([A-Za-z0-9_-][A-Za-z0-9._-]*/)*[A-Za-z0-9_-][A-Za-z0-9._-]*$`)
var reserved = regexp.MustCompile(`(?i)^(con|prn|aux|nul|com[0-9]|lpt[0-9])(\.|$)`)

func validPackPath(path string) bool {
	if !packPath.MatchString(path) {
		return false
	}
	for _, part := range strings.Split(path, "/") {
		if strings.HasSuffix(part, ".") || reserved.MatchString(part) {
			return false
		}
	}
	return true
}

// PublishPack reads only an operator-curated tree of redistributable files.
func (s *Service) PublishPack(ctx context.Context, dir, version string) error {
	if !packVersion.MatchString(version) {
		return errors.New("versi modpack harus x.y.z")
	}
	seed, e := base64.StdEncoding.DecodeString(Required("RELEASE_PRIVATE_SEED"))
	if e != nil || len(seed) != 32 {
		return errors.New("seed tidak valid")
	}
	key := ed25519.NewKeyFromSeed(seed)
	if !key.Public().(ed25519.PublicKey).Equal(s.key) {
		return errors.New("pasangan kunci salah")
	}
	m := pack{1, uuid.NewString(), version, "1.21.1", "21.1.268", 21, "0.0.1", "kazoku", nil, nil}
	if s.files != nil {
		m.Min = "0.0.3"
	}
	seen := map[string]bool{}
	hasMod := false
	var total int64
	e = filepath.WalkDir(dir, func(path string, d fs.DirEntry, err error) error {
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
		if !d.Type().IsRegular() || !validPackPath(rel) || seen[lower] || len(m.Files) >= 1024 {
			return fmt.Errorf("berkas tidak valid: %s", rel)
		}
		seen[lower] = true
		side := "client"
		if strings.HasPrefix(rel, "mods/") {
			if strings.Count(rel, "/") != 1 || !strings.HasSuffix(rel, ".jar") {
				return errors.New("gunakan mods/nama.jar")
			}
			hasMod = true
			side = "both"
		}
		f, e := os.Open(path)
		if e != nil {
			return e
		}
		defer f.Close()
		h := sha256.New()
		n, e := io.Copy(h, io.LimitReader(f, (128<<20)+1))
		total += n
		if e != nil || n < 1 || n > 128<<20 || total > 4<<30 {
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
		return errors.New("modpack kosong")
	}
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
		if _, e = tx.Exec(ctx, "UPDATE packs SET stable=false WHERE stable"); e != nil {
			return e
		}
	}
	if _, e = tx.Exec(ctx, "INSERT INTO packs VALUES($1,$2,$3,$4,$5)", m.ID, version, payload, ed25519.Sign(key, payload), stable); e != nil {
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
func (s *Service) gamePack(w http.ResponseWriter, r *http.Request) {
	ctx := r.Context()
	if _, code := s.launcher(ctx, r.Header.Get("Authorization")); code != 0 {
		fail(w, code)
		return
	}
	var payload, sig []byte
	var id string
	e := s.DB.QueryRow(ctx, "SELECT id,payload,signature FROM packs WHERE stable").Scan(&id, &payload, &sig)
	if e != nil {
		dbFail(w, e)
		return
	}
	var m pack
	if !ed25519.Verify(s.key, payload, sig) || json.Unmarshal(payload, &m) != nil || m.ID != id {
		fail(w, 503)
		return
	}
	if r.PathValue("id") == "" {
		reply(w, 200, data{"data": data{"release_id": id, "pack_version": m.Version, "min_launcher": m.Min}})
		return
	}
	if r.PathValue("id") != id {
		fail(w, 410)
		return
	}
	hash := r.PathValue("hash")
	if r.Method != "POST" && hash == "" {
		reply(w, 200, data{"data": data{"payload_base64": payload, "signature_base64": sig, "key_id": "kazoku-local-v1"}})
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
		if s.files == nil || !validHash(hash) || sources[hash] != "packs/"+id+"/"+hash {
			fail(w, 404)
			return
		}
		s.serveDiskObject(w, r, sources[hash], "modpack", hash)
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
		if s.files != nil {
			links[h] = "/api/v1/releases/" + id + "/files/" + h
			continue
		}
		u, e := s.store.PresignedGetObject(ctx, s.bucket, sources[h], 5*time.Minute, nil)
		if e != nil {
			fail(w, 503)
			return
		}
		links[h] = u.String()
	}
	reply(w, 200, data{"data": links, "expires_in": 300})
}

package release

import (
	"crypto/ed25519"
	"crypto/sha256"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"strconv"
	"strings"
)

type Installer struct {
	Target  string `json:"target"`
	ID      string `json:"artifact_id"`
	Version string `json:"version"`
	Size    int64  `json:"size_bytes"`
	Hash    string `json:"sha256"`
}

func versionParts(s string) (out [3]uint64, ok bool) {
	parts := strings.Split(s, ".")
	if len(parts) != 3 {
		return
	}
	for i, v := range parts {
		n, e := strconv.ParseUint(v, 10, 64)
		if e != nil || strconv.FormatUint(n, 10) != v {
			return
		}
		out[i] = n
	}
	return out, true
}

// Sign on the operator's machine. Only the detached signature goes to the API.
func SignUpdate(target, id, version, path, output string) error {
	_, valid := versionParts(version)
	if !valid || !validID(id) || (target != "linux-x86_64" && target != "windows-x86_64") {
		return fmt.Errorf("metadata installer tidak valid")
	}
	seed, e := base64.StdEncoding.DecodeString(os.Getenv("UPDATE_PRIVATE_SEED"))
	if e != nil || len(seed) != ed25519.SeedSize {
		return fmt.Errorf("UPDATE_PRIVATE_SEED tidak valid")
	}
	key := ed25519.NewKeyFromSeed(seed)
	pub := base64.StdEncoding.EncodeToString(key.Public().(ed25519.PublicKey))
	if pub != os.Getenv("UPDATE_PUBLIC_KEY") || pub == os.Getenv("RELEASE_PUBLIC_KEY") {
		return fmt.Errorf("periksa kunci updater")
	}
	f, e := os.Open(path)
	if e != nil {
		return e
	}
	defer f.Close()
	h := sha256.New()
	size, e := io.Copy(h, f)
	if e != nil || size < 1 || size > 128<<20 {
		return fmt.Errorf("gagal membaca installer atau ukuran di luar batas")
	}
	payload, _ := json.Marshal(Installer{target, id, version, size, fmt.Sprintf("%x", h.Sum(nil))})
	return os.WriteFile(filepath.Join(output, id+".sig"), ed25519.Sign(key, payload), 0644)
}

func (s *Service) update(w http.ResponseWriter, r *http.Request) {
	target := r.PathValue("target")
	current, ok := versionParts(r.PathValue("version"))
	if !ok || r.PathValue("arch") != "x86_64" || (target != "windows" && target != "linux") {
		fail(w, 400)
		return
	}
	var item Installer
	e := s.DB.QueryRow(r.Context(), `SELECT r.target,a.id,r.version,a.size_bytes,a.sha256 FROM channels c JOIN releases r ON r.id=c.release_id JOIN artifacts a ON a.release_id=r.id WHERE r.target=$1 AND r.state='ready'`, target+"-x86_64").Scan(&item.Target, &item.ID, &item.Version, &item.Size, &item.Hash)
	if e != nil {
		dbFail(w, e)
		return
	}
	next, ok := versionParts(item.Version)
	if !ok {
		fail(w, 409)
		return
	}
	for i := range next {
		if next[i] > current[i] {
			break
		}
		if next[i] < current[i] || i == 2 {
			w.WriteHeader(204)
			return
		}
	}
	dir := os.Getenv("UPDATE_DIR")
	pub, e := base64.StdEncoding.DecodeString(os.Getenv("UPDATE_PUBLIC_KEY"))
	if dir == "" || e != nil || len(pub) != 32 || s.key.Equal(ed25519.PublicKey(pub)) {
		fail(w, 503)
		return
	}
	payload, _ := json.Marshal(item)
	sig, e := os.ReadFile(filepath.Join(dir, item.ID+".sig"))
	if e != nil || !ed25519.Verify(pub, payload, sig) {
		fail(w, 503)
		return
	}
	reply(w, 200, data{"key_id": "updater-v1", "payload_base64": payload, "signature_base64": sig})
}

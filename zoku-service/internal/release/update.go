package release

import (
	"errors"
	"net/http"
	"strconv"
	"strings"

	"github.com/jackc/pgx/v5"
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

func (s *Service) update(w http.ResponseWriter, r *http.Request) {
	target := r.PathValue("target")
	current, ok := versionParts(r.PathValue("version"))
	if !ok || r.PathValue("arch") != "x86_64" || (target != "windows" && target != "linux" && target != "linux-deb") {
		fail(w, 400)
		return
	}
	var item Installer
	e := s.DB.QueryRow(r.Context(), `SELECT r.target,a.id,r.version,a.size_bytes,a.sha256 FROM channels c JOIN releases r ON r.id=c.release_id JOIN artifacts a ON a.release_id=r.id WHERE r.target=$1 AND r.state='ready'`, target+"-x86_64").Scan(&item.Target, &item.ID, &item.Version, &item.Size, &item.Hash)
	if errors.Is(e, pgx.ErrNoRows) {
		// Belum ada rilis berarti tidak ada pembaruan, bukan galat.
		w.WriteHeader(204)
		return
	}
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
	reply(w, 200, data{"data": item})
}

package release

import (
	"context"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"net/url"
	"os"
	"strconv"
	"sync"
	"time"
)

// CurseForge mewajibkan kunci API yang tidak boleh ikut dibagikan di launcher. Karena itu
// launcher bertanya ke sini, dan hanya pencarian untuk Minecraft yang diteruskan.
const (
	curseForgeAPI   = "https://api.curseforge.com"
	curseForgeGame  = "432"
	curseForgeAge   = 10 * time.Minute
	curseForgeItems = 512
	curseForgeBody  = 4 << 20
)

type curseForge struct {
	key, base string
	mu        sync.Mutex
	saved     map[string]curseForgeReply
}

type curseForgeReply struct {
	body    json.RawMessage
	expires time.Time
}

func loadCurseForge() *curseForge {
	key := os.Getenv("CURSEFORGE_API_KEY")
	if key == "" {
		return nil
	}
	return &curseForge{key: key, base: curseForgeAPI, saved: map[string]curseForgeReply{}}
}

// kelas dan penyortiran milik CurseForge.
var curseForgeKinds = map[string]string{"mod": "6", "resourcepack": "12", "shader": "6552"}
var curseForgeSorts = map[string]string{"": "2", "relevance": "2", "downloads": "6", "updated": "3"}

var errCurseForgeMissing = errors.New("tidak ada di CurseForge")

func (c *curseForge) cached(path string) (json.RawMessage, bool) {
	c.mu.Lock()
	defer c.mu.Unlock()
	reply, ok := c.saved[path]
	return reply.body, ok && time.Now().Before(reply.expires)
}

func (c *curseForge) keep(path string, body json.RawMessage) {
	c.mu.Lock()
	defer c.mu.Unlock()
	if len(c.saved) >= curseForgeItems {
		clear(c.saved)
	}
	c.saved[path] = curseForgeReply{body, time.Now().Add(curseForgeAge)}
}

var curseForgeClient = &http.Client{Timeout: 15 * time.Second}

func (c *curseForge) fetch(ctx context.Context, path string) (json.RawMessage, error) {
	req, err := http.NewRequestWithContext(ctx, "GET", c.base+path, nil)
	if err != nil {
		return nil, err
	}
	req.Header.Set("x-api-key", c.key)
	req.Header.Set("Accept", "application/json")
	res, err := curseForgeClient.Do(req)
	if err != nil {
		return nil, err
	}
	defer res.Body.Close()
	if res.StatusCode == http.StatusNotFound {
		return nil, errCurseForgeMissing
	}
	body, err := io.ReadAll(io.LimitReader(res.Body, curseForgeBody+1))
	if err != nil {
		return nil, err
	}
	if res.StatusCode != http.StatusOK || len(body) > curseForgeBody || !json.Valid(body) {
		return nil, errors.New("CurseForge menjawab HTTP " + strconv.Itoa(res.StatusCode))
	}
	return body, nil
}

func curseForgeNumber(text string, most int) bool {
	n, err := strconv.Atoi(text)
	return err == nil && n >= 0 && n <= most && strconv.Itoa(n) == text
}

// curseForgePath menyusun permintaan dari pilihan yang dikenal saja.
func curseForgePath(r *http.Request) (string, bool) {
	q := r.URL.Query()
	kind, known := curseForgeKinds[q.Get("kind")]
	if id := r.PathValue("id"); id != "" {
		if !curseForgeNumber(id, 1<<31-1) {
			return "", false
		}
		switch r.PathValue("part") {
		case "":
			return "/v1/mods/" + id, true
		case "description":
			return "/v1/mods/" + id + "/description", true
		case "files":
			if !known {
				return "", false
			}
			query := url.Values{"gameVersion": {"1.21.1"}, "pageSize": {"50"}}
			if q.Get("kind") == "mod" {
				query.Set("modLoaderType", "6")
			}
			return "/v1/mods/" + id + "/files?" + query.Encode(), true
		}
		return "", false
	}
	index, text := q.Get("index"), q.Get("q")
	if index == "" {
		index = "0"
	}
	sort, sorted := curseForgeSorts[q.Get("sort")]
	if !known || !sorted || !curseForgeNumber(index, 9900) || len([]rune(text)) > 80 {
		return "", false
	}
	query := url.Values{"gameId": {curseForgeGame}, "classId": {kind}, "gameVersion": {"1.21.1"}, "sortField": {sort}, "sortOrder": {"desc"}, "pageSize": {"20"}, "index": {index}}
	if text != "" {
		query.Set("searchFilter", text)
	}
	if q.Get("kind") == "mod" {
		query.Set("modLoaderType", "6")
	}
	return "/v1/mods/search?" + query.Encode(), true
}

func (s *Service) curseForgeSearch(w http.ResponseWriter, r *http.Request) {
	if s.curse == nil {
		failCode(w, 503, "curseforge_unavailable")
		return
	}
	path, ok := curseForgePath(r)
	if !ok {
		fail(w, 400)
		return
	}
	body, ok := s.curse.cached(path)
	if !ok {
		// Hanya permintaan baru yang dihitung, supaya kuota kuncinya tidak habis.
		if !s.limitAuth(w, r, "curseforge", 900) {
			return
		}
		var err error
		if body, err = s.curse.fetch(r.Context(), path); errors.Is(err, errCurseForgeMissing) {
			fail(w, 404)
			return
		} else if err != nil {
			failCode(w, 502, "curseforge_failed")
			return
		}
		s.curse.keep(path, body)
	}
	reply(w, 200, body)
}

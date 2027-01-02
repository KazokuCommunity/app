package release

import (
	"bytes"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"github.com/google/uuid"
	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"
	"io"
	"log"
	"net/http"
	"os"
	"regexp"
	"strings"
	"time"
)

type data = map[string]any

func reply(w http.ResponseWriter, status int, value any) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(status)
	json.NewEncoder(w).Encode(value)
}
func fail(w http.ResponseWriter, status int) {
	failCode(w, status, strings.ReplaceAll(strings.ToLower(http.StatusText(status)), " ", "_"))
}
func failCode(w http.ResponseWriter, status int, code string) {
	w.Header().Set("Content-Type", "application/problem+json")
	w.WriteHeader(status)
	json.NewEncoder(w).Encode(data{"title": http.StatusText(status), "status": status, "code": code, "request_id": w.Header().Get("X-Request-ID")})
}
func (s *Service) Handler() http.Handler {
	mux := http.NewServeMux()
	s.identityRoutes(mux)
	mux.HandleFunc("GET /api/v1/staff/modpack-zips", s.zipUploads)
	mux.HandleFunc("POST /api/v1/staff/modpack-zips/uploads", s.startZip)
	mux.HandleFunc("PUT /api/v1/staff/modpack-zips/uploads/{id}", s.zipChunk)
	mux.HandleFunc("POST /api/v1/game/sync", s.gameSync)
	mux.HandleFunc("GET /api/v1/staff/players", s.players)
	mux.HandleFunc("POST /api/v1/staff/players/{name}/password", s.resetPlayer)
	mux.HandleFunc("POST /api/v1/staff/game-token", s.newGameToken)
	mux.HandleFunc("GET /metrics", s.metrics)
	mux.HandleFunc("GET /updates/{target}/{arch}/{version}", s.update)
	mux.HandleFunc("GET /api/v1/servers/kazoku/active-release", s.gamePack)
	mux.HandleFunc("GET /api/v1/releases/{id}/manifest", s.gamePack)
	mux.HandleFunc("GET /api/v1/releases/{id}/files/{hash}", s.gamePack)
	mux.HandleFunc("POST /api/v1/releases/{id}/download-links", s.gamePack)
	mux.HandleFunc("GET /livez", func(w http.ResponseWriter, r *http.Request) { w.WriteHeader(204) })
	mux.HandleFunc("GET /readyz", func(w http.ResponseWriter, r *http.Request) {
		if s.DB.Ping(r.Context()) != nil {
			fail(w, 503)
			return
		}
		w.WriteHeader(204)
	})
	mux.HandleFunc("GET /api/v1/public/servers/kazoku", s.status)
	mux.HandleFunc("GET /api/v1/public/curseforge/search", s.curseForgeSearch)
	mux.HandleFunc("GET /api/v1/public/curseforge/mods/{id}", s.curseForgeSearch)
	mux.HandleFunc("GET /api/v1/public/curseforge/mods/{id}/{part}", s.curseForgeSearch)
	mux.HandleFunc("GET /api/v1/public/changelogs", s.changelogs)
	mux.HandleFunc("GET /api/v1/public/changelogs/{id}", s.changelogs)
	mux.HandleFunc("GET /api/v1/staff/operations", s.operations)
	mux.HandleFunc("POST /api/v1/staff/operations", s.operations)
	mux.HandleFunc("GET /api/v1/staff/server-update", s.panelUpdate)
	mux.HandleFunc("POST /api/v1/staff/server-update", s.panelUpdate)
	mux.HandleFunc("POST /api/v1/staff/storage/s3/test", s.testS3Bucket)
	mux.HandleFunc("GET /api/v1/public/launcher-releases", s.list)
	mux.HandleFunc("GET /api/v1/public/downloads/{id}", s.download)
	mux.HandleFunc("GET /api/v1/public/modpacks", s.publicModpacks)
	mux.HandleFunc("GET /api/v1/public/modpack", s.publicModpack)
	mux.HandleFunc("GET /api/v1/public/modpack/download", s.publicModpack)
	mux.HandleFunc("GET /api/v1/staff/channels/{id}", s.staff)
	mux.HandleFunc("GET /api/v1/staff/jobs/{id}", s.staff)
	for _, path := range []string{"releases", "releases/{id}/artifacts", "releases/{id}/validate", "releases/{id}/withdraw", "channels/{id}/promotions"} {
		mux.HandleFunc("POST /api/v1/staff/"+path, s.staff)
	}
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("X-Request-ID", uuid.NewString())
		w.Header().Set("Cache-Control", "no-store")
		mux.ServeHTTP(w, r)
	})
}
func (s *Service) list(w http.ResponseWriter, r *http.Request) {
	if c := r.URL.Query().Get("channel"); c != "" && c != "stable" {
		fail(w, 400)
		return
	}
	rows, e := s.DB.Query(r.Context(), `SELECT r.target,r.version,r.notes,a.id,a.size_bytes,a.sha256 FROM channels c JOIN releases r ON r.id=c.release_id JOIN artifacts a ON a.release_id=r.id WHERE r.state='ready' ORDER BY r.target`)
	if e != nil {
		fail(w, 503)
		return
	}
	defer rows.Close()
	list := []data{}
	for rows.Next() {
		var target, ver, notes, id, hash string
		var size int64
		if rows.Scan(&target, &ver, &notes, &id, &size, &hash) != nil {
			fail(w, 503)
			return
		}
		list = append(list, data{"target": target, "version": ver, "notes": notes, "artifact_id": id, "size_bytes": size, "sha256": hash, "experimental": os.Getenv("ZOKU_ENV") == "local"})
	}
	if rows.Err() != nil {
		fail(w, 503)
		return
	}
	reply(w, 200, data{"data": list, "next_cursor": nil})
}
func (s *Service) download(w http.ResponseWriter, r *http.Request) {
	id := r.PathValue("id")
	if !validID(id) {
		fail(w, 404)
		return
	}
	var active bool
	var target, digest string
	e := s.DB.QueryRow(r.Context(), `SELECT r.state='ready' AND c.release_id IS NOT NULL,r.target,a.sha256 FROM artifacts a JOIN releases r ON r.id=a.release_id LEFT JOIN channels c ON c.release_id=r.id WHERE a.id=$1`, id).Scan(&active, &target, &digest)
	if errors.Is(e, pgx.ErrNoRows) {
		fail(w, 404)
		return
	}
	if e != nil {
		fail(w, 503)
		return
	}
	if !active {
		fail(w, 410)
		return
	}
	filename, known := launcherFilenames[target]
	if !known {
		fail(w, 404)
		return
	}
	w.Header().Set("Content-Disposition", fmt.Sprintf("attachment; filename=%q", filename))
	s.serveReleaseObject(w, r, id, filename, digest)
}
func validID(s string) bool { u, e := uuid.Parse(s); return e == nil && u.String() == s }
func (s *Service) staff(w http.ResponseWriter, r *http.Request) {
	if os.Getenv("ZOKU_ENV") == "staging" && strings.HasSuffix(r.URL.Path, "/promotions") {
		fail(w, 403)
		return
	}
	ctx := r.Context()
	p, ok := s.staffRequest(w, r)
	if !ok {
		return
	}
	actor, status := p.ID, 0
	id := r.PathValue("id")
	if strings.Contains(r.Pattern, "channels/") {
		if target, stable := strings.CutSuffix(id, "-stable"); !stable || launcherFilenames[target] == "" {
			fail(w, 404)
			return
		}
	} else if id != "" && !validID(id) {
		fail(w, 400)
		return
	}
	if r.Method == "GET" {
		var result []byte
		query := "SELECT row_to_json(j) FROM jobs j WHERE id=$1"
		if strings.Contains(r.Pattern, "channels/") {
			query = "SELECT row_to_json(c) FROM channels c WHERE id=$1"
		}
		e := s.DB.QueryRow(ctx, query, id).Scan(&result)
		if e != nil {
			fail(w, 404)
			return
		}
		var item data
		json.Unmarshal(result, &item)
		if rev, ok := item["revision"]; ok {
			w.Header().Set("ETag", fmt.Sprintf("\"%.0f\"", rev))
		}
		reply(w, 200, data{"data": item})
		return
	}
	key := r.Header.Get("Idempotency-Key")
	if !validID(key) {
		fail(w, 400)
		return
	}
	upload := strings.HasSuffix(r.Pattern, "/artifacts")
	storage := r.URL.Query().Get("storage")
	if upload && !s.s3UploadAllowed(w, r, storage) {
		return
	}
	var limit int64 = 65536
	if upload {
		limit = 128 << 20
		deadline := time.Now().Add(10 * time.Minute)
		controller := http.NewResponseController(w)
		_ = controller.SetReadDeadline(deadline)
		_ = controller.SetWriteDeadline(deadline)
	}
	body, e := io.ReadAll(http.MaxBytesReader(w, r.Body, limit))
	if e != nil {
		fail(w, 413)
		return
	}
	h := sha256.Sum256(body)
	hash := hex.EncodeToString(h[:])
	digest := fmt.Sprintf("%x", sha256.Sum256([]byte(hash+"/"+r.Header.Get("If-Match"))))
	if upload && storage == "s3" {
		digest = fmt.Sprintf("%x", sha256.Sum256([]byte(digest+"/s3")))
	}
	tx, e := s.DB.Begin(ctx)
	if e != nil {
		fail(w, 503)
		return
	}
	defer tx.Rollback(ctx)
	if _, e = tx.Exec(ctx, "SELECT pg_advisory_xact_lock(hashtextextended($1,0))", actor+key); e != nil {
		fail(w, 503)
		return
	}
	var previous string
	var result []byte
	lookupErr := tx.QueryRow(ctx, "SELECT digest,status,result FROM request_results WHERE actor=$1 AND route=$2 AND key=$3", actor, r.URL.Path, key).Scan(&previous, &status, &result)
	if lookupErr == nil {
		if previous != digest {
			fail(w, 409)
			return
		}
		reply(w, status, json.RawMessage(result))
		return
	}
	if !errors.Is(lookupErr, pgx.ErrNoRows) {
		fail(w, 503)
		return
	}
	var in struct {
		Target, Version, Notes, Reason, Operation string
		Release                                   string `json:"release_id"`
	}
	if !upload && len(body) > 0 && json.Unmarshal(body, &in) != nil {
		fail(w, 400)
		return
	}
	status = 201
	out := data{}
	action := r.Pattern
	switch {
	case strings.HasSuffix(action, "/releases"):
		if launcherFilenames[in.Target] == "" || !regexp.MustCompile(`^[0-9]+\.[0-9]+\.[0-9]+(-[A-Za-z0-9.-]+)?$`).MatchString(in.Version) {
			fail(w, 422)
			return
		}
		e = tx.QueryRow(ctx, "INSERT INTO releases(target,version,notes) VALUES($1,$2,$3) RETURNING id", in.Target, in.Version, in.Notes).Scan(&id)
		out["id"] = id
	case upload:
		if len(body) == 0 {
			fail(w, 422)
			return
		}
		var target, state string
		if tx.QueryRow(ctx, "SELECT target,state FROM releases WHERE id=$1 FOR UPDATE", id).Scan(&target, &state) != nil || state != "draft" {
			fail(w, 409)
			return
		}
		if target == debLauncher && !hasDebHeader(body) {
			failCode(w, 422, "invalid_deb")
			return
		}
		file := uuid.NewString()
		e = s.putReleaseObject(ctx, file, bytes.NewReader(body), int64(len(body)), storage == "s3")
		if e == nil {
			_, e = tx.Exec(ctx, `INSERT INTO artifacts(id,release_id,sha256,size_bytes) VALUES($1,$2,$3,$4) ON CONFLICT(release_id) DO UPDATE SET id=excluded.id,sha256=excluded.sha256,size_bytes=excluded.size_bytes`, file, id, hash, len(body))
		}
		out["artifact_id"] = file
		out["sha256"] = hash
	case strings.HasSuffix(action, "/validate"):
		tag, err := tx.Exec(ctx, "UPDATE releases SET state='validating' WHERE id=$1 AND state='draft' AND EXISTS(SELECT FROM artifacts WHERE release_id=$1)", id)
		if err != nil || tag.RowsAffected() != 1 {
			fail(w, 409)
			return
		}
		var job string
		e = tx.QueryRow(ctx, "INSERT INTO jobs(release_id) VALUES($1) RETURNING id", id).Scan(&job)
		status = 202
		out["job_id"] = job
		w.Header().Set("Location", "/api/v1/staff/jobs/"+job)
	case strings.HasSuffix(action, "/promotions"):
		if !validID(in.Release) || in.Operation != "promote" {
			fail(w, 422)
			return
		}
		if r.Header.Get("If-Match") == "" {
			fail(w, 428)
			return
		}
		var revision int
		if tx.QueryRow(ctx, "SELECT revision FROM channels WHERE id=$1 FOR UPDATE", id).Scan(&revision) != nil {
			fail(w, 404)
			return
		}
		if fmt.Sprintf("\"%d\"", revision) != r.Header.Get("If-Match") {
			fail(w, 412)
			return
		}
		tag, err := tx.Exec(ctx, `UPDATE channels c SET release_id=r.id,revision=revision+1 FROM releases r WHERE c.id=$1 AND c.target=r.target AND r.id=$2 AND r.state='ready'`, id, in.Release)
		if err != nil || tag.RowsAffected() != 1 {
			fail(w, 409)
			return
		}
		out["release_id"] = in.Release
		id = in.Release
	case strings.HasSuffix(action, "/withdraw"):
		if strings.TrimSpace(in.Reason) == "" {
			fail(w, 422)
			return
		}
		if _, e = tx.Exec(ctx, "SELECT id FROM channels ORDER BY id FOR UPDATE"); e != nil {
			fail(w, 503)
			return
		}
		tag, err := tx.Exec(ctx, "UPDATE releases SET state='withdrawn' WHERE id=$1 AND state='ready'", id)
		if err != nil || tag.RowsAffected() != 1 {
			fail(w, 409)
			return
		}
		_, e = tx.Exec(ctx, "UPDATE channels SET release_id=NULL,revision=revision+1 WHERE release_id=$1", id)
		out["state"] = "withdrawn"
		status = 200
	}
	result, _ = json.Marshal(data{"data": out})
	if e == nil {
		_, e = tx.Exec(ctx, "INSERT INTO audit_events(actor,action,target,request_id,reason) VALUES($1,$2,$3,$4,$5)", actor, action, id, w.Header().Get("X-Request-ID"), in.Reason)
	}
	if e == nil {
		_, e = tx.Exec(ctx, "INSERT INTO request_results VALUES($1,$2,$3,$4,$5,$6)", actor, r.URL.Path, key, digest, status, result)
	}
	if e == nil {
		e = tx.Commit(ctx)
	}
	if e != nil {
		var pg *pgconn.PgError
		if errors.As(e, &pg) && pg.Code == "23505" {
			fail(w, 409)
			return
		}
		log.Printf("request %s failed: %T", w.Header().Get("X-Request-ID"), e)
		fail(w, 503)
		return
	}
	reply(w, status, json.RawMessage(result))
}

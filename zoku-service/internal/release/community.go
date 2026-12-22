package release

import (
	"bytes"
	"context"
	"crypto/ed25519"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/url"
	"os"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"
)

func (s *Service) status(w http.ResponseWriter, r *http.Request) {
	var msg string
	if s.DB.QueryRow(r.Context(), "SELECT maintenance_message FROM operations").Scan(&msg) != nil {
		fail(w, 503)
		return
	}
	state := "unknown"
	if msg != "" {
		state = "maintenance"
	} else if addr := os.Getenv("GAME_STATUS_ADDR"); addr != "" {
		state = "offline"
		if c, e := net.DialTimeout("tcp", addr, time.Second); e == nil {
			c.Close()
			state = "online"
		}
	}
	reply(w, 200, data{"data": data{"status": state, "maintenance_message": msg}})
}

func (s *Service) changelogs(w http.ResponseWriter, r *http.Request) {
	kind := r.URL.Query().Get("kind")
	channel := r.URL.Query().Get("channel")
	if (kind != "" && kind != "launcher" && kind != "modpack") || (channel != "" && channel != "stable") {
		fail(w, 400)
		return
	}
	if id := r.PathValue("id"); id != "" {
		if !validID(id) {
			fail(w, 404)
			return
		}
		var item json.RawMessage
		if e := s.DB.QueryRow(r.Context(), "SELECT row_to_json(n) FROM public_notes n WHERE release_id=$1", id).Scan(&item); e != nil {
			dbFail(w, e)
			return
		}
		reply(w, 200, data{"data": item})
		return
	}
	var items json.RawMessage
	if e := s.DB.QueryRow(r.Context(), "SELECT coalesce(json_agg(n ORDER BY published_at DESC),'[]') FROM public_notes n WHERE $1='' OR kind=$1", kind).Scan(&items); e != nil {
		dbFail(w, e)
		return
	}
	reply(w, 200, data{"data": items, "next_cursor": nil})
}

func (s *Service) operations(w http.ResponseWriter, r *http.Request) {
	ctx := r.Context()
	var p principal
	var status int
	if auth := r.Header.Get("Authorization"); auth != "" {
		p, status = s.bearer(ctx, auth)
	} else {
		app, ok := siteFor(r)
		if !ok || !app.panel {
			fail(w, 403)
			return
		}
		p, status = s.browser(r, app)
	}
	if status != 0 {
		fail(w, status)
		return
	}
	if !p.canPanel() || (!p.has("operator") && !p.has("release")) {
		fail(w, 403)
		return
	}
	if r.Method != "POST" {
		var state json.RawMessage
		e := s.DB.QueryRow(ctx, `SELECT json_build_object('revision',revision,'maintenance',maintenance_message,
 'releases',CASE WHEN $1 THEN (SELECT coalesce(json_agg(x),'[]') FROM (SELECT c.*,h.last_published,n.summary,n.body FROM catalog c LEFT JOIN publication_history h ON h.release_id=c.id LEFT JOIN release_notes n ON n.release_id=c.id ORDER BY stable DESC,kind,version DESC) x) END,
 'jobs',CASE WHEN $1 THEN (SELECT coalesce(json_agg(j),'[]') FROM (SELECT id,state,release_id,created_at FROM jobs ORDER BY created_at DESC LIMIT 20) j) END,
 'grants',CASE WHEN $2 THEN (SELECT coalesce(json_agg(g),'[]') FROM (SELECT id,account_id,ends_at FROM support_grants WHERE revoked_at IS NULL AND (ends_at IS NULL OR ends_at>now()) ORDER BY starts_at DESC) g) END,
 'notifications',(SELECT coalesce(json_agg(x),'[]') FROM (SELECT id,message,attempts,sent_at,due FROM notifications ORDER BY id DESC LIMIT 15)x),
 'pending',(SELECT count(*) FROM notifications WHERE sent_at IS NULL)) FROM operations`, p.has("release"), p.has("admin")).Scan(&state)
		if e != nil {
			dbFail(w, e)
			return
		}
		reply(w, 200, data{"data": state})
		return
	}
	var in struct{ Action, ID, Reason, Summary, Body, Plan, Evidence string }
	body, e := io.ReadAll(http.MaxBytesReader(w, r.Body, 16384))
	key := r.Header.Get("Idempotency-Key")
	match := r.Header.Get("If-Match")
	if e != nil || json.Unmarshal(body, &in) != nil || !validID(key) || strings.TrimSpace(in.Reason) == "" {
		fail(w, 422)
		return
	}
	if match == "" {
		fail(w, 428)
		return
	}
	role, ok := map[string]string{"promote": "release", "rollback": "release", "notes": "release", "grant": "admin", "revoke": "admin", "maintenance": "operator", "sync": "operator", "retry": "operator"}[in.Action]
	if len([]rune(in.Reason)) > 240 || len([]rune(in.Summary)) > 160 || len([]rune(in.Body)) > 3000 || (in.Action == "maintenance" && len([]rune(in.Body)) > 240) {
		fail(w, 422)
		return
	}
	if !ok || !p.has(role) {
		fail(w, 403)
		return
	}
	if role != "operator" && !validID(in.ID) {
		fail(w, 422)
		return
	}
	if in.Action == "sync" {
		in.Body = ""
	}
	if role == "operator" {
		in.ID = "kazoku"
	}
	tx, e := s.DB.Begin(ctx)
	if e != nil {
		fail(w, 503)
		return
	}
	defer tx.Rollback(ctx)
	var rev int64
	if tx.QueryRow(ctx, "SELECT revision FROM operations FOR UPDATE").Scan(&rev) != nil {
		fail(w, 503)
		return
	}
	hash := fmt.Sprintf("%x", digest(match+string(body)))
	var old string
	e = tx.QueryRow(ctx, "SELECT digest FROM request_results WHERE actor=$1 AND route=$2 AND key=$3", p.ID, r.URL.Path, key).Scan(&old)
	if e == nil {
		if old != hash {
			fail(w, 409)
			return
		}
		w.WriteHeader(204)
		return
	}
	if !errors.Is(e, pgx.ErrNoRows) {
		fail(w, 503)
		return
	}
	if match != etag(rev) {
		fail(w, 412)
		return
	}
	var affected int64
	exec := func(q string, args ...any) {
		if e != nil {
			return
		}
		tag, err := tx.Exec(ctx, q, args...)
		e = err
		affected = tag.RowsAffected()
	}
	e = nil
	switch in.Action {
	case "grant":
		if in.Plan != "monthly" && in.Plan != "lifetime" {
			fail(w, 422)
			return
		}
		exec(`INSERT INTO support_grants(account_id,ends_at,granted_by,reason)
 SELECT id,CASE WHEN $2='monthly' THEN greatest(now(),(SELECT max(ends_at) FROM support_grants WHERE account_id=a.id AND revoked_at IS NULL))+interval '1 month' END,$3,$4 FROM accounts a WHERE id=$1 AND active AND issuer=$5 AND NOT EXISTS(SELECT FROM support_grants WHERE account_id=a.id AND revoked_at IS NULL AND ends_at IS NULL)`, in.ID, in.Plan, p.ID, in.Reason, p.Issuer)
	case "revoke":
		exec("UPDATE support_grants SET revoked_at=now() WHERE account_id=$1 AND revoked_at IS NULL AND (ends_at IS NULL OR ends_at>now()) AND EXISTS(SELECT FROM accounts WHERE id=$1 AND issuer=$2)", in.ID, p.Issuer)
	case "maintenance":
		exec("UPDATE operations SET maintenance_message=$1", strings.TrimSpace(in.Body))
	case "sync":
		exec("UPDATE server_access SET revision=revision+1")
	case "retry":
		exec("UPDATE notifications SET due=now(),attempts=0 WHERE sent_at IS NULL AND attempts>=6")
	case "notes":
		if strings.TrimSpace(in.Summary) == "" || strings.TrimSpace(in.Body) == "" {
			fail(w, 422)
			return
		}
		exec(`INSERT INTO release_notes SELECT id,$2,$3,CASE WHEN stable THEN now() END FROM catalog WHERE id=$1 AND state!='withdrawn'
 ON CONFLICT(release_id) DO UPDATE SET summary=excluded.summary,body=excluded.body,published_at=coalesce(excluded.published_at,release_notes.published_at)`, in.ID, in.Summary, in.Body)
	case "promote", "rollback":
		var prior bool
		if tx.QueryRow(ctx, "SELECT EXISTS(SELECT FROM publication_history WHERE release_id=$1)", in.ID).Scan(&prior) != nil || prior != (in.Action == "rollback") {
			fail(w, 409)
			return
		}
		var kind, target string
		if err := tx.QueryRow(ctx, "SELECT kind,target FROM catalog WHERE id=$1 AND state='ready' AND NOT stable AND EXISTS(SELECT FROM release_notes WHERE release_id=$1)", in.ID).Scan(&kind, &target); err != nil {
			fail(w, 409)
			return
		}
		if kind == "modpack" {
			if strings.TrimSpace(in.Evidence) == "" {
				fail(w, 422)
				return
			}
			in.Reason += " · " + in.Evidence
			var payload, sig []byte
			if tx.QueryRow(ctx, "SELECT payload,signature FROM packs WHERE id=$1", in.ID).Scan(&payload, &sig) != nil || !ed25519.Verify(s.key, payload, sig) {
				fail(w, 409)
				return
			}
			exec("UPDATE packs SET stable=false WHERE stable")
			exec("UPDATE packs SET stable=true WHERE id=$1", in.ID)
		} else {
			exec("UPDATE channels SET release_id=$1,revision=revision+1 WHERE target=$2 AND EXISTS(SELECT FROM releases WHERE id=$1 AND state='ready')", in.ID, target)
		}
	}
	if e != nil {
		dbFail(w, e)
		return
	}
	if affected == 0 {
		fail(w, 409)
		return
	}
	exec("UPDATE operations SET revision=revision+1")
	exec("INSERT INTO audit_events(actor,action,target,request_id,reason) VALUES($1,$2,$3,$4,$5)", p.ID, "operations."+in.Action, in.ID, w.Header().Get("X-Request-ID"), in.Reason)
	if in.Action == "maintenance" || in.Action == "sync" {
		exec("INSERT INTO notifications(message) VALUES($1)", "Kazoku · "+in.Action+" "+in.Body)
	}
	exec("INSERT INTO request_results VALUES($1,$2,$3,$4,204,'{}')", p.ID, r.URL.Path, key, hash)
	if e != nil || tx.Commit(ctx) != nil {
		fail(w, 503)
		return
	}
	w.WriteHeader(204)
}

func (s *Service) Notify(ctx context.Context) {
	endpoint := os.Getenv("DISCORD_WEBHOOK")
	u, e := url.Parse(endpoint)
	if e != nil || u.Scheme != "https" || u.Host != "discord.com" || !strings.HasPrefix(u.Path, "/api/webhooks/") {
		return
	}
	var id int64
	var msg string
	e = s.DB.QueryRow(ctx, `UPDATE notifications SET attempts=attempts+1,due=now()+interval '30 seconds'*(1<<attempts)
 WHERE id=(SELECT id FROM notifications WHERE sent_at IS NULL AND attempts<6 AND due<=now() ORDER BY id FOR UPDATE SKIP LOCKED LIMIT 1) RETURNING id,message`).Scan(&id, &msg)
	if e != nil {
		return
	}
	payload, _ := json.Marshal(data{"content": msg, "allowed_mentions": data{"parse": []string{}}})
	req, e := http.NewRequestWithContext(ctx, "POST", endpoint, bytes.NewReader(payload))
	if e != nil {
		return
	}
	req.Header.Set("Content-Type", "application/json")
	client := http.Client{Timeout: 8 * time.Second, CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse }}
	res, e := client.Do(req)
	if e != nil {
		return
	}
	defer res.Body.Close()
	if res.StatusCode/100 == 2 {
		s.DB.Exec(ctx, "UPDATE notifications SET sent_at=now() WHERE id=$1", id)
	}
}

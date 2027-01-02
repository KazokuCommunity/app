package release

import (
	"cmp"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"os"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"
)

func (s *Service) status(w http.ResponseWriter, r *http.Request) {
	var msg, joinAddress, invite string
	if s.DB.QueryRow(r.Context(), "SELECT maintenance_message,game_status_addr,discord_invite FROM operations").Scan(&msg, &joinAddress, &invite) != nil {
		fail(w, 503)
		return
	}
	// Isian Panel didahulukan; variabel lingkungan hanya cadangan.
	addr := cmp.Or(joinAddress, os.Getenv("GAME_STATUS_ADDR"))
	invite = cmp.Or(invite, discordInvite(os.Getenv("DISCORD_INVITE")))
	state := "unknown"
	var players *gamePlayers
	if msg != "" {
		state = "maintenance"
	} else if addr != "" {
		state = "offline"
		var open bool
		if players, open = pingGame(addr, 2*time.Second); open {
			state = "online"
		}
	}
	reply(w, 200, data{"data": data{
		"status":              state,
		"maintenance_message": msg,
		"players":             players,
		"discord_invite":      invite,
		"join_address":        joinAddress,
	}})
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

// validNotes: ringkasan satu baris dan catatan rilis yang tampil di launcher dan website.
func validNotes(summary, body string) bool {
	return summary != "" && body != "" && len([]rune(summary)) <= 160 && len([]rune(body)) <= 3000
}

func (s *Service) operations(w http.ResponseWriter, r *http.Request) {
	ctx := r.Context()
	p, ok := s.staffRequest(w, r)
	if !ok {
		return
	}
	if r.Method != "POST" {
		var endpoint, bucket, region string
		if s.s3 != nil {
			endpoint, bucket, region = s.s3.endpoint, s.s3.bucket, s.s3.region
		}
		var state json.RawMessage
		e := s.DB.QueryRow(ctx, `SELECT json_build_object('revision',revision,'maintenance',maintenance_message,'gameAddress',game_status_addr,'discordInvite',discord_invite,
 's3Available',$1::boolean AND s3_uploads_enabled,'s3',json_build_object('configured',$1::boolean,'enabled',s3_uploads_enabled,'endpoint',$2::text,'bucket',$3::text,'region',$4::text),
 'releases',(SELECT coalesce(json_agg(x),'[]') FROM (SELECT c.*,h.last_published,n.summary,n.body FROM catalog c LEFT JOIN publication_history h ON h.release_id=c.id LEFT JOIN release_notes n ON n.release_id=c.id ORDER BY stable DESC,kind,version DESC) x),
 'jobs',(SELECT coalesce(json_agg(j),'[]') FROM (SELECT id,state,release_id,created_at FROM jobs ORDER BY created_at DESC LIMIT 20) j),
 'grants',(SELECT coalesce(json_agg(g),'[]') FROM (SELECT id,account_id,ends_at FROM support_grants WHERE revoked_at IS NULL AND (ends_at IS NULL OR ends_at>now()) ORDER BY starts_at DESC) g)) FROM operations`, s.s3 != nil, endpoint, bucket, region).Scan(&state)
		if e != nil {
			dbFail(w, e)
			return
		}
		reply(w, 200, data{"data": state})
		return
	}
	var in struct {
		Action, ID, Reason, Summary, Body, Evidence, Address, Discord string
		Enabled                                                       *bool
	}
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
	serverAction, ok := map[string]bool{"promote": false, "rollback": false, "notes": false, "revoke": false, "maintenance": true, "connections": true, "s3_uploads": true}[in.Action]
	if len([]rune(in.Reason)) > 240 || len([]rune(in.Summary)) > 160 || len([]rune(in.Body)) > 3000 || (in.Action == "maintenance" && len([]rune(in.Body)) > 240) {
		fail(w, 422)
		return
	}
	if !ok {
		fail(w, 403)
		return
	}
	if in.Action == "s3_uploads" && (in.Enabled == nil || s.s3 == nil) {
		fail(w, 422)
		return
	}
	if in.Action == "connections" {
		var valid bool
		in.Address, valid = gameAddress(in.Address)
		given := strings.TrimSpace(in.Discord)
		in.Discord = discordInvite(given)
		if !valid || (given != "" && in.Discord == "") {
			fail(w, 422)
			return
		}
	}
	if !serverAction && !validID(in.ID) {
		fail(w, 422)
		return
	}
	if serverAction {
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
	case "revoke":
		exec("UPDATE support_grants SET revoked_at=now() WHERE account_id=$1 AND revoked_at IS NULL AND (ends_at IS NULL OR ends_at>now()) AND EXISTS(SELECT FROM accounts WHERE id=$1 AND issuer=$2)", in.ID, p.Issuer)
	case "maintenance":
		exec("UPDATE operations SET maintenance_message=$1", strings.TrimSpace(in.Body))
	case "connections":
		exec("UPDATE operations SET game_status_addr=$1,discord_invite=$2", in.Address, in.Discord)
	case "s3_uploads":
		exec("UPDATE operations SET s3_uploads_enabled=$1", *in.Enabled)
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
			var exists bool
			if tx.QueryRow(ctx, "SELECT EXISTS(SELECT FROM packs WHERE id=$1)", in.ID).Scan(&exists) != nil || !exists {
				fail(w, 409)
				return
			}
			exec("UPDATE packs SET stable=false WHERE stable AND variant=$1", target)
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
	exec("INSERT INTO request_results VALUES($1,$2,$3,$4,204,'{}')", p.ID, r.URL.Path, key, hash)
	if e != nil || tx.Commit(ctx) != nil {
		fail(w, 503)
		return
	}
	w.WriteHeader(204)
}

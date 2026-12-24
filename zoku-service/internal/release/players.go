package release

import (
	"crypto/rand"
	"crypto/subtle"
	"encoding/json"
	"errors"
	"net/http"
	"regexp"
	"strings"
	"time"
	"unicode/utf8"

	"github.com/google/uuid"
	"github.com/jackc/pgx/v5"
)

var playerName = regexp.MustCompile(`^[A-Za-z0-9_]{3,16}$`)

// Mod menyinkron tiap 30 detik; lebih lama dari ini server dianggap terputus.
const gameSilence = "interval '2 minutes'"

// staffRequest menerima sesi browser Panel atau token CLI milik admin.
func (s *Service) staffRequest(w http.ResponseWriter, r *http.Request) (principal, bool) {
	var p principal
	var status int
	if auth := r.Header.Get("Authorization"); auth != "" {
		p, status = s.bearer(r.Context(), auth)
	} else {
		app, ok := siteFor(r)
		if !ok || !app.panel {
			fail(w, 403)
			return p, false
		}
		p, status = s.browser(r, app)
	}
	if status == 0 && !p.canPanel() {
		status = 403
	}
	if status != 0 {
		fail(w, status)
		return p, false
	}
	return p, true
}

type syncedPlayer struct {
	Name      string `json:"name"`
	UUID      string `json:"uuid"`
	Online    bool   `json:"online"`
	Temporary bool   `json:"temporary"`
	Devices   int    `json:"devices"`
	First     int64  `json:"first_seen"`
	Last      int64  `json:"last_seen"`
}

// gameSync dipanggil mod zokuLoginSystem: menerima daftar pemain dan
// mengembalikan password sementara yang belum dipasang.
func (s *Service) gameSync(w http.ResponseWriter, r *http.Request) {
	ctx := r.Context()
	token, ok := strings.CutPrefix(r.Header.Get("Authorization"), "Bearer ")
	var want []byte
	if err := s.DB.QueryRow(ctx, "SELECT token_digest FROM game_link").Scan(&want); err != nil {
		dbFail(w, err)
		return
	}
	if !ok || len(want) == 0 || subtle.ConstantTimeCompare(digest(token), want) != 1 {
		fail(w, 401)
		return
	}
	var in struct {
		Players []syncedPlayer `json:"players"`
		Applied []string       `json:"applied"`
	}
	if json.NewDecoder(http.MaxBytesReader(w, r.Body, 8<<20)).Decode(&in) != nil || len(in.Applied) > 1000 {
		fail(w, 400)
		return
	}
	seen := map[string]bool{}
	rows := make([][]any, 0, len(in.Players))
	for _, p := range in.Players {
		key := strings.ToLower(p.Name)
		if !playerName.MatchString(p.Name) || seen[key] || len(p.UUID) > 36 || p.Devices < 0 || p.Devices > 1000 || p.First < 0 || p.Last < 0 {
			fail(w, 422)
			return
		}
		seen[key] = true
		rows = append(rows, []any{p.Name, p.UUID, p.Online, p.Temporary, p.Devices, time.Unix(p.First, 0), time.Unix(p.Last, 0)})
	}
	for _, id := range in.Applied {
		if !validID(id) {
			fail(w, 422)
			return
		}
	}
	var resets json.RawMessage
	err := pgx.BeginFunc(ctx, s.DB, func(tx pgx.Tx) error {
		if _, err := tx.Exec(ctx, "UPDATE game_link SET last_sync=now()"); err != nil {
			return err
		}
		if _, err := tx.Exec(ctx, "DELETE FROM game_players"); err != nil {
			return err
		}
		columns := []string{"name", "uuid", "online", "temporary", "devices", "first_seen", "last_seen"}
		if _, err := tx.CopyFrom(ctx, pgx.Identifier{"game_players"}, columns, pgx.CopyFromRows(rows)); err != nil {
			return err
		}
		if _, err := tx.Exec(ctx, "DELETE FROM game_password_resets WHERE id=ANY($1::uuid[])", in.Applied); err != nil {
			return err
		}
		return tx.QueryRow(ctx, `SELECT coalesce(json_agg(json_build_object('id',id,'player',player,
 'salt',encode(salt,'base64'),'hash',encode(hash,'base64')) ORDER BY created_at),'[]') FROM game_password_resets`).Scan(&resets)
	})
	if err != nil {
		dbFail(w, err)
		return
	}
	reply(w, 200, data{"data": data{"resets": resets}})
}

func (s *Service) players(w http.ResponseWriter, r *http.Request) {
	if _, ok := s.staffRequest(w, r); !ok {
		return
	}
	query := strings.TrimSpace(r.URL.Query().Get("q"))
	if len(query) > 64 {
		fail(w, 400)
		return
	}
	var result json.RawMessage
	err := s.DB.QueryRow(r.Context(), `WITH link AS (
 SELECT token_digest IS NOT NULL AS ready,last_sync,coalesce(last_sync>now()-`+gameSilence+`,false) AS connected FROM game_link
), listed AS (
 SELECT p.name,p.uuid,p.online AND link.connected AS online,p.temporary,p.devices,p.first_seen,p.last_seen,
  EXISTS(SELECT FROM game_password_resets r WHERE r.player=p.name) AS reset_pending
 FROM game_players p,link WHERE $1='' OR strpos(lower(p.name),lower($1))>0 ORDER BY 3 DESC,p.last_seen DESC,p.name LIMIT 200
) SELECT json_build_object('token_ready',ready,'last_sync',last_sync,'connected',connected,
 'total',(SELECT count(*) FROM game_players),
 'players',(SELECT coalesce(json_agg(listed),'[]') FROM listed)) FROM link`, query).Scan(&result)
	if err != nil {
		dbFail(w, err)
		return
	}
	reply(w, 200, data{"data": result})
}

func readReason(w http.ResponseWriter, r *http.Request, into any, reason *string) bool {
	if json.NewDecoder(http.MaxBytesReader(w, r.Body, 4096)).Decode(into) != nil {
		fail(w, 400)
		return false
	}
	*reason = strings.TrimSpace(*reason)
	if *reason == "" || utf8.RuneCountInString(*reason) > 240 {
		fail(w, 422)
		return false
	}
	return true
}

// resetPlayer menyimpan hash password sementara sampai server Minecraft menjemputnya.
func (s *Service) resetPlayer(w http.ResponseWriter, r *http.Request) {
	p, ok := s.staffRequest(w, r)
	if !ok {
		return
	}
	var in struct{ Password, Reason string }
	if !readReason(w, r, &in, &in.Reason) {
		return
	}
	name := r.PathValue("name")
	if !validAccountPassword(in.Password) {
		fail(w, 422)
		return
	}
	ctx := r.Context()
	salt := make([]byte, 16)
	rand.Read(salt)
	hash := passwordHash(in.Password, salt)
	err := pgx.BeginFunc(ctx, s.DB, func(tx pgx.Tx) error {
		// Hanya pemain yang dikenal; penulisan nama harus sama persis.
		tag, err := tx.Exec(ctx, `INSERT INTO game_password_resets(id,player,salt,hash)
 SELECT $1,name,$3,$4 FROM game_players WHERE name=$2
 ON CONFLICT(player) DO UPDATE SET id=excluded.id,salt=excluded.salt,hash=excluded.hash,created_at=now()`, uuid.NewString(), name, salt, hash)
		if err == nil && tag.RowsAffected() == 0 {
			err = pgx.ErrNoRows
		}
		if err == nil {
			_, err = tx.Exec(ctx, "INSERT INTO audit_events(actor,action,target,request_id,reason) VALUES($1,'player.password_reset',$2,$3,$4)", p.ID, name, w.Header().Get("X-Request-ID"), in.Reason)
		}
		return err
	})
	if err != nil {
		dbFail(w, err)
		return
	}
	reply(w, 202, data{"data": data{"player": name}})
}

// newGameToken mengganti token server Minecraft; nilainya hanya ditampilkan sekali.
func (s *Service) newGameToken(w http.ResponseWriter, r *http.Request) {
	p, ok := s.staffRequest(w, r)
	if !ok {
		return
	}
	var in struct{ Reason string }
	if !readReason(w, r, &in, &in.Reason) {
		return
	}
	ctx := r.Context()
	token := random()
	err := pgx.BeginFunc(ctx, s.DB, func(tx pgx.Tx) error {
		_, err := tx.Exec(ctx, "UPDATE game_link SET token_digest=$1,token_created_at=now(),last_sync=NULL", digest(token))
		_, auditErr := tx.Exec(ctx, "INSERT INTO audit_events(actor,action,target,request_id,reason) VALUES($1,'game.token_created','kazoku',$2,$3)", p.ID, w.Header().Get("X-Request-ID"), in.Reason)
		return errors.Join(err, auditErr)
	})
	if err != nil {
		dbFail(w, err)
		return
	}
	reply(w, 201, data{"data": data{"token": token}})
}

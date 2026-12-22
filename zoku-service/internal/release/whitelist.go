package release

import (
	"context"
	"crypto/md5"
	"crypto/sha256"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"time"

	"github.com/google/uuid"
	"github.com/jackc/pgx/v5/pgxpool"
)

// Matches Java UUID.nameUUIDFromBytes for an offline-mode server.
func offlineID(name string) string {
	id := uuid.UUID(md5.Sum([]byte("OfflinePlayer:" + name)))
	id[6] = id[6]&15 | 48
	id[8] = id[8]&63 | 128
	return id.String()
}

type accessEntry struct {
	Name string `json:"name"`
	UUID string `json:"uuid"`
}

func snapshot(ctx context.Context, db *pgxpool.Pool) (int64, []accessEntry, error) {
	var rev int64
	var names []string
	e := db.QueryRow(ctx, `SELECT revision,ARRAY(SELECT name FROM members m JOIN whitelist w ON w.member_id=m.id WHERE m.status='active' ORDER BY name) FROM server_access WHERE server_id='kazoku'`).Scan(&rev, &names)
	entries := make([]accessEntry, 0, len(names))
	for _, name := range names {
		entries = append(entries, accessEntry{name, offlineID(name)})
	}
	return rev, entries, e
}

func writeAccess(dir string, entries []accessEntry) error {
	marker, e := os.ReadFile(filepath.Join(dir, ".kazoku-managed"))
	if e != nil || string(marker) != "kazoku-offline-v1\n" {
		return errors.New("direktori belum diaktifkan untuk whitelist Kazoku")
	}
	f, e := os.CreateTemp(dir, ".access-*")
	if e != nil {
		return e
	}
	defer os.Remove(f.Name())
	e = json.NewEncoder(f).Encode(entries)
	if e == nil {
		e = f.Sync()
	}
	if err := f.Close(); e == nil {
		e = err
	}
	if e != nil {
		return e
	}
	return os.Rename(f.Name(), filepath.Join(dir, "whitelist.json"))
}

// Same-host lab adapter. Only the Go process has database credentials.
func Sync(ctx context.Context, dir string) error {
	if Required("ZOKU_ENV") != "local" {
		return errors.New("adapter hanya untuk lab")
	}
	db, e := pgxpool.New(ctx, Required("DATABASE_URL"))
	if e != nil {
		return e
	}
	defer db.Close()
	last := int64(-1)
	var lastWrite time.Time
	var expected string
	var acknowledged bool
	for ctx.Err() == nil {
		rev, entries, e := snapshot(ctx, db)
		if e != nil {
			return e
		}
		if rev != last || time.Since(lastWrite) > 10*time.Second {

			if e = writeAccess(dir, entries); e != nil {
				return e
			}
			lastWrite = time.Now()
			if rev != last {
				if e = os.Remove(filepath.Join(dir, ".kazoku-applied")); e != nil && !os.IsNotExist(e) {
					return e
				}
				payload, _ := json.Marshal(entries)
				expected = fmt.Sprintf("%x", sha256.Sum256(append(payload, '\n')))
				acknowledged = false
				fmt.Printf("whitelist revisi %d, %d nama ditulis\n", rev, len(entries))
				last = rev
			}
		}
		if !acknowledged {
			ack, err := os.ReadFile(filepath.Join(dir, ".kazoku-applied"))
			if err == nil && string(ack) == expected {
				_, e = db.Exec(ctx, `INSERT INTO audit_events(actor,action,target,request_id,reason)
 SELECT 'adapter','whitelist.applied','kazoku',gen_random_uuid()::text,$1 WHERE NOT EXISTS(SELECT 1 FROM audit_events WHERE action='whitelist.applied' AND target='kazoku' AND reason=$1)`, fmt.Sprint(rev))
				if e != nil {
					return e
				}
				acknowledged = true
			}
		}
		select {
		case <-ctx.Done():
			return nil
		case <-time.After(2 * time.Second):
		}
	}
	return nil
}

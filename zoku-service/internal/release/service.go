package release

import (
	"context"
	"crypto/ed25519"
	"crypto/sha256"

	"encoding/base64"
	"encoding/hex"
	"errors"
	"fmt"
	"github.com/jackc/pgx/v5/pgxpool"
	"github.com/minio/minio-go/v7"
	"github.com/minio/minio-go/v7/pkg/credentials"
	"io"
	"net/url"
	"os"
	"path/filepath"

	"time"
)

const Bucket = "kazoku-dev"

type Service struct {
	DB                *pgxpool.Pool
	store             *minio.Client
	files             *os.Root
	bucket            string
	key               ed25519.PublicKey
	localToken        string
	accountMail       sendAccountMail
	requireLoginEmail bool
}

func Required(name string) string {
	v := os.Getenv(name)
	if v == "" {
		panic("konfigurasi wajib: " + name)
	}
	return v
}
func Open(ctx context.Context) (*Service, error) {
	mode := Required("ZOKU_ENV")
	bucket := Bucket
	if mode != "local" {
		if mode != "staging" || os.Getenv("ZOKU_LAB_TOKEN") != "" {
			return nil, errors.New("mode lingkungan ditolak")
		}
		for _, name := range []string{"WEB_ORIGIN", "PANEL_ORIGIN"} {
			u, e := url.Parse(Required(name))
			if e != nil || u.Scheme != "https" || u.Host == "" || u.User != nil {
				return nil, fmt.Errorf("HTTPS wajib untuk %s", name)
			}
		}
		if Required("WEB_ORIGIN") == Required("PANEL_ORIGIN") {
			return nil, errors.New("host panel harus terpisah")
		}
	}
	storageDir := os.Getenv("ZOKU_STORAGE_DIR")
	if storageDir == "" && mode != "local" {
		bucket = Required("ZOKU_BUCKET")
		if bucket == Bucket {
			return nil, errors.New("gunakan bucket staging")
		}
	}
	db, err := pgxpool.New(ctx, Required("DATABASE_URL"))
	if err != nil {
		return nil, err
	}
	s := &Service{bucket: bucket, DB: db}
	ready := false
	defer func() {
		if !ready {
			s.Close()
		}
	}()
	if err = db.Ping(ctx); err != nil {
		return nil, err
	}
	if storageDir != "" {
		if !filepath.IsAbs(storageDir) {
			return nil, errors.New("ZOKU_STORAGE_DIR harus berupa path absolut")
		}
		s.files, err = os.OpenRoot(storageDir)
		if err != nil {
			return nil, fmt.Errorf("buka penyimpanan disk: %w", err)
		}
	} else {
		s.store, err = minio.New(Required("S3_ENDPOINT"), &minio.Options{Secure: mode != "local", Creds: credentials.NewStaticV4(Required("S3_ACCESS_KEY"), Required("S3_SECRET_KEY"), ""), Region: "us-east-1", BucketLookup: minio.BucketLookupPath})
		if err != nil {
			return nil, err
		}
		present, err := s.store.BucketExists(ctx, bucket)
		if err != nil {
			return nil, err
		}
		if !present {
			if mode != "local" {
				return nil, errors.New("bucket belum tersedia")
			}
			if err = s.store.MakeBucket(ctx, bucket, minio.MakeBucketOptions{}); err != nil {
				return nil, err
			}
		}
	}
	key, err := base64.StdEncoding.DecodeString(Required("RELEASE_PUBLIC_KEY"))
	if err != nil || len(key) != 32 {
		return nil, errors.New("kunci publik tidak valid")
	}
	accountMail, err := loadAccountMail()
	if err != nil {
		return nil, err
	}
	s.key, s.accountMail = key, accountMail
	s.requireLoginEmail = mode != "local"
	if os.Getenv("ZOKU_LAB_TOKEN") != "" {
		s.localToken = os.Getenv("ZOKU_LAB_TOKEN")
		if len(s.localToken) < 40 {
			return nil, errors.New("token lab terlalu pendek")
		}
	}
	ready = true
	return s, nil
}

func (s *Service) Close() {
	if s.files != nil {
		_ = s.files.Close()
	}
	s.DB.Close()
}
func NewAccountOperator(db *pgxpool.Pool, mode, labToken string) *Service {
	s := &Service{DB: db}
	if mode == "local" && len(labToken) >= 40 {
		s.localToken = labToken
	}
	return s
}
func (s *Service) Bootstrap(ctx context.Context, sub string) error {
	issuer := localIssuer
	if sub == "--lab" {
		if s.localToken == "" {
			return errors.New("mode lab belum aktif")
		}
		issuer, sub = "local-lab", "operator"
	}
	tx, e := s.DB.Begin(ctx)
	if e != nil {
		return e
	}
	defer tx.Rollback(ctx)
	if _, e = tx.Exec(ctx, "LOCK TABLE account_roles IN EXCLUSIVE MODE"); e != nil {
		return e
	}
	var id string
	if issuer != "local-lab" {
		var verified bool
		if e = tx.QueryRow(ctx, "SELECT EXISTS(SELECT 1 FROM accounts WHERE issuer=$1 AND subject=$2 AND active)", issuer, sub).Scan(&verified); e != nil {
			return e
		}
		if !verified {
			return errors.New("daftarkan ZokuAccount melalui website dahulu")
		}
	}
	e = tx.QueryRow(ctx, "INSERT INTO accounts(issuer,subject) SELECT $1,$2 WHERE NOT EXISTS(SELECT 1 FROM account_roles r JOIN accounts a ON a.id=r.account_id WHERE issuer=$1 AND role='admin') ON CONFLICT(issuer,subject) DO UPDATE SET subject=excluded.subject WHERE accounts.active RETURNING id", issuer, sub).Scan(&id)
	if e != nil {
		return fmt.Errorf("bootstrap ditolak: %w", e)
	}
	if _, e = tx.Exec(ctx, "INSERT INTO account_roles VALUES($1,'admin')", id); e != nil {
		return e
	}
	if _, e = tx.Exec(ctx, "INSERT INTO audit_events(actor,action,target,request_id) VALUES('operator','bootstrap',$1,gen_random_uuid()::text)", id); e != nil {
		return e
	}
	return tx.Commit(ctx)
}
func Message(target, version, digest string) []byte {
	return []byte("kazoku-local-v1\n" + target + "\n" + version + "\n" + digest)
}
func (s *Service) Work(ctx context.Context) error {
	var job, id, file, target, version, digest string
	var signature []byte
	var size int64
	var attempt int
	err := s.DB.QueryRow(ctx, `UPDATE jobs j SET state='running',attempts=attempts+1,lease_until=now()+interval '2 minutes'
 FROM releases r JOIN artifacts a ON r.id=a.release_id WHERE j.release_id=r.id AND j.id=(
 SELECT id FROM jobs WHERE state='pending' OR (state='running' AND lease_until<now()) ORDER BY created_at FOR UPDATE SKIP LOCKED LIMIT 1)
 RETURNING j.id,j.attempts,r.id,a.id,r.target,r.version,a.sha256,a.signature,a.size_bytes`).Scan(&job, &attempt, &id, &file, &target, &version, &digest, &signature, &size)
	if err != nil {
		return err
	}
	check, cancel := context.WithTimeout(ctx, 90*time.Second)
	defer cancel()
	valid := ed25519.Verify(s.key, Message(target, version, digest), signature)
	if valid {
		obj, e := s.openObject(check, file)
		valid = false
		if e == nil {
			defer obj.Close()
			h := sha256.New()
			n, e := io.Copy(h, io.LimitReader(obj, size+1))
			valid = e == nil && n == size && hex.EncodeToString(h.Sum(nil)) == digest
		}
	}
	result, state := "failed", "draft"
	if valid {
		result, state = "done", "ready"
	}
	tx, e := s.DB.Begin(ctx)
	if e != nil {
		return e
	}
	defer tx.Rollback(ctx)
	tag, e := tx.Exec(ctx, "UPDATE jobs SET state=$1 WHERE id=$2 AND attempts=$3", result, job, attempt)
	if e != nil || tag.RowsAffected() != 1 {
		return e
	}
	if _, e = tx.Exec(ctx, "UPDATE releases SET state=$1 WHERE id=$2 AND state='validating'", state, id); e != nil {
		return e
	}
	if _, e = tx.Exec(ctx, "INSERT INTO audit_events(actor,action,target,request_id) VALUES('worker',$1,$2,$3)", "validation."+result, id, job); e != nil {
		return e
	}
	return tx.Commit(ctx)
}

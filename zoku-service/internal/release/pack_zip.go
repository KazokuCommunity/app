package release

import (
	"archive/zip"
	"context"
	"crypto/ed25519"
	"crypto/sha256"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"log"
	"net/http"
	"os"
	"strings"
	"time"

	"github.com/google/uuid"
	"github.com/jackc/pgx/v5"
	"github.com/minio/minio-go/v7"
)

const zipPackLimit = 512 << 20

func (s *Service) panelZip(w http.ResponseWriter, r *http.Request) {
	app, ok := siteFor(r)
	if !ok || !app.panel {
		fail(w, 403)
		return
	}
	p, code := s.browser(r, app)
	if code != 0 {
		fail(w, code)
		return
	}
	if !p.has("release") {
		fail(w, 403)
		return
	}
	ctx := r.Context()
	if r.Method == "GET" {
		rows, err := s.DB.Query(ctx, `SELECT json_build_object('version',j.version,'state',j.state,'detail',j.detail,'active',coalesce(p.stable,false))
FROM zip_pack_uploads j LEFT JOIN packs p ON p.id=j.id ORDER BY j.created_at DESC LIMIT 25`)
		if err != nil {
			dbFail(w, err)
			return
		}
		list, err := pgx.CollectRows(rows, pgx.RowTo[json.RawMessage])
		if err != nil {
			dbFail(w, err)
			return
		}
		var active *string
		err = s.DB.QueryRow(ctx, "SELECT version FROM packs WHERE stable").Scan(&active)
		if err != nil && !errors.Is(err, pgx.ErrNoRows) {
			dbFail(w, err)
			return
		}
		reply(w, 200, data{"data": data{"active_version": active, "uploads": list}})
		return
	}
	version := r.URL.Query().Get("version")
	if !packVersion.MatchString(version) || r.Header.Get("Content-Type") != "application/zip" {
		fail(w, 422)
		return
	}
	if r.ContentLength < 1 || r.ContentLength > zipPackLimit {
		fail(w, 413)
		return
	}
	if !s.limitAuth(w, r, "zip:upload:"+p.ID, 4) {
		return
	}
	deadline := time.Now().Add(10 * time.Minute)
	controller := http.NewResponseController(w)
	_ = controller.SetReadDeadline(deadline)
	_ = controller.SetWriteDeadline(deadline)
	id := uuid.NewString()
	tag, err := s.DB.Exec(ctx, `INSERT INTO zip_pack_uploads(id,version,actor,size_bytes,state)
SELECT $1,$2,$3,$4,'uploading' WHERE NOT EXISTS(SELECT FROM packs WHERE version=$2)`, id, version, p.ID, r.ContentLength)
	if err != nil {
		dbFail(w, err)
		return
	}
	if tag.RowsAffected() == 0 {
		fail(w, 409)
		return
	}
	stored, err := s.store.PutObject(ctx, s.bucket, "pack-uploads/"+id, http.MaxBytesReader(w, r.Body, zipPackLimit), r.ContentLength, minio.PutObjectOptions{DisableMultipart: true})
	if err != nil || stored.Size != r.ContentLength {
		cleanCtx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
		defer cancel()
		_, _ = s.DB.Exec(cleanCtx, "UPDATE zip_pack_uploads SET state='failed',detail='Unggahan terputus.' WHERE id=$1 AND state='uploading'", id)
		_ = s.store.RemoveObject(cleanCtx, s.bucket, "pack-uploads/"+id, minio.RemoveObjectOptions{})
		fail(w, 503)
		return
	}
	tag, err = s.DB.Exec(ctx, "UPDATE zip_pack_uploads SET state='pending' WHERE id=$1 AND state='uploading'", id)
	if err != nil || tag.RowsAffected() != 1 {
		fail(w, 503)
		return
	}
	reply(w, 202, data{"data": data{"version": version, "state": "pending"}})
}

// WorkZipPack runs only in the worker, which owns the modpack signing key.
func (s *Service) WorkZipPack(parent context.Context) {
	ctx, cancel := context.WithTimeout(parent, 10*time.Minute)
	defer cancel()
	_, _ = s.DB.Exec(ctx, "UPDATE zip_pack_uploads SET state='failed',detail='Unggahan kedaluwarsa.' WHERE state='uploading' AND created_at<now()-interval '15 minutes'")
	tx, err := s.DB.Begin(ctx)
	if err != nil {
		return
	}
	defer tx.Rollback(ctx)
	var locked bool
	if err := tx.QueryRow(ctx, "SELECT pg_try_advisory_xact_lock(hashtext('kazoku.zip-publish'))").Scan(&locked); err != nil || !locked {
		return
	}
	var id, version, actor string
	var size int64
	err = tx.QueryRow(ctx, `SELECT id,version,actor,size_bytes FROM zip_pack_uploads
WHERE state='pending' ORDER BY created_at LIMIT 1 FOR UPDATE SKIP LOCKED`).Scan(&id, &version, &actor, &size)
	if err != nil {
		return
	}
	finishFailed := func(reason string) {
		if _, err := tx.Exec(ctx, "UPDATE zip_pack_uploads SET state='failed',detail=$2 WHERE id=$1", id, reason); err == nil && tx.Commit(ctx) == nil {
			_ = s.store.RemoveObject(ctx, s.bucket, "pack-uploads/"+id, minio.RemoveObjectOptions{})
		}
	}
	seed, err := base64.StdEncoding.DecodeString(os.Getenv("RELEASE_PRIVATE_SEED"))
	if err != nil || len(seed) != ed25519.SeedSize {
		finishFailed("Kunci penandatanganan worker belum disiapkan.")
		return
	}
	key := ed25519.NewKeyFromSeed(seed)
	if !key.Public().(ed25519.PublicKey).Equal(s.key) {
		finishFailed("Kunci penandatanganan worker tidak cocok.")
		return
	}
	payload, err := s.prepareZipPack(ctx, id, version, size)
	if err != nil {
		var layout zipLayoutError
		if errors.As(err, &layout) {
			finishFailed(layout.Error())
		} else {
			log.Print("Modpack ZIP: penyimpanan atau pemrosesan gagal")
			finishFailed("ZIP tidak dapat diproses. Periksa penyimpanan dan unggah ulang.")
		}
		return
	}
	// Use the same lock order as the existing publication workflow.
	if _, err = tx.Exec(ctx, "SELECT revision FROM operations FOR UPDATE"); err != nil {
		return
	}
	var exists bool
	if err = tx.QueryRow(ctx, "SELECT EXISTS(SELECT FROM packs WHERE version=$1)", version).Scan(&exists); err != nil {
		return
	}
	if exists {
		finishFailed("Versi sudah pernah diterbitkan.")
		return
	}
	if _, err = tx.Exec(ctx, "UPDATE packs SET stable=false WHERE stable"); err != nil {
		return
	}
	if _, err = tx.Exec(ctx, "INSERT INTO packs VALUES($1,$2,$3,$4,true)", id, version, payload, ed25519.Sign(key, payload)); err != nil {
		return
	}
	if _, err = tx.Exec(ctx, "INSERT INTO audit_events(actor,action,target,request_id,reason) VALUES($1,'pack.zip.published',$2,$3,$4)", actor, id, uuid.NewString(), version); err != nil {
		return
	}
	if _, err = tx.Exec(ctx, "UPDATE zip_pack_uploads SET state='ready' WHERE id=$1", id); err != nil {
		return
	}
	if tx.Commit(ctx) == nil {
		_ = s.store.RemoveObject(ctx, s.bucket, "pack-uploads/"+id, minio.RemoveObjectOptions{})
	}
}

type zipLayoutError string

func (e zipLayoutError) Error() string { return string(e) }

func (s *Service) prepareZipPack(ctx context.Context, id, version string, size int64) ([]byte, error) {
	f, err := os.CreateTemp("", "kazoku-pack-*.zip")
	if err != nil {
		return nil, err
	}
	defer os.Remove(f.Name())
	defer f.Close()
	obj, err := s.store.GetObject(ctx, s.bucket, "pack-uploads/"+id, minio.GetObjectOptions{})
	if err != nil {
		return nil, err
	}
	hash := sha256.New()
	n, err := io.Copy(io.MultiWriter(f, hash), io.LimitReader(obj, size+1))
	obj.Close()
	if err != nil || n != size {
		return nil, errors.New("ukuran arsip tidak cocok")
	}
	z, err := zip.NewReader(f, size)
	if err != nil {
		return nil, zipLayoutError("Arsip ZIP tidak valid.")
	}
	files, err := validateZipPack(z, id)
	if err != nil {
		return nil, err
	}
	sum := fmt.Sprintf("%x", hash.Sum(nil))
	archive := &packArchive{Size: size, SHA: sum, Source: "packs/" + id + "/" + sum}
	if _, err = f.Seek(0, io.SeekStart); err != nil {
		return nil, err
	}
	if _, err = s.store.PutObject(ctx, s.bucket, archive.Source, f, size, minio.PutObjectOptions{DisableMultipart: true}); err != nil {
		return nil, err
	}
	m := pack{2, id, version, "1.21.1", "21.1.268", 21, "0.0.2", "kazoku", files, archive}
	return json.Marshal(m)
}

func validateZipPack(z *zip.Reader, id string) ([]packFile, error) {
	if len(z.File) > 2048 {
		return nil, zipLayoutError("Terlalu banyak isi ZIP.")
	}
	files := make([]packFile, 0)
	seen := map[string]string{}
	dirs := map[string]string{}
	var total uint64
	hasMod := false
	for _, entry := range z.File {
		path := entry.Name
		isDir := entry.FileInfo().IsDir()
		if isDir {
			path = strings.TrimSuffix(path, "/")
		}
		check := path
		if isDir {
			check += "/file"
		}
		if len(path) > 200 || !validPackPath(check) {
			return nil, zipLayoutError("Gunakan folder mods/ dan config/ di akar ZIP.")
		}
		lower := strings.ToLower(path)
		if _, exists := seen[lower]; exists {
			return nil, zipLayoutError("ZIP memuat nama berkas ganda atau bentrok.")
		}
		if dirs[lower] != "" && dirs[lower] != path {
			return nil, zipLayoutError("Kapitalisasi folder di ZIP tidak konsisten.")
		}
		if isDir {
			dirs[lower] = path
			continue
		}
		if !entry.Mode().IsRegular() || (entry.Method != zip.Store && entry.Method != zip.Deflate) || dirs[lower] != "" ||
			entry.UncompressedSize64 < 1 || entry.UncompressedSize64 > 128<<20 || len(files) >= 1024 {
			return nil, zipLayoutError("Jenis, jumlah, atau ukuran berkas ZIP tidak didukung.")
		}
		parent := path
		for strings.Contains(parent, "/") {
			parent = parent[:strings.LastIndexByte(parent, '/')]
			k := strings.ToLower(parent)
			if seen[k] != "" || (dirs[k] != "" && dirs[k] != parent) {
				return nil, zipLayoutError("Jalur folder di ZIP bertabrakan.")
			}
			dirs[k] = parent
		}
		seen[lower] = path
		side := "client"
		if strings.HasPrefix(path, "mods/") {
			if strings.Count(path, "/") != 1 || !strings.HasSuffix(path, ".jar") {
				return nil, zipLayoutError("Isi mods/ harus berupa JAR langsung di dalam folder.")
			}
			hasMod = true
			side = "both"
		}
		total += entry.UncompressedSize64
		if total > 4<<30 {
			return nil, zipLayoutError("Ukuran hasil ekstrak melebihi 4 GiB.")
		}
		r, err := entry.Open()
		if err != nil {
			return nil, zipLayoutError("Berkas di dalam ZIP tidak dapat dibaca.")
		}
		hash := sha256.New()
		n, err := io.Copy(hash, io.LimitReader(r, int64(entry.UncompressedSize64)+1))
		r.Close()
		if err != nil || uint64(n) != entry.UncompressedSize64 {
			return nil, zipLayoutError("Isi ZIP rusak.")
		}
		sum := fmt.Sprintf("%x", hash.Sum(nil))
		files = append(files, packFile{path, side, "packs/" + id + "/" + sum, n, sum, true})
	}
	if !hasMod {
		return nil, zipLayoutError("Tambahkan setidaknya satu mods/nama.jar.")
	}
	return files, nil
}

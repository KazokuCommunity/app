package release

import (
	"archive/zip"
	"context"
	"crypto/sha256"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"log"
	"net/http"
	"os"
	"strconv"
	"strings"
	"time"
	"unicode"

	"github.com/google/uuid"
	"github.com/jackc/pgx/v5"
)

const zipPackLimit = 512 << 20

// zipChunkLimit membatasi satu bagian. Cloudflare menolak permintaan di atas 100 MB,
// jadi ZIP dikirim Panel sepotong demi sepotong.
const zipChunkLimit = 32 << 20

func (s *Service) zipUploads(w http.ResponseWriter, r *http.Request) {
	if _, ok := s.staffRequest(w, r); !ok {
		return
	}
	ctx := r.Context()
	rows, err := s.DB.Query(ctx, `SELECT json_build_object('variant',j.variant,'version',j.version,'state',j.state,'detail',j.detail,'active',coalesce(p.stable,false))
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
	var active json.RawMessage
	if err = s.DB.QueryRow(ctx, "SELECT coalesce(json_object_agg(variant,version),'{}') FROM packs WHERE stable").Scan(&active); err != nil {
		dbFail(w, err)
		return
	}
	reply(w, 200, data{"data": data{"active": active, "uploads": list}})
}

// startZip mendaftarkan unggahan baru; isinya menyusul lewat zipChunk.
func (s *Service) startZip(w http.ResponseWriter, r *http.Request) {
	p, ok := s.staffRequest(w, r)
	if !ok {
		return
	}
	version := r.URL.Query().Get("version")
	variant, known := packVariant(r)
	size, err := strconv.ParseInt(r.URL.Query().Get("size"), 10, 64)
	if !known || !packVersion.MatchString(version) || err != nil {
		fail(w, 422)
		return
	}
	if size < 1 || size > zipPackLimit {
		fail(w, 413)
		return
	}
	if !s.limitAuth(w, r, "zip:upload:"+p.ID, 20) {
		return
	}
	ctx, id := r.Context(), uuid.NewString()
	var abandoned []string
	err = pgx.BeginFunc(ctx, s.DB, func(tx pgx.Tx) error {
		// Halaman yang dimuat ulang memulai dari awal, jadi sisa unggahan lama dilepas.
		rows, _ := tx.Query(ctx, `UPDATE zip_pack_uploads SET state='failed',detail='Diganti unggahan baru.'
 WHERE state='uploading' AND variant=$1 AND version=$2 RETURNING id::text`, variant, version)
		var err error
		if abandoned, err = pgx.CollectRows(rows, pgx.RowTo[string]); err != nil {
			return err
		}
		tag, err := tx.Exec(ctx, `INSERT INTO zip_pack_uploads(id,version,actor,size_bytes,state,variant)
SELECT $1,$2,$3,$4,'uploading',$5 WHERE NOT EXISTS(SELECT FROM packs WHERE version=$2 AND variant=$5)`, id, version, p.ID, size, variant)
		if err == nil && tag.RowsAffected() == 0 {
			return errPackExists
		}
		return err
	})
	if errors.Is(err, errPackExists) {
		fail(w, 409)
		return
	}
	if err != nil {
		dbFail(w, err)
		return
	}
	for _, old := range abandoned {
		_ = s.removeObject(ctx, "pack-uploads/"+old)
	}
	reply(w, 201, data{"data": data{"id": id, "received": 0, "state": "uploading"}})
}

var errPackExists = errors.New("versi sudah diterbitkan")

// zipChunk menambahkan satu bagian. Bila offset tidak cocok, tidak ada yang ditulis dan
// jumlah byte yang sudah diterima dikembalikan, sehingga Panel bisa melanjutkan dari sana.
func (s *Service) zipChunk(w http.ResponseWriter, r *http.Request) {
	p, ok := s.staffRequest(w, r)
	if !ok {
		return
	}
	id := r.PathValue("id")
	offset, err := strconv.ParseInt(r.URL.Query().Get("offset"), 10, 64)
	if !validID(id) || err != nil || offset < 0 {
		fail(w, 422)
		return
	}
	deadline := time.Now().Add(10 * time.Minute)
	controller := http.NewResponseController(w)
	_ = controller.SetReadDeadline(deadline)
	_ = controller.SetWriteDeadline(deadline)
	// Dibaca utuh dulu, supaya sambungan yang putus tidak meninggalkan bagian separuh jadi.
	body, err := io.ReadAll(http.MaxBytesReader(w, r.Body, zipChunkLimit))
	if err != nil {
		var tooLarge *http.MaxBytesError
		if errors.As(err, &tooLarge) {
			fail(w, 413)
		} else {
			fail(w, 400)
		}
		return
	}
	ctx := r.Context()
	tx, err := s.DB.Begin(ctx)
	if err != nil {
		fail(w, 503)
		return
	}
	defer tx.Rollback(ctx)
	var size int64
	var state string
	if err = tx.QueryRow(ctx, "SELECT size_bytes,state FROM zip_pack_uploads WHERE id=$1 AND actor=$2 FOR UPDATE", id, p.ID).Scan(&size, &state); err != nil {
		dbFail(w, err)
		return
	}
	if state != "uploading" {
		fail(w, 409)
		return
	}
	received, err := s.appendUpload("pack-uploads/"+id, offset, size, body)
	if errors.Is(err, errUploadTooLong) {
		fail(w, 413)
		return
	}
	if err != nil {
		fail(w, 503)
		return
	}
	if received == size {
		state = "pending"
	}
	if _, err = tx.Exec(ctx, "UPDATE zip_pack_uploads SET state=$2,touched_at=now() WHERE id=$1", id, state); err == nil {
		err = tx.Commit(ctx)
	}
	if err != nil {
		fail(w, 503)
		return
	}
	reply(w, 200, data{"data": data{"id": id, "received": received, "state": state}})
}

// WorkZipPack memeriksa unggahan ZIP lalu menerbitkannya; hanya dijalankan worker.
func (s *Service) WorkZipPack(parent context.Context) {
	ctx, cancel := context.WithTimeout(parent, 10*time.Minute)
	defer cancel()
	rows, _ := s.DB.Query(ctx, "UPDATE zip_pack_uploads SET state='failed',detail='Unggahan terhenti.' WHERE state='uploading' AND touched_at<now()-interval '15 minutes' RETURNING id::text")
	if stale, err := pgx.CollectRows(rows, pgx.RowTo[string]); err == nil {
		for _, id := range stale {
			_ = s.removeObject(ctx, "pack-uploads/"+id)
		}
	}
	tx, err := s.DB.Begin(ctx)
	if err != nil {
		return
	}
	defer tx.Rollback(ctx)
	var locked bool
	if err := tx.QueryRow(ctx, "SELECT pg_try_advisory_xact_lock(hashtext('kazoku.zip-publish'))").Scan(&locked); err != nil || !locked {
		return
	}
	var id, version, actor, variant string
	var size int64
	err = tx.QueryRow(ctx, `SELECT id,version,actor,size_bytes,variant FROM zip_pack_uploads
WHERE state='pending' ORDER BY created_at LIMIT 1 FOR UPDATE SKIP LOCKED`).Scan(&id, &version, &actor, &size, &variant)
	if err != nil {
		return
	}
	finishFailed := func(reason string) {
		if _, err := tx.Exec(ctx, "UPDATE zip_pack_uploads SET state='failed',detail=$2 WHERE id=$1", id, reason); err == nil && tx.Commit(ctx) == nil {
			_ = s.removeObject(ctx, "pack-uploads/"+id)
		}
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
	if err = tx.QueryRow(ctx, "SELECT EXISTS(SELECT FROM packs WHERE version=$1 AND variant=$2)", version, variant).Scan(&exists); err != nil {
		return
	}
	if exists {
		finishFailed("Versi sudah pernah diterbitkan.")
		return
	}
	if _, err = tx.Exec(ctx, "UPDATE packs SET stable=false WHERE stable AND variant=$1", variant); err != nil {
		return
	}
	if _, err = tx.Exec(ctx, "INSERT INTO packs(id,version,payload,stable,variant) VALUES($1,$2,$3,true,$4)", id, version, payload, variant); err != nil {
		return
	}
	if _, err = tx.Exec(ctx, "INSERT INTO audit_events(actor,action,target,request_id,reason) VALUES($1,'pack.zip.published',$2,$3,$4)", actor, id, uuid.NewString(), variant+" "+version); err != nil {
		return
	}
	if _, err = tx.Exec(ctx, "UPDATE zip_pack_uploads SET state='ready' WHERE id=$1", id); err != nil {
		return
	}
	if tx.Commit(ctx) == nil {
		_ = s.removeObject(ctx, "pack-uploads/"+id)
	}
}

type zipLayoutError string

func (e zipLayoutError) Error() string { return string(e) }

// zipEntryError menyebut nama berkasnya, supaya admin tahu apa yang harus diperbaiki.
func zipEntryError(reason, name string) error {
	name = strings.Map(func(r rune) rune {
		if !unicode.IsPrint(r) {
			return '?'
		}
		return r
	}, strings.ToValidUTF8(name, "?"))
	if runes := []rune(name); len(runes) > 200 {
		name = string(runes[:200]) + "…"
	}
	return zipLayoutError(reason + ": " + name)
}

func (s *Service) prepareZipPack(ctx context.Context, id, version string, size int64) ([]byte, error) {
	f, err := os.CreateTemp(s.files.Name(), "kazoku-pack-*.zip")
	if err != nil {
		return nil, err
	}
	defer os.Remove(f.Name())
	defer f.Close()
	obj, err := s.openObject(ctx, "pack-uploads/"+id)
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
	if err = s.putObject(ctx, archive.Source, f, size); err != nil {
		return nil, err
	}
	m := pack{2, id, version, "1.21.1", "21.1.268", 21, packMinLauncher(files), "kazoku", files, archive}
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
			if root, _, _ := strings.Cut(check, "/"); root != "mods" && root != "config" {
				return nil, zipEntryError("Akar ZIP hanya boleh berisi folder mods/ dan config/. Keluarkan atau pindahkan", entry.Name)
			}
			return nil, zipEntryError("Nama terlalu panjang atau memakai karakter yang tidak didukung. Ganti nama atau hapus", entry.Name)
		}
		lower := strings.ToLower(path)
		if _, exists := seen[lower]; exists {
			return nil, zipEntryError("ZIP memuat nama berkas ganda atau bentrok", entry.Name)
		}
		if dirs[lower] != "" && dirs[lower] != path {
			return nil, zipEntryError("Kapitalisasi folder di ZIP tidak konsisten", entry.Name)
		}
		if isDir {
			dirs[lower] = path
			continue
		}
		if len(files) >= 1024 {
			return nil, zipLayoutError("ZIP berisi lebih dari 1.024 berkas.")
		}
		if entry.UncompressedSize64 < 1 {
			return nil, zipEntryError("Berkas kosong tidak didukung. Hapus", entry.Name)
		}
		if entry.UncompressedSize64 > 128<<20 {
			return nil, zipEntryError("Berkas lebih besar dari 128 MB", entry.Name)
		}
		if !entry.Mode().IsRegular() || (entry.Method != zip.Store && entry.Method != zip.Deflate) || dirs[lower] != "" {
			return nil, zipEntryError("Jenis atau kompresi berkas tidak didukung", entry.Name)
		}
		parent := path
		for strings.Contains(parent, "/") {
			parent = parent[:strings.LastIndexByte(parent, '/')]
			k := strings.ToLower(parent)
			if seen[k] != "" || (dirs[k] != "" && dirs[k] != parent) {
				return nil, zipEntryError("Jalur folder di ZIP bertabrakan", entry.Name)
			}
			dirs[k] = parent
		}
		seen[lower] = path
		side := "client"
		if strings.HasPrefix(path, "mods/") {
			if strings.Count(path, "/") != 1 || !strings.HasSuffix(path, ".jar") {
				return nil, zipEntryError("Isi mods/ harus berupa JAR langsung di dalam folder. Keluarkan", entry.Name)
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
			return nil, zipEntryError("Berkas di dalam ZIP tidak dapat dibaca", entry.Name)
		}
		hash := sha256.New()
		n, err := io.Copy(hash, io.LimitReader(r, int64(entry.UncompressedSize64)+1))
		r.Close()
		if err != nil || uint64(n) != entry.UncompressedSize64 {
			return nil, zipEntryError("Isi ZIP rusak", entry.Name)
		}
		sum := fmt.Sprintf("%x", hash.Sum(nil))
		files = append(files, packFile{path, side, "packs/" + id + "/" + sum, n, sum, true})
	}
	if !hasMod {
		return nil, zipLayoutError("Tambahkan setidaknya satu mods/nama.jar.")
	}
	return files, nil
}

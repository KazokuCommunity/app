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

const zipPackLimit = 1 << 30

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
	id := indonesian(r)
	list, err := pgx.CollectRows(rows, func(row pgx.CollectableRow) (upload map[string]any, err error) {
		if err = row.Scan(&upload); err == nil {
			upload["detail"] = say(id, fmt.Sprint(upload["detail"]))
		}
		return
	})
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
	storage := r.URL.Query().Get("storage")
	if !s.s3UploadAllowed(w, r, storage) {
		return
	}
	variant, known := packVariant(r)
	size, err := strconv.ParseInt(r.URL.Query().Get("size"), 10, 64)
	var notes struct{ Summary, Body string }
	body, readErr := io.ReadAll(http.MaxBytesReader(w, r.Body, 16384))
	if readErr != nil || json.Unmarshal(body, &notes) != nil {
		fail(w, 400)
		return
	}
	notes.Summary, notes.Body = strings.TrimSpace(notes.Summary), strings.TrimSpace(notes.Body)
	if !known || !packVersion.MatchString(version) || err != nil || !validNotes(notes.Summary, notes.Body) {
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
		tag, err := tx.Exec(ctx, `INSERT INTO zip_pack_uploads(id,version,actor,size_bytes,state,variant,summary,body,store_in_s3)
SELECT $1,$2,$3,$4,'uploading',$5,$6,$7,$8 WHERE NOT EXISTS(SELECT FROM packs WHERE version=$2 AND variant=$5)`, id, version, p.ID, size, variant, notes.Summary, notes.Body, storage == "s3")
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
	var id, version, actor, variant, summary, body string
	var size int64
	var useS3 bool
	err = tx.QueryRow(ctx, `SELECT id,version,actor,size_bytes,variant,summary,body,store_in_s3 FROM zip_pack_uploads
WHERE state='pending' ORDER BY created_at LIMIT 1 FOR UPDATE SKIP LOCKED`).Scan(&id, &version, &actor, &size, &variant, &summary, &body, &useS3)
	if err != nil {
		return
	}
	finishFailed := func(reason string) {
		if _, err := tx.Exec(ctx, "UPDATE zip_pack_uploads SET state='failed',detail=$2 WHERE id=$1", id, reason); err == nil && tx.Commit(ctx) == nil {
			_ = s.removeObject(ctx, "pack-uploads/"+id)
		}
	}
	payload, err := s.prepareZipPack(ctx, id, version, size, useS3)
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
	// Unggahan dari sebelum catatan diwajibkan tidak punya ringkasan.
	if summary != "" {
		if _, err = tx.Exec(ctx, "INSERT INTO release_notes(release_id,summary,body,published_at) VALUES($1,$2,$3,now())", id, summary, body); err != nil {
			return
		}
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

func (s *Service) prepareZipPack(ctx context.Context, id, version string, size int64, useS3 bool) ([]byte, error) {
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
	if err = s.putReleaseObject(ctx, archive.Source, f, size, useS3); err != nil {
		return nil, err
	}
	minLauncher := packMinLauncher(files)
	if size > 512<<20 {
		minLauncher = "0.4.3"
	}
	m := pack{2, id, version, "1.21.1", "21.1.268", 21, minLauncher, "kazoku", files, archive}
	return json.Marshal(m)
}

func validateZipPack(z *zip.Reader, id string) ([]packFile, error) {
	files := make([]packFile, 0)
	seen, dirs := map[string]bool{}, map[string]bool{}
	var total uint64
	hasMod, wrapped := false, ""
	for _, entry := range z.File {
		path := entry.Name
		if entry.FileInfo().IsDir() {
			// Folder dibuat dari jalur berkasnya, jadi folder kosong tidak ikut dipasang.
			continue
		}
		if !validPackPath(path) || entry.NonUTF8 {
			return nil, zipEntryError("Nama berkas ini tidak bisa dibuat di Windows. Ganti namanya", path)
		}
		if len(path) > 200 {
			return nil, zipEntryError("Nama dan foldernya terlalu panjang (paling banyak 200 karakter)", path)
		}
		root, _, nested := strings.Cut(path, "/")
		if name := strings.ToLower(root); nested && root != name && (name == "mods" || name == "config") {
			return nil, zipEntryError("Tulis nama folder "+name+"/ dengan huruf kecil", path)
		}
		lower := strings.ToLower(path)
		if seen[lower] {
			return nil, zipEntryError("ZIP memuat dua berkas dengan nama yang sama", path)
		}
		clash := dirs[lower]
		for i, c := range lower {
			if c == '/' {
				clash = clash || seen[lower[:i]]
				dirs[lower[:i]] = true
			}
		}
		if clash {
			return nil, zipEntryError("ZIP memuat berkas dan folder dengan nama yang sama", path)
		}
		seen[lower] = true
		if len(files) >= packFileLimit {
			return nil, zipLayoutError("ZIP berisi lebih dari 10.000 berkas.")
		}
		if entry.UncompressedSize64 > packEntryLimit {
			return nil, zipEntryError("Berkas lebih besar dari 512 MB", path)
		}
		if !entry.Mode().IsRegular() || (entry.Method != zip.Store && entry.Method != zip.Deflate) {
			return nil, zipEntryError("Jenis atau kompresi berkas tidak didukung", path)
		}
		total += entry.UncompressedSize64
		if total > packTotalLimit {
			return nil, zipLayoutError("Ukuran hasil ekstrak melebihi 4 GiB.")
		}
		r, err := entry.Open()
		if err != nil {
			return nil, zipEntryError("Berkas di dalam ZIP tidak dapat dibaca", path)
		}
		hash := sha256.New()
		n, err := io.Copy(hash, io.LimitReader(r, int64(entry.UncompressedSize64)+1))
		r.Close()
		if err != nil || uint64(n) != entry.UncompressedSize64 {
			return nil, zipEntryError("Isi ZIP rusak", path)
		}
		side := packSide(path)
		hasMod = hasMod || side == "both"
		if at := strings.Index(lower, "/mods/"); at > 0 && strings.HasSuffix(lower, ".jar") {
			wrapped = path[:at+1]
		}
		sum := fmt.Sprintf("%x", hash.Sum(nil))
		files = append(files, packFile{path, side, "packs/" + id + "/" + sum, n, sum, true})
	}
	if !hasMod {
		if wrapped != "" {
			return nil, zipEntryError("Folder mods/ ada di dalam folder lain. Buat ZIP dari isi folder ini, bukan dari foldernya", wrapped)
		}
		return nil, zipLayoutError("Tambahkan setidaknya satu mods/nama.jar.")
	}
	return files, nil
}

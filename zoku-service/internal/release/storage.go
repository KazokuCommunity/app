package release

import (
	"context"
	"encoding/hex"
	"errors"
	"io"
	"net/http"
	"os"
	"path"
	"strings"
	"time"

	"github.com/google/uuid"
	"github.com/minio/minio-go/v7"
)

func validHash(value string) bool {
	if len(value) != 64 || value != strings.ToLower(value) {
		return false
	}
	_, err := hex.DecodeString(value)
	return err == nil
}

func objectKeyValid(key string) bool {
	parts := strings.Split(key, "/")
	switch len(parts) {
	case 1:
		return validID(key)
	case 2:
		return parts[0] == "pack-uploads" && validID(parts[1])
	case 3:
		return parts[0] == "packs" && validID(parts[1]) && validHash(parts[2])
	}
	return false
}

func (s *Service) putObject(ctx context.Context, key string, body io.Reader, size int64) error {
	if !objectKeyValid(key) || size <= 0 {
		return errors.New("objek tidak valid")
	}
	if s.files == nil {
		info, err := s.store.PutObject(ctx, s.bucket, key, body, size, minio.PutObjectOptions{
			ContentType: "application/octet-stream", DisableMultipart: true, DisableContentSha256: true,
		})
		if err == nil && info.Size != size {
			return errors.New("ukuran objek tidak cocok")
		}
		return err
	}
	parent := path.Dir(key)
	if err := s.files.MkdirAll(parent, 0700); err != nil {
		return err
	}
	temp := path.Join(parent, "."+uuid.NewString()+".partial")
	file, err := s.files.OpenFile(temp, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0600)
	if err != nil {
		return err
	}
	defer s.files.Remove(temp)
	n, err := io.Copy(file, io.LimitReader(body, size+1))
	if err == nil && n != size {
		err = errors.New("ukuran objek tidak cocok")
	}
	if err == nil {
		err = ctx.Err()
	}
	if err == nil {
		err = file.Sync()
	}
	closeErr := file.Close()
	if err != nil || closeErr != nil {
		return errors.Join(err, closeErr)
	}
	return s.files.Rename(temp, key)
}

func (s *Service) openDiskObject(key string) (*os.File, os.FileInfo, error) {
	if !objectKeyValid(key) {
		return nil, nil, os.ErrNotExist
	}
	file, err := s.files.Open(key)
	if err != nil {
		return nil, nil, err
	}
	info, err := file.Stat()
	if err != nil || !info.Mode().IsRegular() {
		file.Close()
		if err == nil {
			err = os.ErrNotExist
		}
		return nil, nil, err
	}
	return file, info, nil
}

func (s *Service) openObject(ctx context.Context, key string) (io.ReadCloser, error) {
	if !objectKeyValid(key) {
		return nil, os.ErrNotExist
	}
	if s.files != nil {
		file, _, err := s.openDiskObject(key)
		return file, err
	}
	return s.store.GetObject(ctx, s.bucket, key, minio.GetObjectOptions{})
}

func (s *Service) removeObject(ctx context.Context, key string) error {
	if !objectKeyValid(key) {
		return os.ErrNotExist
	}
	if s.files != nil {
		return s.files.Remove(key)
	}
	return s.store.RemoveObject(ctx, s.bucket, key, minio.RemoveObjectOptions{})
}

func (s *Service) serveDiskObject(w http.ResponseWriter, r *http.Request, key, filename, digest string) {
	file, info, err := s.openDiskObject(key)
	if errors.Is(err, os.ErrNotExist) {
		fail(w, http.StatusNotFound)
		return
	}
	if err != nil {
		fail(w, http.StatusServiceUnavailable)
		return
	}
	defer file.Close()
	_ = http.NewResponseController(w).SetWriteDeadline(time.Now().Add(15 * time.Minute))
	w.Header().Set("Content-Type", "application/octet-stream")
	w.Header().Set("X-Content-Type-Options", "nosniff")
	if validHash(digest) {
		w.Header().Set("ETag", `"`+digest+`"`)
	}
	http.ServeContent(w, r, filename, info.ModTime(), file)
}

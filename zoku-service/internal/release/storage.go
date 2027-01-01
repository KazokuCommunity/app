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

var errUploadTooLong = errors.New("unggahan melebihi ukuran yang didaftarkan")

// appendUpload menulis body hanya bila offset sama dengan ukuran berkas sekarang.
func (s *Service) appendUpload(key string, offset, size int64, body []byte) (int64, error) {
	if !objectKeyValid(key) {
		return 0, errors.New("objek tidak valid")
	}
	if err := s.files.MkdirAll(path.Dir(key), 0700); err != nil {
		return 0, err
	}
	file, err := s.files.OpenFile(key, os.O_WRONLY|os.O_CREATE, 0600)
	if err != nil {
		return 0, err
	}
	defer file.Close()
	info, err := file.Stat()
	if err != nil {
		return 0, err
	}
	received := info.Size()
	if offset != received || len(body) == 0 {
		return received, nil
	}
	if received+int64(len(body)) > size {
		return received, errUploadTooLong
	}
	if _, err = file.WriteAt(body, received); err != nil {
		return received, err
	}
	return received + int64(len(body)), file.Sync()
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
	file, _, err := s.openDiskObject(key)
	if errors.Is(err, os.ErrNotExist) && s.s3 != nil && !strings.HasPrefix(key, "pack-uploads/") {
		object, _, s3Err := s.s3.open(ctx, key)
		return object, s3Err
	}
	return file, err
}

func (s *Service) removeObject(ctx context.Context, key string) error {
	if !objectKeyValid(key) {
		return os.ErrNotExist
	}
	return s.files.Remove(key)
}

func (s *Service) serveReleaseObject(w http.ResponseWriter, r *http.Request, key, filename, digest string) {
	_ = http.NewResponseController(w).SetWriteDeadline(time.Now().Add(15 * time.Minute))
	local, info, err := s.openDiskObject(key)
	var file interface {
		io.ReadSeeker
		io.Closer
	} = local
	var modified time.Time
	if err == nil {
		modified = info.ModTime()
	} else if errors.Is(err, os.ErrNotExist) && s.s3 != nil && objectKeyValid(key) && !strings.HasPrefix(key, "pack-uploads/") {
		object, remoteInfo, remoteErr := s.s3.open(r.Context(), key)
		file, modified, err = object, remoteInfo.LastModified, remoteErr
	}
	if errors.Is(err, os.ErrNotExist) {
		fail(w, http.StatusNotFound)
		return
	}
	if err != nil {
		fail(w, http.StatusServiceUnavailable)
		return
	}
	defer file.Close()
	w.Header().Set("Content-Type", "application/octet-stream")
	w.Header().Set("X-Content-Type-Options", "nosniff")
	if validHash(digest) {
		w.Header().Set("ETag", `"`+digest+`"`)
	}
	http.ServeContent(w, r, filename, modified, file)
}

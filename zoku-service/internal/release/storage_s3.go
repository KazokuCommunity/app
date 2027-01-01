package release

import (
	"context"
	"errors"
	"io"
	"net/http"
	"net/url"
	"os"
	"strings"
	"time"

	"github.com/minio/minio-go/v7"
	"github.com/minio/minio-go/v7/pkg/credentials"
)

type s3Storage struct {
	client   *minio.Client
	bucket   string
	endpoint string
	region   string
}

func loadS3Storage() (*s3Storage, error) {
	endpoint := os.Getenv("ZOKU_S3_ENDPOINT")
	if endpoint == "" {
		return nil, nil
	}
	address, err := url.Parse(endpoint)
	bucket := os.Getenv("ZOKU_S3_BUCKET")
	access, secret := os.Getenv("ZOKU_S3_ACCESS_KEY"), os.Getenv("ZOKU_S3_SECRET_KEY")
	if err != nil || address.Scheme != "https" || address.Hostname() == "" || address.User != nil ||
		(address.Path != "" && address.Path != "/") || address.RawQuery != "" || address.Fragment != "" ||
		bucket == "" || access == "" || secret == "" {
		return nil, errors.New("konfigurasi S3 tidak lengkap atau endpoint bukan origin HTTPS")
	}
	client, err := minio.New(address.Host, &minio.Options{
		Creds:        credentials.NewStaticV4(access, secret, os.Getenv("ZOKU_S3_SESSION_TOKEN")),
		Secure:       true,
		Region:       os.Getenv("ZOKU_S3_REGION"),
		BucketLookup: minio.BucketLookupPath,
	})
	if err != nil {
		return nil, errors.New("endpoint S3 tidak valid")
	}
	return &s3Storage{client: client, bucket: bucket, endpoint: address.Scheme + "://" + address.Host, region: os.Getenv("ZOKU_S3_REGION")}, nil
}

func (s *Service) s3UploadsEnabled(ctx context.Context) (bool, error) {
	if s.s3 == nil {
		return false, nil
	}
	var enabled bool
	err := s.DB.QueryRow(ctx, "SELECT s3_uploads_enabled FROM operations").Scan(&enabled)
	return enabled, err
}

// s3UploadAllowed hanya memeriksa unggahan baru. Unduhan dan job yang telah diterima tetap berjalan.
func (s *Service) s3UploadAllowed(w http.ResponseWriter, r *http.Request, storage string) bool {
	switch storage {
	case "", "disk":
		return true
	case "s3":
		enabled, err := s.s3UploadsEnabled(r.Context())
		if err != nil {
			fail(w, 503)
			return false
		}
		if enabled {
			return true
		}
	}
	fail(w, 422)
	return false
}

func (s *Service) testS3Bucket(w http.ResponseWriter, r *http.Request) {
	p, ok := s.staffRequest(w, r)
	if !ok || !s.limitAuth(w, r, "s3:test:"+p.ID, 6) {
		return
	}
	if s.s3 == nil {
		fail(w, 422)
		return
	}
	ctx, cancel := context.WithTimeout(r.Context(), 8*time.Second)
	defer cancel()
	found, err := s.s3.client.BucketExists(ctx, s.s3.bucket)
	if err != nil || !found {
		failCode(w, 502, "s3_bucket_unavailable")
		return
	}
	w.WriteHeader(http.StatusNoContent)
}

func (s *Service) putReleaseObject(ctx context.Context, key string, body io.Reader, size int64, useS3 bool) error {
	if !useS3 {
		return s.putObject(ctx, key, body, size)
	}
	if s.s3 == nil || !objectKeyValid(key) || size <= 0 {
		return errors.New("penyimpanan S3 tidak tersedia atau objek tidak valid")
	}
	_, err := s.s3.client.PutObject(ctx, s.s3.bucket, s3ReleaseKey(key), body, size, minio.PutObjectOptions{
		ContentType: "application/octet-stream",
	})
	return err
}

func s3ReleaseKey(key string) string {
	if suffix, ok := strings.CutPrefix(key, "packs/"); ok {
		return "modpack/" + suffix
	}
	if validID(key) {
		return "launcher/" + key
	}
	return key
}

func (s *s3Storage) open(ctx context.Context, key string) (*minio.Object, minio.ObjectInfo, error) {
	objectKey := s3ReleaseKey(key)
	file, info, err := s.openKey(ctx, objectKey)
	if errors.Is(err, os.ErrNotExist) && objectKey != key {
		// Rilis lama menyimpan installer di akar bucket dan modpack di packs/.
		return s.openKey(ctx, key)
	}
	return file, info, err
}

func (s *s3Storage) openKey(ctx context.Context, key string) (*minio.Object, minio.ObjectInfo, error) {
	file, err := s.client.GetObject(ctx, s.bucket, key, minio.GetObjectOptions{})
	if err != nil {
		return nil, minio.ObjectInfo{}, err
	}
	info, err := file.Stat()
	if err != nil {
		_ = file.Close()
		if minio.ToErrorResponse(err).Code == "NoSuchKey" {
			err = os.ErrNotExist
		}
		return nil, minio.ObjectInfo{}, err
	}
	return file, info, nil
}

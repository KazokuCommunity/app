package release

import (
	"context"
	"errors"
	"io"
	"net/url"
	"os"

	"github.com/minio/minio-go/v7"
	"github.com/minio/minio-go/v7/pkg/credentials"
)

type s3Storage struct {
	client *minio.Client
	bucket string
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
	return &s3Storage{client: client, bucket: bucket}, nil
}

func (s *Service) putReleaseObject(ctx context.Context, key string, body io.Reader, size int64, useS3 bool) error {
	if !useS3 {
		return s.putObject(ctx, key, body, size)
	}
	if s.s3 == nil || !objectKeyValid(key) || size <= 0 {
		return errors.New("penyimpanan S3 tidak tersedia atau objek tidak valid")
	}
	_, err := s.s3.client.PutObject(ctx, s.s3.bucket, key, body, size, minio.PutObjectOptions{
		ContentType: "application/octet-stream",
	})
	return err
}

func (s *s3Storage) open(ctx context.Context, key string) (*minio.Object, minio.ObjectInfo, error) {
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

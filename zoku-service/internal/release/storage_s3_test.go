package release

import (
	"context"
	"net/http"
	"net/http/httptest"
	"os"
	"strings"
	"testing"
	"time"

	"github.com/minio/minio-go/v7"
	"github.com/minio/minio-go/v7/pkg/credentials"
)

func TestReleaseDownloadKeepsRangeSupportForS3AndDisk(t *testing.T) {
	const diskKey = "11111111-1111-4111-8111-111111111111"
	const s3Key = "22222222-2222-4222-8222-222222222222"
	const contents = "release contents"
	bucket := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path != "/releases/"+s3Key {
			t.Errorf("unexpected S3 path: %s", r.URL.Path)
			http.NotFound(w, r)
			return
		}
		http.ServeContent(w, r, "release", time.Unix(1, 0), strings.NewReader(contents))
	}))
	defer bucket.Close()

	client, err := minio.New(strings.TrimPrefix(bucket.URL, "http://"), &minio.Options{
		Creds:        credentials.NewStaticV4("test-access", "test-secret", ""),
		Region:       "us-east-1",
		BucketLookup: minio.BucketLookupPath,
	})
	if err != nil {
		t.Fatal(err)
	}
	root, err := os.OpenRoot(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	defer root.Close()
	service := &Service{files: root, s3: &s3Storage{client: client, bucket: "releases"}}
	if err := service.putObject(context.Background(), diskKey, strings.NewReader(contents), int64(len(contents))); err != nil {
		t.Fatal(err)
	}

	for _, key := range []string{diskKey, s3Key} {
		request := httptest.NewRequest(http.MethodGet, "/downloads/"+key, nil)
		request.Header.Set("Range", "bytes=0-6")
		response := httptest.NewRecorder()
		service.serveReleaseObject(response, request, key, "release", "")
		if response.Code != http.StatusPartialContent || response.Body.String() != "release" {
			t.Fatalf("download of %s returned %d %q", key, response.Code, response.Body.String())
		}
	}
}

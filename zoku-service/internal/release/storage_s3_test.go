package release

import (
	"context"
	"io"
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
	const oldLauncher = "22222222-2222-4222-8222-222222222222"
	const newLauncher = "33333333-3333-4333-8333-333333333333"
	const oldModpack = "packs/44444444-4444-4444-8444-444444444444/" +
		"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
	const newModpack = "packs/55555555-5555-4555-8555-555555555555/" +
		"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
	newModpackPath := "/releases/modpack/" + strings.TrimPrefix(newModpack, "packs/")
	const contents = "release contents"
	bucket := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/releases/launcher/" + oldLauncher, "/releases/modpack/" + strings.TrimPrefix(oldModpack, "packs/"):
			http.NotFound(w, r)
		case "/releases/" + oldLauncher, "/releases/" + oldModpack:
			http.ServeContent(w, r, "release", time.Unix(1, 0), strings.NewReader(contents))
		case "/releases/launcher/" + newLauncher, newModpackPath:
			if r.Method == http.MethodPut {
				if _, err := io.Copy(io.Discard, r.Body); err != nil {
					t.Error(err)
				}
				w.Header().Set("ETag", `"f03e9b8ba4d5f3cea584ef2c89d2e932"`)
				return
			}
			http.ServeContent(w, r, "release", time.Unix(1, 0), strings.NewReader(contents))
		default:
			t.Errorf("unexpected S3 path: %s", r.URL.Path)
			http.NotFound(w, r)
		}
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

	for _, key := range []string{newLauncher, newModpack} {
		if err := service.putReleaseObject(t.Context(), key, strings.NewReader(contents), int64(len(contents)), true); err != nil {
			t.Fatalf("upload of %s: %v", key, err)
		}
	}
	for _, key := range []string{diskKey, oldLauncher, oldModpack, newLauncher, newModpack} {
		request := httptest.NewRequest(http.MethodGet, "/downloads/"+key, nil)
		request.Header.Set("Range", "bytes=0-6")
		response := httptest.NewRecorder()
		service.serveReleaseObject(response, request, key, "release", "")
		if response.Code != http.StatusPartialContent || response.Body.String() != "release" {
			t.Fatalf("download of %s returned %d %q", key, response.Code, response.Body.String())
		}
	}
}

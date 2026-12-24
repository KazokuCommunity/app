package release

import (
	"fmt"
	"net/http"
)

func (s *Service) metrics(w http.ResponseWriter, r *http.Request) {
	var queue, failed int64
	if s.DB.QueryRow(r.Context(), `SELECT
 (SELECT count(*) FROM jobs WHERE state IN ('pending','running')),
 (SELECT count(*) FROM jobs WHERE state='failed')`).Scan(&queue, &failed) != nil {
		fail(w, 503)
		return
	}
	w.Header().Set("Content-Type", "text/plain; version=0.0.4")
	fmt.Fprintf(w, "kazoku_jobs_pending %d\nkazoku_jobs_failed %d\n", queue, failed)
}

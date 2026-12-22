package release

import (
	"fmt"
	"net/http"
)

func (s *Service) metrics(w http.ResponseWriter, r *http.Request) {
	var queue, failed, pending, stalled, revision, ack int64
	if s.DB.QueryRow(r.Context(), `SELECT
 (SELECT count(*) FROM jobs WHERE state IN ('pending','running')),
 (SELECT count(*) FROM jobs WHERE state='failed'),
 (SELECT count(*) FROM notifications WHERE sent_at IS NULL),
 (SELECT count(*) FROM notifications WHERE sent_at IS NULL AND attempts>=6),
 revision,coalesce((SELECT max(reason::bigint) FROM audit_events WHERE action='whitelist.applied' AND reason ~ '^[0-9]+$'),0)
 FROM server_access`).Scan(&queue, &failed, &pending, &stalled, &revision, &ack) != nil {
		fail(w, 503)
		return
	}
	w.Header().Set("Content-Type", "text/plain; version=0.0.4")
	fmt.Fprintf(w, "kazoku_jobs_pending %d\nkazoku_jobs_failed %d\nkazoku_discord_pending %d\nkazoku_discord_stalled %d\nkazoku_whitelist_revision %d\nkazoku_whitelist_applied %d\n", queue, failed, pending, stalled, revision, ack)
}

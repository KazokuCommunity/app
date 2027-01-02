package release

import (
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"os"
	"regexp"
	"strings"
	"time"

	"github.com/google/uuid"
)

const panelUpdateRequest = "panel-update.request"

var serverTag = regexp.MustCompile(`^server-v[0-9]{1,9}\.[0-9]{1,9}\.[0-9]{1,9}$`)

type hostUpdate struct {
	Current string `json:"current"`
	Latest  string `json:"latest"`
	State   string `json:"state"`
	Checked int64  `json:"checked"`
}

func (s *Service) panelUpdate(w http.ResponseWriter, r *http.Request) {
	app, siteOK := siteFor(r)
	if !siteOK || !app.panel {
		fail(w, 403)
		return
	}
	admin, status := s.browser(r, app)
	if status != 0 {
		fail(w, status)
		return
	}
	state := hostUpdate{State: "disabled"}
	if s.files != nil {
		if file, err := s.files.OpenFile("panel-update.json", os.O_RDONLY|panelUpdateNonblock, 0); err == nil {
			var candidate hostUpdate
			info, statErr := file.Stat()
			if statErr == nil && info.Mode().IsRegular() &&
				json.NewDecoder(io.LimitReader(file, 1024)).Decode(&candidate) == nil &&
				serverTag.MatchString(candidate.Current) && serverTag.MatchString(candidate.Latest) {
				age := time.Since(time.Unix(candidate.Checked, 0))
				if age >= -time.Minute && (age < 3*time.Minute || candidate.State == "running" && age < 30*time.Minute) {
					state = candidate
				}
			}
			file.Close()
		}
		if _, err := s.files.Lstat(panelUpdateRequest); err == nil && state.State == "available" {
			state.State = "queued"
		}
	}
	if r.Method != http.MethodPost {
		reply(w, 200, data{"data": state})
		return
	}
	if admin.AuthTime == nil || time.Since(*admin.AuthTime) > 5*time.Minute {
		failCode(w, 403, "reauth_required")
		return
	}
	var request struct{ Version, Reason string }
	if json.NewDecoder(http.MaxBytesReader(w, r.Body, 2048)).Decode(&request) != nil || !serverTag.MatchString(request.Version) ||
		strings.TrimSpace(request.Reason) == "" || len([]rune(request.Reason)) > 240 {
		fail(w, 422)
		return
	}
	if state.State != "available" || state.Latest != request.Version {
		failCode(w, 409, "server_update_unavailable")
		return
	}
	var uploads bool
	err := s.DB.QueryRow(r.Context(), `SELECT EXISTS(SELECT FROM zip_pack_uploads WHERE state='pending' OR (state='uploading' AND touched_at > now() - interval '15 minutes'))`).Scan(&uploads)
	if err != nil {
		dbFail(w, err)
		return
	}
	if uploads {
		failCode(w, 409, "server_update_uploads_active")
		return
	}
	_, err = s.DB.Exec(r.Context(), `INSERT INTO audit_events(actor,action,target,request_id,reason) VALUES($1,'server.update.requested',$2,$3,$4)`,
		admin.ID, request.Version, w.Header().Get("X-Request-ID"), strings.TrimSpace(request.Reason))
	if err != nil {
		dbFail(w, err)
		return
	}
	// The installer owner runs a fixed updater outside the API container. A
	// hard link publishes the complete request without replacing another admin's.
	name := "panel-update-" + uuid.NewString()
	file, err := s.files.OpenFile(name, os.O_CREATE|os.O_EXCL|os.O_WRONLY, 0600)
	if err == nil {
		defer s.files.Remove(name)
		_, err = file.WriteString(request.Version + "\n")
		closeErr := file.Close()
		if err = errors.Join(err, closeErr); err == nil {
			err = s.files.Link(name, panelUpdateRequest)
		}
	}
	if errors.Is(err, os.ErrExist) {
		failCode(w, 409, "server_update_unavailable")
		return
	}
	if err != nil {
		fail(w, 503)
		return
	}
	w.WriteHeader(202)
}

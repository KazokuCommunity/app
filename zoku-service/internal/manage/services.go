package manage

import (
	"encoding/json"
	"regexp"
	"slices"
	"strings"
)

// Service adalah container Docker atau layanan sistem.
type Service struct {
	ID, Name, Label, Status string
	Kind                    string // docker, openrc, atau systemd
	Zoku, Running, Trouble  bool
	CPU, Memory             string
}

var zokuNames = map[string]string{
	"api": "API", "worker": "Worker", "edge": "Website dan HTTPS", "db": "PostgreSQL", "db-lan": "Akses database rumah",
}
var zokuOrder = []string{"API", "Worker", "Website dan HTTPS", "PostgreSQL", "Akses database rumah"}

func ParseContainers(out []byte) []Service {
	list := []Service{}
	for line := range strings.Lines(string(out)) {
		var c struct{ ID, Names, State, Status, Labels string }
		if json.Unmarshal([]byte(line), &c) != nil || c.ID == "" {
			continue
		}
		s := Service{ID: c.ID, Name: c.Names, Label: c.Names, Status: c.Status, Kind: "docker", Running: c.State == "running"}
		// Container yang berhenti dengan galat, macet, atau tidak sehat perlu perhatian.
		s.Trouble = strings.Contains(c.Status, "unhealthy") || c.State == "restarting" || c.State == "dead" ||
			c.State == "exited" && !strings.HasPrefix(c.Status, "Exited (0)")
		labels := "," + c.Labels + ","
		if strings.Contains(labels, ",com.docker.compose.project=zoku-install,") {
			s.Zoku = true
			_, rest, _ := strings.Cut(labels, ",com.docker.compose.service=")
			name, _, _ := strings.Cut(rest, ",")
			if label := zokuNames[name]; label != "" {
				s.Label = label
			}
		}
		list = append(list, s)
	}
	rank := func(s Service) int {
		if at := slices.Index(zokuOrder, s.Label); s.Zoku && at >= 0 {
			return at
		}
		return len(zokuOrder)
	}
	slices.SortStableFunc(list, func(a, b Service) int {
		if d := rank(a) - rank(b); d != 0 {
			return d
		}
		return strings.Compare(a.Name, b.Name)
	})
	return list
}

type Stats struct{ CPU, Memory string }

func ParseStats(out []byte) map[string]Stats {
	list := map[string]Stats{}
	for line := range strings.Lines(string(out)) {
		var s struct{ ID, CPUPerc, MemUsage string }
		if json.Unmarshal([]byte(line), &s) == nil && s.ID != "" {
			used, _, _ := strings.Cut(s.MemUsage, " / ")
			list[s.ID] = Stats{s.CPUPerc, used}
		}
	}
	return list
}

var openrcLine = regexp.MustCompile(`^\s+(\S+)\s+\[\s*([a-z]+)`)

func ParseOpenRC(out []byte) []Service {
	list, seen := []Service{}, map[string]bool{}
	for line := range strings.Lines(string(out)) {
		m := openrcLine.FindStringSubmatch(line)
		if m == nil || m[1] == "*" || seen[m[1]] {
			continue
		}
		seen[m[1]] = true
		list = append(list, Service{ID: m[1], Name: m[1], Label: m[1], Status: m[2], Kind: "openrc", Running: m[2] == "started", Trouble: m[2] == "crashed"})
	}
	return list
}

func ParseSystemd(out []byte) []Service {
	list := []Service{}
	for line := range strings.Lines(string(out)) {
		f := strings.Fields(line)
		if len(f) < 4 || f[1] != "loaded" {
			continue
		}
		name := strings.TrimSuffix(f[0], ".service")
		list = append(list, Service{ID: f[0], Name: name, Label: name, Status: f[3], Kind: "systemd", Running: f[2] == "active", Trouble: f[2] == "failed"})
	}
	return list
}

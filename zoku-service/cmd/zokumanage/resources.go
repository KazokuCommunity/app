package main

import (
	"fmt"
	"slices"
	"strconv"
	"strings"
	"time"

	"github.com/KazokuCommunity/app/zoku-service/internal/manage"
	tea "github.com/charmbracelet/bubbletea"
)

type resourcesPage struct {
	now      manage.Sample
	at       time.Time
	cpu      []float64
	history  []float64
	down, up uint64
	disks    []disk
	problem  error
}

type disk struct {
	name        string
	used, total uint64
}

type sampleMsg struct {
	sample manage.Sample
	at     time.Time
	disks  []disk
	err    error
}

func (a *app) loadSample() tea.Cmd {
	places := []disk{{name: "Sistem /"}}
	paths := []string{"/"}
	if a.install != nil {
		places, paths = append(places, disk{name: "Modpack dan installer"}), append(paths, a.install.Env["ZOKU_STORAGE_HOST_DIR"])
	}
	return func() tea.Msg {
		sample, err := manage.ReadSample("/proc")
		disks := []disk{}
		for i, place := range places {
			used, total, diskErr := manage.DiskUsage(paths[i])
			// Folder di disk yang sama tidak perlu tampil dua kali.
			if diskErr == nil && (i == 0 || len(disks) == 0 || total != disks[0].total) {
				disks = append(disks, disk{place.name, used, total})
			}
		}
		return sampleMsg{sample, time.Now(), disks, err}
	}
}

func (p *resourcesPage) receive(msg tea.Msg) tea.Cmd {
	m, ok := msg.(sampleMsg)
	if !ok {
		return nil
	}
	p.problem, p.disks = m.err, m.disks
	if !p.at.IsZero() {
		p.cpu = m.sample.CPUSince(p.now)
		if len(p.cpu) > 0 {
			p.history = append(p.history, p.cpu[0])
			p.history = p.history[max(0, len(p.history)-300):]
		}
		if seconds := m.at.Sub(p.at).Seconds(); seconds > 0 && m.sample.Received >= p.now.Received && m.sample.Sent >= p.now.Sent {
			p.down = uint64(float64(m.sample.Received-p.now.Received) / seconds)
			p.up = uint64(float64(m.sample.Sent-p.now.Sent) / seconds)
		}
	}
	p.now, p.at = m.sample, m.at
	return nil
}

func percent(used, total uint64) float64 {
	if total == 0 {
		return 0
	}
	return float64(used) / float64(total) * 100
}

func (p *resourcesPage) view(a *app) (string, string) {
	if p.problem != nil {
		return "  " + bad.Render("Sumber daya tidak bisa dibaca: "+p.problem.Error()), ""
	}
	if len(p.cpu) == 0 {
		return dim.Render("  Mengukur…"), ""
	}
	wide := max(10, min(40, a.width-52))
	meter := func(name string, value float64, detail string) string {
		return fmt.Sprintf("  %s %s %3.0f%%  %s", fit(name, 22), bar(value, wide), value, dim.Render(detail))
	}
	memory := p.now.MemoryTotal
	out := []string{
		meter("CPU", p.cpu[0], fmt.Sprintf("%d inti, beban %s", len(p.cpu)-1, p.now.Load)),
		"  " + fit("", 22) + " " + spark(p.history, wide),
		meter("RAM", percent(p.now.MemoryUsed, memory), manage.Bytes(p.now.MemoryUsed)+" dari "+manage.Bytes(memory)),
	}
	if p.now.SwapTotal > 0 {
		out = append(out, meter("Swap", percent(p.now.SwapUsed, p.now.SwapTotal), manage.Bytes(p.now.SwapUsed)+" dari "+manage.Bytes(p.now.SwapTotal)))
	}
	for _, d := range p.disks {
		out = append(out, meter("Disk "+d.name, percent(d.used, d.total), manage.Bytes(d.used)+" dari "+manage.Bytes(d.total)))
	}
	out = append(out, fmt.Sprintf("  %s ↓ %s/dtk   ↑ %s/dtk", fit("Jaringan", 22), manage.Bytes(p.down), manage.Bytes(p.up)), "")
	type usage struct {
		label, cpu, memory string
		value              float64
	}
	list := []usage{}
	for _, s := range a.services.list {
		if use, ok := a.services.stats[s.ID]; ok && s.Running {
			value, _ := strconv.ParseFloat(strings.TrimSuffix(use.CPU, "%"), 64)
			list = append(list, usage{s.Label, use.CPU, use.Memory, value})
		}
	}
	slices.SortStableFunc(list, func(x, y usage) int {
		switch {
		case x.value > y.value:
			return -1
		case x.value < y.value:
			return 1
		}
		return 0
	})
	rows := [][]string{}
	for _, u := range list {
		rows = append(rows, []string{u.label, u.cpu, u.memory})
	}
	if len(rows) > 0 {
		out = append(out, table([]column{{"Container, terberat di atas", 0}, {"CPU", 9}, {"RAM", 12}}, rows, -1, min(a.width, wide+52), a.bodyHeight()-len(out)))
	}
	return strings.Join(out, "\n"), "diperbarui tiap 2 detik"
}

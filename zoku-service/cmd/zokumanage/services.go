package main

import (
	"context"
	"fmt"
	"time"

	"github.com/KazokuCommunity/app/zoku-service/internal/manage"
	tea "github.com/charmbracelet/bubbletea"
)

type servicesPage struct {
	list             []manage.Service
	stats            map[string]manage.Stats
	selected         int
	err              error
	loading, measure bool
}

type (
	servicesMsg struct {
		list []manage.Service
		err  error
	}
	statsMsg map[string]manage.Stats
)

func (a *app) loadServices() tea.Cmd {
	if a.services.loading {
		return nil
	}
	a.services.loading = true
	return func() tea.Msg {
		ctx, cancel := context.WithTimeout(a.ctx, 15*time.Second)
		defer cancel()
		list, err := manage.Services(ctx)
		return servicesMsg{list, err}
	}
}

// loadStats terpisah karena docker stats perlu sekitar dua detik.
func (a *app) loadStats() tea.Cmd {
	if a.services.measure {
		return nil
	}
	a.services.measure = true
	return func() tea.Msg {
		ctx, cancel := context.WithTimeout(a.ctx, 20*time.Second)
		defer cancel()
		return statsMsg(manage.ContainerStats(ctx))
	}
}

func (p *servicesPage) receive(_ *app, msg tea.Msg) tea.Cmd {
	switch m := msg.(type) {
	case servicesMsg:
		chosen := p.chosen()
		p.loading, p.list, p.err = false, m.list, m.err
		p.selected = move(p.selected, 0, len(p.list))
		// Pilihan mengikuti layanannya walaupun urutan daftar berubah.
		for i, s := range p.list {
			if chosen != nil && s.ID == chosen.ID {
				p.selected = i
			}
		}
	case statsMsg:
		p.measure, p.stats = false, m
	}
	return nil
}

func (p *servicesPage) chosen() *manage.Service {
	if p.selected < 0 || p.selected >= len(p.list) {
		return nil
	}
	s := p.list[p.selected]
	return &s
}

func (p *servicesPage) key(a *app, name string) tea.Cmd {
	s := p.chosen()
	act := func(action, doing, done string) tea.Cmd {
		target := *s
		return a.work(doing+" "+target.Label, func(ctx context.Context) (string, error) {
			return target.Label + " " + done, manage.Act(ctx, target, action)
		}, a.loadServices)
	}
	ask := func(action, verb, doing, done string) tea.Cmd {
		a.confirm(verb+" "+s.Label+"?", consequence(*s, action), "", func(*app, string) tea.Cmd { return act(action, doing, done) })
		return nil
	}
	if s != nil {
		switch name {
		case "s":
			if s.Running {
				a.say(s.Label+" sudah menyala", nil)
				return nil
			}
			return act("start", "Menyalakan", "dinyalakan")
		case "x":
			if !s.Running {
				a.say(s.Label+" sudah mati", nil)
				return nil
			}
			return ask("stop", "Matikan", "Mematikan", "dimatikan")
		case "r":
			return ask("restart", "Mulai ulang", "Memulai ulang", "dimulai ulang")
		case "enter", "l":
			a.logs.choose(*s)
			return a.open(pageLogs)
		}
	}
	p.selected = navigate(name, p.selected, len(p.list), a.bodyHeight())
	return nil
}

// consequence menjelaskan akibatnya sebelum layanan penting diganggu.
func consequence(s manage.Service, action string) string {
	switch {
	case s.Kind != "docker" && (s.Name == "sshd" || s.Name == "ssh" || s.Name == "dropbear" || s.Name == "networking" || s.Name == "NetworkManager" || s.Name == "systemd-networkd"):
		return "Sambungan SSH Anda bisa terputus, dan server mungkin hanya bisa dibuka langsung dari layarnya."
	case s.Kind != "docker" && (s.Name == "docker" || s.Name == "containerd"):
		return "Semua container di server ini ikut berhenti, termasuk website, Panel, dan database."
	case s.Zoku && s.Label == "PostgreSQL":
		return "Website, Panel, dan launcher tidak bisa mengambil data selama database mati."
	case s.Zoku && s.Label == "API":
		return "Panel, unduhan, dan pembaruan launcher berhenti selama API mati."
	case s.Zoku && s.Label == "Website dan HTTPS":
		return "Semua domain Zoku tidak bisa dibuka selama layanan ini mati."
	case action == "restart":
		return "Layanan berhenti sebentar lalu menyala lagi."
	}
	return "Layanan ini berhenti sampai dinyalakan lagi."
}

func (p *servicesPage) view(a *app) (string, string) {
	keys := "s nyalakan   x matikan   r mulai ulang   Enter log"
	if len(p.list) == 0 {
		if p.err != nil {
			return "  " + bad.Render(p.err.Error()), keys
		}
		return dim.Render("  Membaca layanan…"), keys
	}
	rows, healthy, trouble := [][]string{}, 0, 0
	for _, s := range p.list {
		mark := dim.Render("○")
		switch {
		case s.Trouble:
			mark = bad.Render("●")
			trouble++
		case s.Running:
			mark = good.Render("●")
			healthy++
		}
		group := "Zoku"
		if !s.Zoku {
			group = map[string]string{"docker": "Docker"}[s.Kind]
			if group == "" {
				group = "Sistem"
			}
		}
		use := p.stats[s.ID]
		rows = append(rows, []string{mark, s.Label, group, s.Status, use.CPU, use.Memory})
	}
	head := fmt.Sprintf("  %s menyala", good.Render(fmt.Sprint(healthy)))
	if trouble > 0 {
		head += "   " + bad.Render(fmt.Sprintf("%d bermasalah", trouble))
	}
	if p.err != nil {
		head += "   " + bad.Render(p.err.Error())
	}
	if a.installErr != nil {
		head += "   " + bad.Render(a.installErr.Error())
	}
	// Di layar sempit nama layanan lebih penting daripada rincian statusnya.
	status := 28
	if a.width < 100 {
		status = 20
	}
	return head + "\n\n" + table([]column{{"", 1}, {"Layanan", 0}, {"Jenis", 7}, {"Status", status}, {"CPU", 7}, {"RAM", 10}}, rows, p.selected, a.width, a.bodyHeight()-2), keys
}

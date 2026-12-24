package main

import (
	"fmt"
	"strings"

	"github.com/KazokuCommunity/app/zoku-service/internal/manage"
	tea "github.com/charmbracelet/bubbletea"
)

type portsPage struct {
	list     []manage.Port
	selected int
	err      error
	loading  bool
}

type portsMsg struct {
	list []manage.Port
	err  error
}

func (a *app) loadPorts() tea.Cmd {
	if a.ports.loading {
		return nil
	}
	a.ports.loading = true
	return func() tea.Msg {
		list, err := manage.ReadPorts("/proc")
		return portsMsg{list, err}
	}
}

func (p *portsPage) receive(msg tea.Msg) tea.Cmd {
	if m, ok := msg.(portsMsg); ok {
		p.loading, p.list, p.err = false, m.list, m.err
		p.selected = move(p.selected, 0, len(p.list))
	}
	return nil
}

func (a *app) purpose(port manage.Port) string {
	if a.install != nil && a.install.LAN != nil && port.Number == a.install.LAN.Port {
		return "Database untuk jaringan rumah"
	}
	if a.install != nil && strings.HasSuffix(a.install.Env["ZOKU_TUNNEL"], fmt.Sprintf(":%d", port.Number)) {
		return "Website, Panel, API untuk Tunnel"
	}
	names := map[int]string{
		22: "SSH", 53: "DNS", 68: "DHCP", 80: "HTTP, dialihkan ke HTTPS", 123: "Waktu (NTP)", 443: "HTTPS: website, Panel, API",
		2019: "Pengaturan Caddy", 3306: "MySQL", 5432: "PostgreSQL", 8080: "API Zoku", 25565: "Server Minecraft", 55432: "PostgreSQL Zoku",
	}
	return names[port.Number]
}

func (p *portsPage) view(a *app) (string, string) {
	if p.err != nil {
		return "  " + bad.Render("Port tidak bisa dibaca: "+p.err.Error()), ""
	}
	rows, open := [][]string{}, 0
	for _, port := range p.list {
		reach := dim.Render("server ini")
		if !port.Local {
			reach = accent.Render("jaringan")
			open++
		}
		process := port.Process
		if process == "" {
			process = dim.Render("tidak terbaca")
		}
		rows = append(rows, []string{fmt.Sprint(port.Number), port.Proto, reach, port.Address, process, a.purpose(port)})
	}
	head := fmt.Sprintf("  %d port menerima koneksi, %s bisa dijangkau dari jaringan.", len(p.list), accent.Render(fmt.Sprint(open)))
	return head + "\n\n" + table([]column{{"Port", 6}, {"Jenis", 5}, {"Terbuka untuk", 13}, {"Alamat", 18}, {"Program", 16}, {"Kegunaan", 0}}, rows, p.selected, a.width, a.bodyHeight()-2), "↑ ↓ pilih"
}

package main

import (
	"errors"
	"strings"
	"testing"

	"github.com/KazokuCommunity/app/zoku-service/internal/manage"
	"github.com/KazokuCommunity/app/zoku-service/internal/release"
	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
)

func testApp(t *testing.T, width, height int) *app {
	t.Helper()
	a := newApp(t.Context(), &manage.Install{Dir: "/x", LocalDB: true, Env: map[string]string{}, DatabaseURL: "postgres://a:b@127.0.0.1:1/zoku"}, nil)
	a.Update(tea.WindowSizeMsg{Width: width, Height: height})
	a.Update(servicesMsg{list: []manage.Service{
		{ID: "1", Label: "API", Zoku: true, Kind: "docker", Running: true, Status: "Up 3 hours"},
		{ID: "2", Label: "PostgreSQL", Zoku: true, Kind: "docker", Trouble: true, Status: "Exited (1) 2 minutes ago"},
	}})
	return a
}

func press(a *app, text string) {
	key := tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune(text)}
	switch text {
	case "enter":
		key = tea.KeyMsg{Type: tea.KeyEnter}
	case "esc":
		key = tea.KeyMsg{Type: tea.KeyEsc}
	case "down":
		key = tea.KeyMsg{Type: tea.KeyDown}
	}
	a.Update(key)
}

func TestLayarSelaluPasUkuran(t *testing.T) {
	for _, size := range [][2]int{{60, 16}, {80, 24}, {200, 60}} {
		a := testApp(t, size[0], size[1])
		for _, page := range []string{"1", "2", "3", "4", "5", "6", "7"} {
			press(a, page)
			lines := strings.Split(a.View(), "\n")
			if len(lines) > size[1] {
				t.Fatalf("halaman %s: %d baris di layar %v", page, len(lines), size)
			}
			for _, line := range lines {
				if ansi.StringWidth(line) > size[0] {
					t.Fatalf("halaman %s melebihi lebar %d: %q", page, size[0], ansi.Strip(line))
				}
			}
		}
	}
}

func TestMematikanLayananPerluPersetujuan(t *testing.T) {
	a := testApp(t, 100, 30)
	press(a, "x")
	if a.prompt == nil || a.busy != "" || !strings.Contains(a.View(), "Matikan API?") {
		t.Fatal("harus bertanya dulu")
	}
	press(a, "esc")
	if a.prompt != nil || a.busy != "" {
		t.Fatal("batal harus tidak melakukan apa-apa")
	}
	press(a, "x")
	press(a, "enter")
	if a.busy == "" {
		t.Fatal("persetujuan harus menjalankan pekerjaan")
	}
	a.Update(doneMsg{err: errors.New("gagal\nsekali")})
	if a.busy != "" || !a.noticeBad || !strings.Contains(a.View(), "gagal; sekali") {
		t.Fatal(a.notice)
	}
}

func TestPemulihanPerluMengetikKata(t *testing.T) {
	a := testApp(t, 100, 30)
	press(a, "5")
	press(a, "p")
	a.Update(backupsMsg{{Name: "zoku-1.dump"}})
	press(a, "enter")
	press(a, "enter")
	if a.prompt == nil || a.busy != "" {
		t.Fatal("Enter saja tidak boleh memulihkan")
	}
	press(a, "PULIHKAN")
	press(a, "enter")
	if a.busy == "" {
		t.Fatal("kata yang benar harus diterima")
	}
}

func TestSQLMenerimaKataYangMiripNamaTombol(t *testing.T) {
	a := testApp(t, 100, 30)
	press(a, "5")
	press(a, "e")
	for _, word := range []string{"delete", "end", "q", "1", "enter lagi"} {
		a.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune(word)})
	}
	if got := a.database.editor.Value(); got != "deleteendq1enter lagi" || a.page != pageDatabase {
		t.Fatalf("%q", got)
	}
}

func TestLogDijedaTidakBergeser(t *testing.T) {
	a := testApp(t, 100, 20)
	press(a, "2")
	run := a.logs.run
	lines := []string{}
	for i := range 100 {
		lines = append(lines, "baris "+string(rune('A'+i%26)))
	}
	source := make(chan string)
	a.Update(logMsg{run: run, lines: lines, source: source})
	a.logs.back = 10
	before := a.View()
	a.Update(logMsg{run: run, lines: []string{"baru", "ERROR baru"}, source: source})
	if a.logs.back != 12 || strings.Contains(a.View(), "ERROR baru") || !strings.Contains(before, "dijeda") {
		t.Fatalf("jeda bergeser: %d", a.logs.back)
	}
	a.Update(logMsg{run: run - 1, lines: []string{"layanan lama"}, source: source})
	if len(a.logs.lines) != 102 {
		t.Fatal("log layanan sebelumnya ikut masuk")
	}
}

func fill(a *app, text string) {
	a.prompt.input.SetValue(text)
	press(a, "enter")
}

func TestAdminPertamaLewatIsian(t *testing.T) {
	a := testApp(t, 100, 30)
	press(a, "6")
	a.Update(adminsMsg{list: []release.OperatorAccount{{ID: "1", Username: "pemain", Email: "p@example.net", Active: true}}})
	if !strings.Contains(a.View(), "Belum ada admin") {
		t.Fatal(ansi.Strip(a.View()))
	}
	press(a, "t")
	fill(a, "pemilik")
	fill(a, "pemilik@example.net")
	fill(a, "rahasia-88")
	if view := ansi.Strip(a.View()); strings.Contains(view, "rahasia-88") {
		t.Fatal("kata sandi terlihat")
	}
	fill(a, "rahasia-89")
	if a.busy != "" || !a.noticeBad {
		t.Fatal("kata sandi yang berbeda diterima")
	}
	press(a, "t")
	fill(a, "pemain")
	if a.prompt == nil || !strings.Contains(a.prompt.title, "Jadikan pemain admin") || !strings.Contains(a.prompt.text, "p@example.net") {
		t.Fatal("akun lama harus dipakai, bukan dibuat baru")
	}
	press(a, "enter")
	if a.busy == "" {
		t.Fatal("belum berjalan")
	}
	a.Update(secretMsg{username: "pemain", secret: "KUNCIRAHASIA"})
	// Tombol yang tidak sengaja tertekan tidak menghilangkan kunci.
	press(a, "x")
	if !strings.Contains(a.View(), "KUNCIRAHASIA") {
		t.Fatal("kunci tidak tampil")
	}
	a.Update(tea.WindowSizeMsg{Width: 100, Height: 45})
	if !strings.Contains(a.View(), "█") {
		t.Fatal("kode QR tidak tampil setelah terminal diperbesar")
	}
	press(a, "enter")
	if strings.Contains(a.View(), "KUNCIRAHASIA") {
		t.Fatal("kunci masih tampil")
	}
}

func TestKonfigurasiDisimpanSetelahDisetujui(t *testing.T) {
	a := testApp(t, 100, 60)
	press(a, "7")
	saved := manage.Settings{Website: true, Panel: true, Service: true, WebHost: "zokuy.net", PanelHost: "panel.zokuy.net", APIHost: "api.zokuy.net", HTTPS: manage.HTTPSTunnel, TunnelPort: 8100, TunnelLocal: true, Sender: "z@gmail.com", AppPassword: "sangat-rahasia"}
	a.Update(settingsMsg{settings: saved})
	view := ansi.Strip(a.View())
	for _, text := range []string{"zokuy.net", "Cloudflare Tunnel", "localhost:8100", "z@gmail.com", "Alamat server Minecraft", "Nama database"} {
		if !strings.Contains(view, text) {
			t.Fatalf("%q tidak ada:\n%s", text, view)
		}
	}
	if strings.Contains(view, "sangat-rahasia") {
		t.Fatal("App Password terlihat")
	}
	for range 5 {
		press(a, "down")
	}
	press(a, "enter")
	if a.prompt == nil || !strings.Contains(a.prompt.title, "Domain API") {
		t.Fatalf("%+v", a.prompt)
	}
	fill(a, "https://salah")
	if !a.noticeBad || a.settings.dirty() {
		t.Fatal("domain salah diterima")
	}
	press(a, "enter")
	fill(a, "API2.zokuy.net")
	if !a.settings.dirty() || a.busy != "" || !strings.Contains(a.View(), "belum diterapkan") {
		t.Fatal(ansi.Strip(a.View()))
	}
	// Pindah halaman tidak menghilangkan isian.
	press(a, "1")
	press(a, "7")
	a.Update(settingsMsg{settings: saved})
	if a.settings.draft.APIHost != "api2.zokuy.net" {
		t.Fatal("isian hilang")
	}
	press(a, "s")
	if a.prompt == nil || !strings.Contains(a.prompt.text, "launcher") {
		t.Fatal("akibat mengganti domain API harus dijelaskan")
	}
	press(a, "enter")
	if a.busy == "" {
		t.Fatal("belum diterapkan")
	}
	a.Update(appliedMsg{install: a.install, err: errors.New("Caddy ditolak")})
	a.Update(settingsMsg{settings: saved})
	if a.settings.draft.APIHost != "api2.zokuy.net" || !a.noticeBad {
		t.Fatal("setelah gagal, isian harus tetap ada untuk diperbaiki")
	}
	press(a, "z")
	if a.settings.dirty() {
		t.Fatal("batal tidak bekerja")
	}
}

func TestLoginDatabaseTersembunyi(t *testing.T) {
	a := testApp(t, 100, 30)
	press(a, "5")
	press(a, "l")
	if view := ansi.Strip(a.View()); !strings.Contains(view, "Akun aplikasi") || strings.Contains(view, "Kata sandi      b") {
		t.Fatal(view)
	}
	press(a, "v")
	if view := ansi.Strip(a.View()); !strings.Contains(view, "Kata sandi      b") {
		t.Fatal(view)
	}
}

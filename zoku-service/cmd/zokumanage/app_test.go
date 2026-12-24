package main

import (
	"errors"
	"strings"
	"testing"

	"github.com/KazokuCommunity/app/zoku-service/internal/manage"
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
		for _, page := range []string{"1", "2", "3", "4", "5"} {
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

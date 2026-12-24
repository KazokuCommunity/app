package main

import (
	"context"
	"fmt"
	"os"
	"strings"
	"time"

	"github.com/KazokuCommunity/app/zoku-service/internal/manage"
	"github.com/charmbracelet/bubbles/textinput"
	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/lipgloss"
)

type page int

const (
	pageServices page = iota
	pageLogs
	pagePorts
	pageResources
	pageDatabase
	pageAdmin
	pageSettings
)

var pageNames = []string{"Layanan", "Log", "Port", "Sumber daya", "Database", "Admin", "Konfigurasi"}

type app struct {
	ctx           context.Context
	install       *manage.Install
	installErr    error
	page          page
	width, height int
	notice        string
	noticeBad     bool
	busy          string
	help          bool
	prompt        *prompt

	services  servicesPage
	logs      logsPage
	ports     portsPage
	resources resourcesPage
	database  databasePage
	admin     adminPage
	settings  settingsPage
}

// prompt meminta persetujuan; word berarti kata yang harus diketik.
type prompt struct {
	title, text, word string
	input             textinput.Model
	accept            func(*app, string) tea.Cmd
	asks              bool // meminta isian, bukan kata tertentu
	optional          bool // isian boleh kosong
}

type (
	tickMsg time.Time
	doneMsg struct {
		text string
		err  error
		then tea.Cmd
	}
)

func newApp(ctx context.Context, install *manage.Install, err error) *app {
	a := &app{ctx: ctx, install: install, installErr: err}
	a.logs.init()
	a.database.init()
	return a
}

func tick() tea.Cmd { return tea.Tick(2*time.Second, func(t time.Time) tea.Msg { return tickMsg(t) }) }

func (a *app) Init() tea.Cmd {
	return tea.Batch(tick(), a.loadServices(), a.loadStats(), a.loadSample(), a.open(a.page))
}

func (a *app) say(text string, err error) {
	a.notice, a.noticeBad = text, err != nil
	if err != nil {
		a.notice = strings.ReplaceAll(err.Error(), "\n", "; ")
	}
}

// work menjalankan satu pekerjaan; tindakan lain menunggu sampai selesai.
func (a *app) work(label string, task func(context.Context) (string, error), then func() tea.Cmd) tea.Cmd {
	if a.busy != "" {
		a.say("Tunggu dulu: "+a.busy, nil)
		return nil
	}
	a.busy, a.notice = label, ""
	return func() tea.Msg {
		ctx, cancel := context.WithTimeout(a.ctx, 30*time.Minute)
		defer cancel()
		text, err := task(ctx)
		done := doneMsg{text: text, err: err}
		if then != nil {
			done.then = then()
		}
		return done
	}
}

func (a *app) confirm(title, text, word string, accept func(*app, string) tea.Cmd) {
	a.prompt = &prompt{title: title, text: text, word: word, accept: accept}
	if word != "" {
		a.prompt.input = field("ketik " + word)
	}
}

// askSecret meminta isian yang tidak ditampilkan.
func (a *app) askSecret(title, text string, optional bool, accept func(*app, string) tea.Cmd) {
	a.askFor(title, text, "", accept)
	a.prompt.optional = optional
	a.prompt.input.EchoMode, a.prompt.input.EchoCharacter = textinput.EchoPassword, '•'
}

func (a *app) askFor(title, text, value string, accept func(*app, string) tea.Cmd) {
	a.prompt = &prompt{title: title, text: text, asks: true, input: field(""), accept: accept}
	a.prompt.input.SetValue(value)
	a.prompt.input.CursorEnd()
}

func field(placeholder string) textinput.Model {
	input := textinput.New()
	input.Placeholder, input.Prompt, input.CharLimit = placeholder, "› ", 200
	input.Focus()
	return input
}

func (a *app) open(next page) tea.Cmd {
	a.page, a.notice = next, ""
	switch next {
	case pageServices:
		return a.loadServices()
	case pageLogs:
		return a.logs.start(a)
	case pagePorts:
		return a.loadPorts()
	case pageDatabase:
		return a.loadDatabase()
	case pageAdmin:
		return a.loadAdmins()
	case pageSettings:
		return a.loadSettings()
	}
	return nil
}

func (a *app) Update(msg tea.Msg) (tea.Model, tea.Cmd) {
	switch m := msg.(type) {
	case tea.WindowSizeMsg:
		a.width, a.height = m.Width, m.Height
		a.database.editor.SetWidth(max(20, m.Width-4))
		return a, nil
	case tickMsg:
		commands := []tea.Cmd{tick(), a.loadSample()}
		switch a.page {
		case pageServices, pageResources:
			commands = append(commands, a.loadServices(), a.loadStats())
		case pagePorts:
			commands = append(commands, a.loadPorts())
		}
		return a, tea.Batch(commands...)
	case doneMsg:
		a.busy = ""
		a.say(m.text, m.err)
		return a, m.then
	case tea.KeyMsg:
		// Lewat SSH beberapa huruf bisa tiba sekaligus, dan "end" atau "delete" akan
		// terbaca sebagai nama tombol. Tempelan tetap utuh.
		if m.Type == tea.KeyRunes && len(m.Runes) > 1 && !m.Paste {
			commands := []tea.Cmd{}
			for _, r := range m.Runes {
				commands = append(commands, a.key(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{r}, Alt: m.Alt}))
			}
			return a, tea.Batch(commands...)
		}
		return a, a.key(m)
	case tea.MouseMsg:
		return a, nil
	}
	return a, tea.Batch(a.services.receive(a, msg), a.logs.receive(a, msg), a.ports.receive(msg), a.resources.receive(msg), a.database.receive(a, msg), a.admin.receive(a, msg), a.settings.receive(a, msg))
}

func (a *app) key(k tea.KeyMsg) tea.Cmd {
	name := k.String()
	if name == "ctrl+c" {
		a.logs.stop()
		return tea.Quit
	}
	if p := a.prompt; p != nil {
		switch name {
		case "esc", "n":
			if name == "n" && (p.word != "" || p.asks) {
				break
			}
			a.prompt = nil
			return nil
		case "enter", "y":
			if name == "y" && (p.word != "" || p.asks) {
				break
			}
			value := strings.TrimSpace(p.input.Value())
			if p.word != "" && value != p.word || p.asks && value == "" && !p.optional {
				return nil
			}
			a.prompt = nil
			return p.accept(a, value)
		}
		if p.word == "" && !p.asks {
			return nil
		}
		var cmd tea.Cmd
		p.input, cmd = p.input.Update(k)
		return cmd
	}
	if a.help {
		a.help = false
		return nil
	}
	// Kolom teks menerima semua huruf, termasuk q dan angka.
	if a.page == pageLogs && a.logs.typing {
		return a.logs.key(a, k)
	}
	if a.page == pageDatabase && a.database.mode == modeSQL {
		return a.database.key(a, k)
	}
	switch name {
	case "q":
		a.logs.stop()
		return tea.Quit
	case "?":
		a.help = true
		return nil
	case "1", "2", "3", "4", "5", "6", "7":
		return a.open(page(name[0] - '1'))
	case "tab":
		return a.open((a.page + 1) % page(len(pageNames)))
	case "shift+tab":
		return a.open((a.page + page(len(pageNames)) - 1) % page(len(pageNames)))
	}
	switch a.page {
	case pageServices:
		return a.services.key(a, name)
	case pageLogs:
		return a.logs.key(a, k)
	case pagePorts:
		a.ports.selected = navigate(name, a.ports.selected, len(a.ports.list), a.bodyHeight())
	case pageDatabase:
		return a.database.key(a, k)
	case pageAdmin:
		return a.admin.key(a, name)
	case pageSettings:
		return a.settings.key(a, name)
	}
	return nil
}

// navigate menangani tombol pindah baris yang sama di semua daftar.
func navigate(key string, selected, count, height int) int {
	switch key {
	case "up", "k":
		return move(selected, -1, count)
	case "down", "j":
		return move(selected, 1, count)
	case "pgup":
		return move(selected, -height+2, count)
	case "pgdown":
		return move(selected, height-2, count)
	case "home":
		return 0
	case "end":
		return max(0, count-1)
	}
	return move(selected, 0, count)
}

func (a *app) bodyHeight() int { return max(3, a.height-6) }

func (a *app) View() string {
	if a.width < 60 || a.height < 16 {
		return "Perbesar terminal: perlu minimal 60 x 16."
	}
	host, _ := os.Hostname()
	title := accent.Render("⛩  zokuManage") + dim.Render("  "+host)
	if up := a.resources.now.Uptime; up > 0 {
		title += dim.Render("  menyala " + manage.Duration(up))
	}
	tabs, room := []string{}, len(pageNames)
	for _, name := range pageNames {
		room += len(name) + 4
	}
	for i, name := range pageNames {
		text := fmt.Sprintf(" %d %s ", i+1, name)
		if room > a.width && page(i) != a.page {
			// Di layar sempit hanya halaman yang terbuka yang ditulis lengkap.
			text = fmt.Sprintf(" %d %s ", i+1, name[:3])
		}
		if page(i) == a.page {
			tabs = append(tabs, current.Render(text))
		} else {
			tabs = append(tabs, dim.Render(text))
		}
	}
	var body, keys string
	switch a.page {
	case pageServices:
		body, keys = a.services.view(a)
	case pageLogs:
		body, keys = a.logs.view(a)
	case pagePorts:
		body, keys = a.ports.view(a)
	case pageResources:
		body, keys = a.resources.view(a)
	case pageDatabase:
		body, keys = a.database.view(a)
	case pageAdmin:
		body, keys = a.admin.view(a)
	case pageSettings:
		body, keys = a.settings.view(a)
	}
	if a.help {
		body, keys = box.Render(helpText), "tombol apa saja menutup"
	}
	if p := a.prompt; p != nil {
		text := strong.Render(p.title) + "\n\n" + lipgloss.NewStyle().Width(min(64, a.width-10)).Render(p.text)
		keys = "Enter ya   Esc batal"
		if p.word != "" || p.asks {
			text += "\n\n" + p.input.View()
			keys = "Enter lanjut   Esc batal"
		}
		body = box.Render(text)
	}
	status := dim.Render(" " + keys + "   ? bantuan   q keluar")
	if a.page == pageDatabase && a.database.mode == modeSQL || a.logs.typing && a.page == pageLogs {
		status = dim.Render(" " + keys)
	}
	message := ""
	if a.page == pageAdmin && a.admin.secret != "" {
		status = dim.Render(" " + keys)
	}
	switch {
	case a.busy != "":
		message = accent.Render(" " + a.busy + "…")
	case a.notice != "" && a.noticeBad:
		message = bad.Render(" ✖ " + a.notice)
	case a.notice != "":
		message = good.Render(" ✔ " + a.notice)
	}
	lines := strings.Split(body, "\n")
	height := a.bodyHeight()
	if len(lines) > height {
		lines = lines[:height]
	}
	for len(lines) < height {
		lines = append(lines, "")
	}
	out := append([]string{" " + title, " " + strings.Join(tabs, " "), ""}, lines...)
	out = append(out, message, status)
	for i := range out {
		out[i] = strings.TrimRight(fit(out[i], a.width), " ")
	}
	return strings.Join(out, "\n")
}

const helpText = `1-7 atau Tab   pindah halaman
↑ ↓            pilih baris, PgUp/PgDn lompat

Layanan        s nyalakan   x matikan   r mulai ulang   Enter lihat log
Log            ← → ganti layanan   / saring   f ikuti baris terbaru
Database       Enter buka tabel   e tulis SQL   F2 izinkan perubahan
               b cadangkan   p pulihkan   l login database (HeidiSQL)
Admin          t tambah   Enter jadikan admin   g kunci baru   p kata sandi
Konfigurasi    Enter ubah   s simpan dan terapkan   z batalkan

Perintah tanpa layar: zokuManage backup, lan on, lan off
Buka langsung: zokuManage admin, zokuManage config`

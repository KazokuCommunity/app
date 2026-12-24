package main

import (
	"context"
	"fmt"
	"regexp"
	"strings"
	"time"

	"github.com/KazokuCommunity/app/zoku-service/internal/manage"
	"github.com/charmbracelet/bubbles/textinput"
	tea "github.com/charmbracelet/bubbletea"
)

const keptLines = 5000

type logsPage struct {
	target *manage.Service
	lines  []string
	filter textinput.Model
	typing bool
	// back adalah jarak dari baris terbaru; 0 berarti mengikuti.
	back   int
	run    int
	cancel context.CancelFunc
	ended  bool
}

type logMsg struct {
	run    int
	lines  []string
	source <-chan string
	ended  bool
	err    error
}

func (p *logsPage) init() {
	p.filter = field("kata yang dicari")
	p.filter.Blur()
}

func (p *logsPage) choose(s manage.Service) {
	if p.target == nil || p.target.ID != s.ID {
		p.stop()
		p.target = &s
	}
}

func (p *logsPage) stop() {
	if p.cancel != nil {
		p.cancel()
	}
	p.cancel = nil
}

func (p *logsPage) start(a *app) tea.Cmd {
	if p.target == nil {
		if s := a.services.chosen(); s != nil {
			p.target = s
		} else {
			return nil
		}
	}
	if p.cancel != nil && !p.ended {
		return nil
	}
	p.stop()
	p.run++
	p.lines, p.back, p.ended = nil, 0, false
	ctx, cancel := context.WithCancel(a.ctx)
	p.cancel = cancel
	run, target, source := p.run, *p.target, make(chan string, 256)
	return func() tea.Msg {
		if err := manage.Follow(ctx, target, source); err != nil {
			return logMsg{run: run, ended: true, err: err}
		}
		return next(run, source)
	}
}

// next mengumpulkan baris yang datang bersamaan supaya layar tidak digambar per baris.
func next(run int, source <-chan string) tea.Msg {
	line, open := <-source
	if !open {
		return logMsg{run: run, ended: true}
	}
	batch := []string{line}
	timeout := time.After(80 * time.Millisecond)
	for len(batch) < 1000 {
		select {
		case line, open = <-source:
			if !open {
				return logMsg{run: run, lines: batch, ended: true}
			}
			batch = append(batch, line)
		case <-timeout:
			return logMsg{run: run, lines: batch, source: source}
		}
	}
	return logMsg{run: run, lines: batch, source: source}
}

func (p *logsPage) receive(a *app, msg tea.Msg) tea.Cmd {
	m, ok := msg.(logMsg)
	if !ok || m.run != p.run {
		return nil
	}
	if p.back > 0 {
		// Tampilan tidak bergeser saat admin sedang membaca baris lama.
		p.back += len(p.match(m.lines))
	}
	p.lines = append(p.lines, m.lines...)
	if extra := len(p.lines) - keptLines; extra > 0 {
		p.lines = append([]string(nil), p.lines[extra:]...)
	}
	p.ended = m.ended
	if m.err != nil {
		a.say("", m.err)
	}
	if m.ended {
		return nil
	}
	return func() tea.Msg { return next(m.run, m.source) }
}

func (p *logsPage) match(lines []string) []string {
	word := strings.ToLower(strings.TrimSpace(p.filter.Value()))
	if word == "" {
		return lines
	}
	found := []string{}
	for _, line := range lines {
		if strings.Contains(strings.ToLower(line), word) {
			found = append(found, line)
		}
	}
	return found
}

func (p *logsPage) key(a *app, k tea.KeyMsg) tea.Cmd {
	if p.typing {
		switch k.String() {
		case "esc":
			p.filter.SetValue("")
			fallthrough
		case "enter":
			p.typing = false
			p.filter.Blur()
			return nil
		}
		var cmd tea.Cmd
		p.filter, cmd = p.filter.Update(k)
		p.back = 0
		return cmd
	}
	page := a.bodyHeight() - 4
	limit := max(0, len(p.match(p.lines))-page)
	switch k.String() {
	case "up", "k":
		p.back = min(limit, p.back+1)
	case "down", "j":
		p.back = max(0, p.back-1)
	case "pgup":
		p.back = min(limit, p.back+page)
	case "pgdown":
		p.back = max(0, p.back-page)
	case "home":
		p.back = limit
	case "f", "end":
		p.back = 0
	case "/":
		p.typing = true
		p.filter.Focus()
		return textinput.Blink
	case "esc":
		p.filter.SetValue("")
	case "left", "right":
		list := a.services.list
		if len(list) == 0 {
			return nil
		}
		at, step := 0, 1
		if k.String() == "left" {
			step = len(list) - 1
		}
		for i, s := range list {
			if p.target != nil && s.ID == p.target.ID {
				at = (i + step) % len(list)
			}
		}
		p.choose(list[at])
		return p.start(a)
	}
	return nil
}

var (
	failure = regexp.MustCompile(`(?i)\b(error|fatal|panic|gagal|exception|failed)\b|"level":"error"`)
	caution = regexp.MustCompile(`(?i)\b(warn|warning)\b`)
)

func (p *logsPage) view(a *app) (string, string) {
	keys := "← → layanan   / saring   ↑ ↓ gulir   f terbaru"
	if p.typing {
		keys = "Enter pakai   Esc hapus saringan"
	}
	if p.target == nil {
		return dim.Render("  Pilih layanan di halaman Layanan, lalu tekan Enter."), keys
	}
	lines := p.match(p.lines)
	height := a.bodyHeight() - 3
	end := max(0, len(lines)-p.back)
	start := max(0, end-height)
	head := "  " + strong.Render(p.target.Label)
	switch {
	case p.back > 0:
		head += accent.Render(fmt.Sprintf("   dijeda, %d baris lebih baru di bawah", p.back))
	case p.ended:
		head += dim.Render("   log berakhir")
	default:
		head += good.Render("   mengikuti")
	}
	if p.typing || p.filter.Value() != "" {
		head += "   " + p.filter.View() + dim.Render(fmt.Sprintf(" %d cocok", len(lines)))
	}
	out := []string{head, ""}
	for _, line := range lines[start:end] {
		switch {
		case failure.MatchString(line):
			line = bad.Render(line)
		case caution.MatchString(line):
			line = accent.Render(line)
		}
		out = append(out, "  "+fit(line, a.width-3))
	}
	if len(lines) == 0 {
		out = append(out, dim.Render("  Belum ada baris log."))
	}
	return strings.Join(out, "\n"), keys
}

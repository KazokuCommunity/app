package main

import (
	"strconv"
	"strings"

	"github.com/charmbracelet/lipgloss"
	"github.com/charmbracelet/x/ansi"
)

// Warna mengikuti website dan Panel.
var (
	lantern = lipgloss.Color("#ff9a3d")
	muted   = lipgloss.Color("#9d8f9f")
	leaf    = lipgloss.Color("#6fcf97")
	torii   = lipgloss.Color("#ff7b6b")
	rule    = lipgloss.Color("#43364a")

	accent  = lipgloss.NewStyle().Foreground(lantern).Bold(true)
	dim     = lipgloss.NewStyle().Foreground(muted)
	good    = lipgloss.NewStyle().Foreground(leaf)
	bad     = lipgloss.NewStyle().Foreground(torii)
	strong  = lipgloss.NewStyle().Bold(true)
	current = lipgloss.NewStyle().Foreground(lipgloss.Color("#241303")).Background(lipgloss.Color("#ff9a3d")).Bold(true)
	box     = lipgloss.NewStyle().Border(lipgloss.RoundedBorder()).BorderForeground(lantern).Padding(1, 2)
)

func fit(text string, width int) string {
	if width < 1 {
		return ""
	}
	text = ansi.Truncate(text, width, "…")
	return text + strings.Repeat(" ", max(0, width-ansi.StringWidth(text)))
}

type column struct {
	title string
	width int // 0 berarti mengisi sisa lebar
}

// table menggambar judul dan baris yang terlihat, dengan baris terpilih disorot.
func table(columns []column, rows [][]string, selected, width, height int) string {
	free, flexible := width-2, 0
	for _, c := range columns {
		free -= c.width + 2
		if c.width == 0 {
			flexible++
		}
	}
	line := func(cells []string) string {
		parts := []string{}
		for i, c := range columns {
			w := c.width
			if w == 0 {
				w = max(8, free/max(1, flexible))
			}
			text := ""
			if i < len(cells) {
				text = cells[i]
			}
			parts = append(parts, fit(text, w))
		}
		return strings.Join(parts, "  ")
	}
	titles := []string{}
	for _, c := range columns {
		titles = append(titles, c.title)
	}
	out := []string{dim.Render("  " + line(titles))}
	height = max(1, height-1)
	start := scrollStart(selected, len(rows), height)
	for i := start; i < min(len(rows), start+height); i++ {
		if i == selected {
			out = append(out, current.Render(fit("› "+line(plain(rows[i])), width)))
		} else {
			out = append(out, "  "+line(rows[i]))
		}
	}
	return strings.Join(out, "\n")
}

// plain membuang warna supaya sorotan baris terpilih tidak terputus.
func plain(cells []string) []string {
	out := make([]string, len(cells))
	for i, cell := range cells {
		out[i] = ansi.Strip(cell)
	}
	return out
}

func scrollStart(selected, count, height int) int {
	return max(0, min(selected-height/2, count-height))
}

func bar(percent float64, width int) string {
	filled := int(percent / 100 * float64(width))
	if percent > 0 && filled == 0 {
		filled = 1
	}
	filled = max(0, min(width, filled))
	style := good
	switch {
	case percent >= 90:
		style = bad
	case percent >= 70:
		style = accent
	}
	return style.Render(strings.Repeat("█", filled)) + lipgloss.NewStyle().Foreground(rule).Render(strings.Repeat("░", width-filled))
}

func spark(values []float64, width int) string {
	marks := []rune("▁▂▃▄▅▆▇█")
	if len(values) > width {
		values = values[len(values)-width:]
	}
	var out strings.Builder
	for _, v := range values {
		out.WriteRune(marks[max(0, min(len(marks)-1, int(v/100*float64(len(marks)))))])
	}
	return accent.Render(out.String())
}

func move(selected, step, count int) int { return max(0, min(count-1, selected+step)) }

func plural(count int, noun string) string { return strconv.Itoa(count) + " " + noun }

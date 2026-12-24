package main

import (
	"context"
	"fmt"
	"net/url"
	"strconv"
	"strings"
	"time"

	"github.com/KazokuCommunity/app/zoku-service/internal/manage"
	"github.com/charmbracelet/bubbles/textarea"
	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
)

type databaseMode int

const (
	modeTables databaseMode = iota
	modeRows
	modeRow
	modeSQL
	modeResult
	modeBackups
	modeLAN
)

type databasePage struct {
	mode     databaseMode
	info     manage.DatabaseInfo
	err      error
	loading  bool
	selected int
	write    bool

	table  manage.Table
	number int
	result manage.Result
	row    int
	shift  int
	from   databaseMode

	editor textarea.Model
	backup int
	list   []manage.Backup

	homes    []manage.Home
	password string
}

type (
	databaseMsg struct {
		info manage.DatabaseInfo
		err  error
	}
	resultMsg struct {
		result manage.Result
		err    error
		mode   databaseMode
		number int
		took   time.Duration
	}
	// install berisi keadaan setelah akses rumah diubah.
	lanMsg struct {
		install        *manage.Install
		password, text string
		err            error
	}
)

func (d *databasePage) init() {
	d.editor = textarea.New()
	d.editor.Placeholder = "SELECT * FROM accounts;"
	d.editor.ShowLineNumbers = false
	d.editor.CharLimit = 20000
	d.editor.SetHeight(8)
	d.editor.KeyMap.InsertNewline.SetKeys("enter")
}

func databaseName(install *manage.Install) string {
	if u, err := url.Parse(install.DatabaseURL); err == nil {
		return strings.TrimPrefix(u.Path, "/")
	}
	return ""
}

func (a *app) loadDatabase() tea.Cmd {
	if a.install == nil || a.database.loading {
		return nil
	}
	a.database.loading = true
	dsn := a.install.DatabaseURL
	return func() tea.Msg {
		ctx, cancel := context.WithTimeout(a.ctx, 15*time.Second)
		defer cancel()
		db, err := manage.OpenDatabase(ctx, dsn, false)
		if err != nil {
			return databaseMsg{err: err}
		}
		defer db.Close()
		info, err := db.Info(ctx)
		return databaseMsg{info, err}
	}
}

// query memakai koneksi baru tiap kali, jadi mode baca selalu berlaku utuh.
func (a *app) query(label string, mode databaseMode, number int, ask func(context.Context, *manage.Database) (manage.Result, error)) tea.Cmd {
	if a.busy != "" {
		return nil
	}
	a.busy, a.notice = label, ""
	dsn, write := a.install.DatabaseURL, a.database.write && mode == modeResult
	return func() tea.Msg {
		ctx, cancel := context.WithTimeout(a.ctx, 40*time.Second)
		defer cancel()
		db, err := manage.OpenDatabase(ctx, dsn, write)
		if err != nil {
			return resultMsg{err: err, mode: mode}
		}
		defer db.Close()
		start := time.Now()
		result, err := ask(ctx, db)
		return resultMsg{result, err, mode, number, time.Since(start)}
	}
}

func (a *app) openTable(number int) tea.Cmd {
	table := a.database.table
	return a.query("Membuka "+table.Name, modeRows, number, func(ctx context.Context, db *manage.Database) (manage.Result, error) {
		return db.Page(ctx, table, number)
	})
}

func (d *databasePage) receive(a *app, msg tea.Msg) tea.Cmd {
	switch m := msg.(type) {
	case databaseMsg:
		d.loading, d.err = false, m.err
		if m.err == nil {
			d.info = m.info
			d.selected = move(d.selected, 0, len(d.info.Tables))
		}
	case resultMsg:
		a.busy = ""
		if m.err != nil {
			a.say("", m.err)
			return nil
		}
		d.result, d.number, d.row, d.shift = m.result, m.number, 0, 0
		d.mode = m.mode
		if m.mode == modeResult {
			a.say(fmt.Sprintf("%s dalam %d md", m.result.Status, m.took.Milliseconds()), nil)
		}
	case backupsMsg:
		d.list = m
		d.backup = move(d.backup, 0, len(d.list))
		return a.loadDatabase()
	case lanMsg:
		a.busy, a.install, d.password = "", m.install, m.password
		a.say(m.text, m.err)
	}
	return nil
}

func (d *databasePage) toggleWrite(a *app) tea.Cmd {
	if d.write {
		d.write = false
		a.say("Mode baca: perubahan ditolak", nil)
		return nil
	}
	a.confirm("Izinkan perubahan?", "SQL yang Anda jalankan bisa mengubah atau menghapus data dan langsung berlaku. Buat cadangan dulu dengan b bila ragu.", "", func(a *app, _ string) tea.Cmd {
		a.database.write = true
		a.say("Mode ubah menyala", nil)
		return nil
	})
	return nil
}

func (a *app) createBackup() tea.Cmd {
	return a.work("Mencadangkan database", func(ctx context.Context) (string, error) {
		name, err := a.install.CreateBackup(ctx, "")
		return "Cadangan " + name + " tersimpan", err
	}, func() tea.Cmd { return func() tea.Msg { return backupsMsg(a.install.Backups()) } })
}

type backupsMsg []manage.Backup

func (d *databasePage) key(a *app, k tea.KeyMsg) tea.Cmd {
	name := k.String()
	if a.install == nil {
		return nil
	}
	if name == "f2" {
		return d.toggleWrite(a)
	}
	height := a.bodyHeight() - 4
	switch d.mode {
	case modeTables:
		switch name {
		case "enter":
			if d.selected < len(d.info.Tables) {
				d.table = d.info.Tables[d.selected]
				return a.openTable(0)
			}
		case "e":
			d.mode = modeSQL
			return d.editor.Focus()
		case "b":
			return a.createBackup()
		case "p":
			d.mode, d.backup, d.list = modeBackups, 0, a.install.Backups()
		case "l":
			d.mode = modeLAN
			_, d.homes, _ = manage.DefaultLAN()
		case "u":
			return a.loadDatabase()
		default:
			d.selected = navigate(name, d.selected, len(d.info.Tables), height)
		}
	case modeRows, modeResult:
		switch name {
		case "esc", "backspace":
			// Hasil SQL kembali ke tempat menulisnya; isi tabel kembali ke daftar.
			if d.mode == modeResult {
				d.mode = modeSQL
				return tea.Batch(d.editor.Focus(), a.loadDatabase())
			}
			d.mode = modeTables
			return a.loadDatabase()
		case "e":
			d.mode = modeSQL
			return d.editor.Focus()
		case "left", "h":
			d.shift = max(0, d.shift-1)
		case "right", "l":
			d.shift = move(d.shift, 1, len(d.result.Columns))
		case "n":
			if d.mode == modeRows && d.result.More {
				return a.openTable(d.number + 1)
			}
		case "p":
			if d.mode == modeRows && d.number > 0 {
				return a.openTable(d.number - 1)
			}
		case "enter":
			if len(d.result.Rows) > 0 {
				d.from, d.mode = d.mode, modeRow
			}
		default:
			d.row = navigate(name, d.row, len(d.result.Rows), height)
		}
	case modeRow:
		switch name {
		case "esc", "enter", "backspace":
			d.mode = d.from
		case "up", "down":
			d.row = navigate(name, d.row, len(d.result.Rows), height)
		}
	case modeSQL:
		switch name {
		case "esc":
			d.editor.Blur()
			d.mode = modeTables
			return nil
		case "f5", "ctrl+r":
			sql := strings.TrimSpace(d.editor.Value())
			if sql == "" {
				return nil
			}
			d.editor.Blur()
			d.table = manage.Table{}
			return a.query("Menjalankan SQL", modeResult, 0, func(ctx context.Context, db *manage.Database) (manage.Result, error) {
				return db.Run(ctx, sql, 500)
			})
		}
		var cmd tea.Cmd
		if !d.editor.Focused() {
			cmd = d.editor.Focus()
		}
		editor, more := d.editor.Update(k)
		d.editor = editor
		return tea.Batch(cmd, more)
	case modeBackups:
		switch name {
		case "esc":
			d.mode = modeTables
		case "b":
			return a.createBackup()
		case "enter":
			if d.backup >= len(d.list) {
				return nil
			}
			chosen := d.list[d.backup]
			a.confirm("Pulihkan "+chosen.Name+"?", "Semua isi database sekarang diganti dengan isi cadangan ini. zokuManage membuat cadangan pengaman dulu. Website dan Panel berhenti sebentar.", "PULIHKAN", func(a *app, _ string) tea.Cmd {
				return a.work("Memulihkan database", func(ctx context.Context) (string, error) {
					safety, err := a.install.Restore(ctx, chosen.Name)
					return "Database dipulihkan. Isi sebelumnya ada di " + safety, err
				}, func() tea.Cmd { return func() tea.Msg { return backupsMsg(a.install.Backups()) } })
			})
		default:
			d.backup = navigate(name, d.backup, len(d.list), height)
		}
	case modeLAN:
		return d.lanKey(a, name)
	}
	return nil
}

// changeLAN bekerja pada salinan, karena layar terus membaca a.install.
func (a *app) changeLAN(label, text string, change func(context.Context, *manage.Install) (string, error)) tea.Cmd {
	if a.busy != "" {
		return nil
	}
	a.busy, a.notice = label, ""
	install := a.install.Clone()
	return func() tea.Msg {
		ctx, cancel := context.WithTimeout(a.ctx, 3*time.Minute)
		defer cancel()
		password, err := change(ctx, install)
		return lanMsg{install, password, text, err}
	}
}

func (a *app) enableLAN(lan manage.LAN) tea.Cmd {
	return a.changeLAN("Menyiapkan akses jaringan rumah", "Akses jaringan rumah menyala", func(ctx context.Context, install *manage.Install) (string, error) {
		return install.EnableLAN(ctx, lan)
	})
}

func (d *databasePage) lanKey(a *app, name string) tea.Cmd {
	switch name {
	case "esc":
		d.mode, d.password = modeTables, ""
	case "enter":
		if a.install.LAN != nil {
			return nil
		}
		lan, _, err := manage.DefaultLAN()
		if err != nil {
			a.say("", err)
			return nil
		}
		a.askFor("Port untuk HeidiSQL", "Port ini hanya menerima komputer dari "+manage.Networks(lan.Networks)+". Jangan teruskan port ini di router.", "5432", func(a *app, value string) tea.Cmd {
			port, err := strconv.Atoi(value)
			if err != nil {
				a.say("", fmt.Errorf("port %q bukan angka", value))
				return nil
			}
			lan.Port = port
			return a.enableLAN(lan)
		})
	case "g":
		if a.install.LAN == nil {
			return nil
		}
		a.confirm("Buat kata sandi baru?", "Kata sandi yang tersimpan di HeidiSQL tidak berlaku lagi.", "", func(a *app, _ string) tea.Cmd {
			return a.enableLAN(*a.install.LAN)
		})
	case "x":
		if a.install.LAN == nil {
			return nil
		}
		a.confirm("Matikan akses jaringan rumah?", "HeidiSQL langsung terputus. Website dan Panel tidak terpengaruh.", "", func(a *app, _ string) tea.Cmd {
			return a.changeLAN("Mematikan akses", "Akses jaringan rumah dimatikan", func(ctx context.Context, install *manage.Install) (string, error) {
				return "", install.DisableLAN(ctx)
			})
		})
	}
	return nil
}

func (d *databasePage) view(a *app) (string, string) {
	if a.install == nil {
		return "  " + bad.Render(a.installErr.Error()), ""
	}
	mode := good.Render("mode baca")
	if d.write {
		mode = bad.Render("mode ubah")
	}
	switch d.mode {
	case modeTables:
		if d.err != nil {
			return "  " + bad.Render(d.err.Error()) + "\n\n" + dim.Render("  Periksa layanan PostgreSQL di halaman Layanan, lalu tekan u."), "u muat ulang   p pulihkan"
		}
		access := dim.Render("mati")
		if a.install.LAN != nil {
			access = good.Render(fmt.Sprintf("menyala di port %d", a.install.LAN.Port))
		}
		head := fmt.Sprintf("  %s  PostgreSQL %s, %s, %d sesi, akun %s   %s\n  Akses jaringan rumah: %s\n\n",
			strong.Render(d.info.Name), d.info.Version, d.info.Size, len(d.info.Sessions), d.info.User, mode, access)
		rows := [][]string{}
		for _, t := range d.info.Tables {
			count := ""
			if t.Kind != "view" {
				count = fmt.Sprint(t.Rows)
			}
			rows = append(rows, []string{t.Name, t.Kind, count, t.Size})
		}
		return head + table([]column{{"Tabel", 0}, {"Jenis", 14}, {"Perkiraan baris", 16}, {"Ukuran", 11}}, rows, d.selected, a.width, a.bodyHeight()-3),
			"Enter buka   e SQL   b cadangkan   p pulihkan   l akses rumah"
	case modeRows, modeResult:
		title := "Hasil SQL"
		keys := "← → kolom   Enter rincian   e SQL   Esc kembali"
		if d.mode == modeRows {
			title = d.table.Name
			if first := d.number * manage.PageSize; len(d.result.Rows) > 0 {
				title += fmt.Sprintf(", baris %d sampai %d", first+1, first+len(d.result.Rows))
			}
			keys = "← → kolom   n p halaman   Enter rincian   Esc kembali"
		}
		if len(d.result.Columns) == 0 {
			return "  " + strong.Render(title) + "\n\n  " + d.result.Status, keys
		}
		columns, rows := []column{}, make([][]string, len(d.result.Rows))
		room := a.width - 4
		for i := d.shift; i < len(d.result.Columns) && room > 6; i++ {
			widest := len([]rune(d.result.Columns[i]))
			for _, row := range d.result.Rows {
				widest = max(widest, min(36, len([]rune(row[i]))))
			}
			widest = min(widest, room)
			columns = append(columns, column{d.result.Columns[i], widest})
			for n, row := range d.result.Rows {
				rows[n] = append(rows[n], row[i])
			}
			room -= widest + 2
		}
		place := dim.Render(fmt.Sprintf("   kolom %d-%d dari %d", d.shift+1, d.shift+len(columns), len(d.result.Columns)))
		if len(d.result.Rows) == 0 {
			place += dim.Render("   kosong")
		}
		return "  " + strong.Render(title) + place + "\n\n" + table(columns, rows, d.row, a.width, a.bodyHeight()-2), keys
	case modeRow:
		out := []string{"  " + strong.Render(fmt.Sprintf("Baris %d", d.number*manage.PageSize+d.row+1)), ""}
		for i, name := range d.result.Columns {
			for n, line := range strings.Split(ansi.Hardwrap(d.result.Rows[d.row][i], max(10, a.width-30), true), "\n") {
				if n > 0 {
					name = ""
				}
				out = append(out, "  "+dim.Render(fit(name, 24))+" "+line)
			}
		}
		return strings.Join(out, "\n"), "↑ ↓ baris lain   Esc kembali"
	case modeSQL:
		return "  " + strong.Render("SQL") + "   " + mode + dim.Render("   F2 mengganti mode") + "\n\n" + d.editor.View(), "F5 atau Ctrl+R jalankan   Esc kembali"
	case modeBackups:
		rows := [][]string{}
		for _, b := range d.list {
			rows = append(rows, []string{b.Name, b.Time.Format("02-01-2006 15:04"), manage.Bytes(b.Size)})
		}
		head := "  " + strong.Render("Cadangan database") + dim.Render("   "+a.install.Dir+"/backups") + "\n"
		if len(rows) == 0 {
			return head + "\n" + dim.Render("  Belum ada cadangan. Tekan b untuk membuat yang pertama."), "b cadangkan   Esc kembali"
		}
		return head + dim.Render("  Salin juga ke komputer lain; cadangan di server ini ikut hilang bila disknya rusak.") + "\n\n" +
			table([]column{{"Berkas", 0}, {"Dibuat", 17}, {"Ukuran", 10}}, rows, d.backup, a.width, a.bodyHeight()-4), "Enter pulihkan   b cadangkan   Esc kembali"
	}
	return d.lanView(a)
}

func (d *databasePage) lanView(a *app) (string, string) {
	out := []string{"  " + strong.Render("Akses dari jaringan rumah (HeidiSQL)"), ""}
	lan := a.install.LAN
	if !a.install.LocalDB {
		return strings.Join(append(out, "  Database ini dipasang di tempat lain, jadi aksesnya diatur di server databasenya."), "\n"), "Esc kembali"
	}
	if lan == nil {
		out = append(out, "  Sekarang database hanya bisa dibuka dari server ini.", "")
		if len(d.homes) == 0 {
			out = append(out, bad.Render("  Server ini tidak terhubung ke jaringan rumah."))
		}
		for _, home := range d.homes {
			out = append(out, fmt.Sprintf("  Jaringan terdeteksi   %s (server: %s, %s)", home.Network, home.Address, home.Interface))
		}
		out = append(out, "", "  Setelah dinyalakan, komputer di jaringan itu bisa masuk dengan akun khusus.",
			"  Akun itu bisa melihat dan mengubah isi tabel, tetapi bukan pemilik database.")
		return strings.Join(out, "\n"), "Enter nyalakan   Esc kembali"
	}
	host := ""
	for _, home := range d.homes {
		for _, network := range lan.Networks {
			if network.Contains(home.Address) {
				host = home.Address.String()
			}
		}
	}
	if host == "" {
		host = bad.Render("server tidak berada di " + manage.Networks(lan.Networks))
	}
	password := dim.Render("tidak disimpan; tekan g untuk membuat yang baru")
	if d.password != "" {
		password = accent.Render(d.password) + dim.Render("   hanya tampil sekali, simpan di HeidiSQL")
	}
	for _, line := range [][2]string{
		{"Jenis jaringan", "PostgreSQL (TCP/IP)"}, {"Library", "libpq (PostgreSQL)"}, {"Host", host}, {"Pengguna", lan.Role},
		{"Kata sandi", password}, {"Port", fmt.Sprint(lan.Port)}, {"Database", databaseName(a.install)},
	} {
		out = append(out, "  "+dim.Render(fit(line[0], 16))+line[1])
	}
	out = append(out, "", "  Hanya menerima komputer dari "+manage.Networks(lan.Networks)+".",
		dim.Render("  Isi yang lewat jaringan rumah tidak dienkripsi. Jangan teruskan port ini di router."))
	return strings.Join(out, "\n"), "g kata sandi baru   x matikan   Esc kembali"
}

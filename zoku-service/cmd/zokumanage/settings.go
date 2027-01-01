package main

import (
	"context"
	"errors"
	"fmt"
	"path/filepath"
	"strconv"
	"strings"
	"time"

	"github.com/KazokuCommunity/app/zoku-service/internal/manage"
	"github.com/KazokuCommunity/app/zoku-service/internal/release"
	tea "github.com/charmbracelet/bubbletea"
)

// settingsPage memuat semua isian installer. Isian di atas garis disimpan sekaligus
// dengan s; database dan komunitas langsung berlaku setelah diisi.
type settingsPage struct {
	saved, draft manage.Settings
	public       release.Connections
	publicErr    error
	loaded       bool
	err          error
	selected     int
}

// setting adalah satu baris. Tanpa edit berarti hanya informasi.
type setting struct {
	group, label, value string
	changed             bool
	edit                func(*app) tea.Cmd
}

type (
	settingsMsg struct {
		settings  manage.Settings
		public    release.Connections
		publicErr error
		err       error
		discard   bool
	}
	// appliedMsg membawa keadaan setelah perubahan, berhasil atau dikembalikan.
	appliedMsg struct {
		install *manage.Install
		text    string
		err     error
	}
)

func (a *app) loadSettings() tea.Cmd { return a.readSettings(false) }

func (a *app) readSettings(discard bool) tea.Cmd {
	install := a.install
	if install == nil {
		return nil
	}
	return func() tea.Msg {
		m := settingsMsg{discard: discard}
		if m.settings, m.err = install.Settings(); m.err != nil {
			return m
		}
		m.publicErr = operator(a.ctx, install, func(ctx context.Context, s *release.Service) (err error) {
			m.public, err = s.Connections(ctx)
			return
		})
		return m
	}
}

func (p *settingsPage) receive(a *app, msg tea.Msg) tea.Cmd {
	switch m := msg.(type) {
	case settingsMsg:
		p.err, p.public, p.publicErr = m.err, m.public, m.publicErr
		if m.err != nil {
			return nil
		}
		// Isian yang belum disimpan tidak hilang saat berpindah halaman.
		if !p.loaded || m.discard || p.draft == p.saved {
			p.draft = m.settings
		}
		p.saved, p.loaded = m.settings, true
	case appliedMsg:
		a.busy, a.install = "", m.install
		a.say(m.text, m.err)
		return a.readSettings(m.err == nil)
	}
	return nil
}

// change bekerja pada salinan, karena layar terus membaca a.install.
func (a *app) change(label string, task func(context.Context, *manage.Install) (string, error)) tea.Cmd {
	if a.busy != "" {
		a.say("Tunggu dulu: "+a.busy, nil)
		return nil
	}
	a.busy, a.notice = label, ""
	install := a.install.Clone()
	return func() tea.Msg {
		ctx, cancel := context.WithTimeout(a.ctx, 5*time.Minute)
		defer cancel()
		text, err := task(ctx, install)
		return appliedMsg{install, text, err}
	}
}

func (p *settingsPage) dirty() bool { return p.loaded && p.draft != p.saved }

func yes(on bool) string {
	if on {
		return "ya"
	}
	return "tidak"
}

func orEmpty(text string) string {
	if text == "" {
		return dim.Render("belum diisi")
	}
	return text
}

var httpsNames = map[string]string{
	manage.HTTPSAuto: "sertifikat otomatis (Let's Encrypt)", manage.HTTPSTunnel: "Cloudflare Tunnel", manage.HTTPSCert: "sertifikat sendiri",
}

func (p *settingsPage) rows(a *app) []setting {
	d, s := &p.draft, p.saved
	rows := []setting{}
	group := ""
	add := func(label, value string, changed bool, edit func(*app) tea.Cmd) {
		rows = append(rows, setting{group, label, value, changed, edit})
	}
	toggle := func(target *bool) func(*app) tea.Cmd {
		return func(*app) tea.Cmd { *target = !*target; return nil }
	}
	domain := func(name string, target *string, note string) func(*app) tea.Cmd {
		return func(a *app) tea.Cmd {
			value := *target
			if strings.HasSuffix(value, ".invalid") {
				value = ""
			}
			a.askFor("Domain "+name, "Tanpa https://. "+note, value, func(a *app, value string) tea.Cmd {
				value = strings.ToLower(value)
				if !manage.ValidDomain(value) {
					a.say("", fmt.Errorf("%q bukan domain; contoh: zokuy.net", value))
					return nil
				}
				*target = value
				return nil
			})
			return nil
		}
	}
	host := func(value string) string {
		if strings.HasSuffix(value, ".invalid") {
			return dim.Render("tidak dipakai")
		}
		return value
	}

	group = "Layanan"
	add("Website", yes(d.Website), d.Website != s.Website, toggle(&d.Website))
	add("Panel", yes(d.Panel), d.Panel != s.Panel, toggle(&d.Panel))
	add("API dan database", yes(d.Service), false, nil)

	group = "Domain"
	add("Website", host(d.WebHost), d.WebHost != s.WebHost, domain("Website", &d.WebHost, "Arahkan juga DNS atau Tunnel-nya ke server ini."))
	add("Panel", host(d.PanelHost), d.PanelHost != s.PanelHost, domain("Panel", &d.PanelHost, "Admin perlu masuk ulang di domain baru."))
	add("API", host(d.APIHost), d.APIHost != s.APIHost, domain("API", &d.APIHost, "Hati-hati: launcher dan mod yang sudah dibagikan tetap memakai domain lama, jadi harus dibuat ulang."))

	group = "HTTPS"
	add("Cara", httpsNames[d.HTTPS], d.HTTPS != s.HTTPS, func(*app) tea.Cmd {
		d.HTTPS = map[string]string{manage.HTTPSAuto: manage.HTTPSTunnel, manage.HTTPSTunnel: manage.HTTPSCert, manage.HTTPSCert: manage.HTTPSAuto}[d.HTTPS]
		return nil
	})
	switch d.HTTPS {
	case manage.HTTPSTunnel:
		add("Port untuk Tunnel", strconv.Itoa(d.TunnelPort), d.TunnelPort != s.TunnelPort, func(a *app) tea.Cmd {
			a.askFor("Port untuk Tunnel", "Harus sama dengan port di dashboard Cloudflare Tunnel.", strconv.Itoa(d.TunnelPort), func(a *app, value string) tea.Cmd {
				port, err := strconv.Atoi(value)
				if err != nil || port < 1 || port > 65535 {
					a.say("", errors.New("isi angka 1 sampai 65535"))
					return nil
				}
				d.TunnelPort = port
				return nil
			})
			return nil
		})
		add("cloudflared di server ini", yes(d.TunnelLocal), d.TunnelLocal != s.TunnelLocal, toggle(&d.TunnelLocal))
		add("URL di dashboard", "HTTP  "+d.TunnelTarget(), false, nil)
	case manage.HTTPSCert:
		add("Folder sertifikat", orEmpty(d.CertDir), d.CertDir != s.CertDir, func(a *app) tea.Cmd {
			a.askFor("Folder sertifikat", "Alamat lengkap folder yang berisi fullchain.pem dan privkey.pem.", d.CertDir, func(_ *app, value string) tea.Cmd {
				d.CertDir = value
				return nil
			})
			return nil
		})
	}

	if d.Service {
		group = "Email pengirim"
		add("Alamat Gmail", orEmpty(d.Sender), d.Sender != s.Sender, func(a *app) tea.Cmd {
			a.askFor("Alamat Gmail pengirim", "Harus akun Gmail atau Google Workspace yang benar-benar ada.", d.Sender, func(_ *app, value string) tea.Cmd {
				d.Sender = strings.ToLower(value)
				return nil
			})
			return nil
		})
		password := orEmpty("")
		if d.AppPassword != "" {
			password = "••••••••"
		}
		add("App Password", password, d.AppPassword != s.AppPassword, func(a *app) tea.Cmd {
			a.askSecret("Gmail App Password", "16 huruf dari myaccount.google.com/apppasswords, dibuat di akun yang sama. Bukan kata sandi Gmail biasa.", false, func(_ *app, value string) tea.Cmd {
				d.AppPassword = strings.ReplaceAll(value, " ", "")
				return nil
			})
			return nil
		})
		add("Kirim email uji", dim.Render("Enter untuk mencoba"), false, p.testMail)

		group = "CurseForge di launcher"
		curse := orEmpty("")
		if d.CurseForge != "" {
			curse = "••••••••"
		}
		add("Kunci API", curse, d.CurseForge != s.CurseForge, func(a *app) tea.Cmd {
			a.askSecret("Kunci API CurseForge", "Dari console.curseforge.com, menu API Keys. Kosongkan untuk mematikan CurseForge di launcher.", true, func(_ *app, value string) tea.Cmd {
				d.CurseForge = strings.TrimSpace(value)
				return nil
			})
			return nil
		})

		group = "Penyimpanan rilis S3"
		for _, field := range []struct {
			label, note string
			value       *string
			saved       string
			secret      bool
		}{
			{"Endpoint S3", "Origin HTTPS tanpa nama bucket atau path.", &d.S3.Endpoint, s.S3.Endpoint, false},
			{"Bucket S3", "Nama bucket privat yang sudah dibuat.", &d.S3.Bucket, s.S3.Bucket, false},
			{"Region S3", "Kosongkan jika penyedia menentukan region otomatis.", &d.S3.Region, s.S3.Region, false},
			{"Access Key S3", "Masukkan Access Key bucket.", &d.S3.AccessKey, s.S3.AccessKey, true},
			{"Secret Key S3", "Masukkan Secret Key bucket.", &d.S3.SecretKey, s.S3.SecretKey, true},
			{"Session Token S3", "Isi untuk kredensial sementara. Kosongkan untuk menghapus token.", &d.S3.SessionToken, s.S3.SessionToken, true},
		} {
			display := *field.value
			if field.secret && display != "" {
				display = "terisi"
			}
			add(field.label, orEmpty(display), *field.value != field.saved, func(a *app) tea.Cmd {
				accept := func(_ *app, next string) tea.Cmd {
					*field.value = strings.TrimSpace(next)
					return nil
				}
				if field.secret {
					a.askSecret(field.label, field.note, true, accept)
				} else {
					a.askFor(field.label, field.note, *field.value, accept)
					a.prompt.optional = true
				}
				return nil
			})
		}

		group = "Komunitas (langsung berlaku)"
		if p.publicErr != nil {
			add("Tidak terbaca", p.publicErr.Error(), false, nil)
		} else {
			text := func(label, note string, pick func(*release.Connections) *string) {
				public := p.public
				add(label, orEmpty(*pick(&public)), false, func(a *app) tea.Cmd {
					a.askFor(label, note+" Kosongkan untuk menghapus.", *pick(&public), func(a *app, value string) tea.Cmd {
						*pick(&public) = value
						return a.change("Menyimpan "+strings.ToLower(label), func(ctx context.Context, install *manage.Install) (string, error) {
							return label + " disimpan", operator(ctx, install, func(ctx context.Context, s *release.Service) error {
								return s.SetConnections(ctx, public.Address, public.Discord, public.Maintenance)
							})
						})
					})
					a.prompt.optional = true
					return nil
				})
			}
			text("Alamat server Minecraft", "Untuk status di website dan launcher, misalnya play.zokuy.net.", func(c *release.Connections) *string { return &c.Address })
			text("Undangan Discord", "Misalnya https://discord.gg/kode.", func(c *release.Connections) *string { return &c.Discord })
			text("Pesan pemeliharaan", "Tampil di website dan launcher selama diisi.", func(c *release.Connections) *string { return &c.Maintenance })
		}
		p.databaseRows(a, func(label, value string, edit func(*app) tea.Cmd) {
			group = "Database (langsung berlaku)"
			add(label, value, false, edit)
		})
	}

	group = "Lokasi"
	add("Versi", filepath.Base(a.install.Root), false, nil)
	add("Konfigurasi", a.install.Dir, false, nil)
	if d.Service {
		add("Modpack dan installer", a.install.Env["ZOKU_STORAGE_HOST_DIR"], false, nil)
		add("Cadangan database", filepath.Join(a.install.Dir, "backups"), false, nil)
	}
	return rows
}

func (p *settingsPage) testMail(a *app) tea.Cmd {
	sender, password := p.draft.Sender, p.draft.AppPassword
	if sender == "" || password == "" {
		a.say("", errors.New("isi dulu alamat Gmail dan App Password"))
		return nil
	}
	if _, _, err := release.CleanMail(sender, password); err != nil {
		a.say("", err)
		return nil
	}
	a.askFor("Kirim email uji ke", "Memakai alamat dan App Password yang tampil sekarang, walaupun belum disimpan.", sender, func(a *app, to string) tea.Cmd {
		return a.work("Mengirim email uji", func(ctx context.Context) (string, error) {
			ctx, cancel := context.WithTimeout(ctx, 30*time.Second)
			defer cancel()
			return "Email uji terkirim ke " + to + "; periksa juga folder Spam", mailProblem(release.SendTestMail(ctx, sender, password, to))
		}, nil)
	})
	return nil
}

func mailProblem(err error) error {
	if err == nil || errors.Is(err, release.ErrMailRejected) {
		if err != nil {
			return fmt.Errorf("%w. Pastikan akunnya ada dan App Password dibuat di akun itu", err)
		}
		return nil
	}
	return fmt.Errorf("Gmail belum bisa dipakai: %w", err)
}

func (p *settingsPage) databaseRows(a *app, add func(string, string, func(*app) tea.Cmd)) {
	login := a.install.OwnerLogin()
	open := func(a *app) tea.Cmd {
		command := a.open(pageDatabase)
		a.database.mode = modeLAN
		_, a.database.homes, _ = manage.DefaultLAN()
		return command
	}
	if !a.install.LocalDB {
		add("Alamat", a.install.DatabaseHost(), p.remoteDatabase)
		add("Pengguna", login.User, p.remoteDatabase)
		add("Nama database", login.Database, p.remoteDatabase)
		add("Kata sandi", "••••••••", p.remoteDatabase)
		return
	}
	add("Alamat", a.install.DatabaseHost()+dim.Render("   dipasang installer"), nil)
	add("Pengguna", login.User, nil)
	add("Nama database", login.Database, nil)
	add("Kata sandi", "••••••••"+dim.Render("   Enter ganti"), func(a *app) tea.Cmd {
		a.askSecret("Kata sandi database baru", "Kosongkan supaya dibuat acak. API dan worker mulai ulang sebentar. Akun HeidiSQL tidak terpengaruh.", true, func(a *app, value string) tea.Cmd {
			return a.change("Mengganti kata sandi database", func(ctx context.Context, install *manage.Install) (string, error) {
				return "Kata sandi database diganti", install.SetOwnerPassword(ctx, value)
			})
		})
		return nil
	})
	add("Login lengkap", dim.Render("Enter untuk melihat username dan kata sandi"), open)
	lan := a.install.LAN
	if lan == nil {
		add("Jaringan rumah", "mati"+dim.Render("   Enter untuk menyalakan"), open)
		return
	}
	add("Jaringan rumah", "menyala"+dim.Render("   Enter untuk mengatur"), open)
	add("Port HeidiSQL", strconv.Itoa(lan.Port), func(a *app) tea.Cmd {
		a.askFor("Port HeidiSQL", "Antara 1024 dan 65535. Ganti juga di HeidiSQL.", strconv.Itoa(lan.Port), func(a *app, value string) tea.Cmd {
			next := *lan
			next.Port, _ = strconv.Atoi(value)
			return a.enableLAN(next, false)
		})
		return nil
	})
	add("Jaringan yang boleh", manage.Networks(lan.Networks), func(a *app) tea.Cmd {
		a.askFor("Jaringan yang boleh", "Pisahkan dengan koma, misalnya 192.168.1.0/24. Jangan isi 0.0.0.0/0.", manage.Networks(lan.Networks), func(a *app, value string) tea.Cmd {
			networks, err := manage.ParseNetworks(value)
			for _, network := range networks {
				if !network.Addr().IsPrivate() {
					err = fmt.Errorf("%s bukan jaringan rumah", network)
				}
			}
			if err != nil {
				a.say("", err)
				return nil
			}
			next := *lan
			next.Networks = networks
			return a.enableLAN(next, false)
		})
		return nil
	})
}

func (p *settingsPage) remoteDatabase(a *app) tea.Cmd {
	login := a.install.OwnerLogin()
	a.askFor("Alamat PostgreSQL", "host atau host:port. Di luar server ini harus mendukung TLS.", a.install.DatabaseHost(), func(a *app, host string) tea.Cmd {
		a.askFor("Pengguna PostgreSQL", "", login.User, func(a *app, user string) tea.Cmd {
			a.askFor("Nama database", "", login.Database, func(a *app, name string) tea.Cmd {
				a.askSecret("Kata sandi "+user, "Sambungan dicoba dulu sebelum disimpan. Isi database lama tidak ikut dipindah.", false, func(a *app, password string) tea.Cmd {
					dsn, err := manage.DatabaseURLFor(host, user, password, name)
					if err != nil {
						a.say("", err)
						return nil
					}
					return a.change("Memindahkan database", func(ctx context.Context, install *manage.Install) (string, error) {
						return "Database dipindahkan", install.SetRemoteDatabase(ctx, dsn)
					})
				})
				return nil
			})
			return nil
		})
		return nil
	})
	return nil
}

func (p *settingsPage) apply(a *app) tea.Cmd {
	next, old := p.draft, p.saved
	if err := next.Check(); err != nil {
		a.say("", err)
		return nil
	}
	text := []string{"Layanan yang terkait mulai ulang sebentar. Kalau gagal menyala, pengaturan lama dikembalikan."}
	if next.APIHost != old.APIHost {
		text = append(text, "Domain API berubah: launcher dan mod yang sudah dibagikan harus dibuat ulang.")
	}
	if next.HTTPS == manage.HTTPSTunnel && (old.HTTPS != next.HTTPS || old.TunnelPort != next.TunnelPort || old.TunnelLocal != next.TunnelLocal) {
		text = append(text, "Isi dashboard Tunnel dengan HTTP "+next.TunnelTarget()+".")
	}
	if old.Custom {
		text = append(text, "Caddyfile Anda pernah diubah dengan tangan; bila perlu diganti, salinannya disimpan.")
	}
	a.confirm("Terapkan pengaturan?", strings.Join(text, "\n\n"), "", func(a *app, _ string) tea.Cmd {
		return a.change("Menerapkan pengaturan", func(ctx context.Context, install *manage.Install) (string, error) {
			if next.Sender != "" && (next.Sender != old.Sender || next.AppPassword != old.AppPassword) {
				if err := mailProblem(release.CheckMail(ctx, next.Sender, next.AppPassword)); err != nil {
					return "", fmt.Errorf("belum disimpan: %w", err)
				}
			}
			return install.Apply(ctx, next)
		})
	})
	return nil
}

func (p *settingsPage) key(a *app, name string) tea.Cmd {
	if !p.loaded || a.install == nil {
		return nil
	}
	rows := p.rows(a)
	p.selected = move(p.selected, 0, len(rows))
	switch name {
	case "enter", " ":
		if a.busy != "" {
			a.say("Tunggu dulu: "+a.busy, nil)
			return nil
		}
		if edit := rows[p.selected].edit; edit != nil {
			a.notice = ""
			return edit(a)
		}
		a.say("Baris ini hanya informasi", nil)
	case "s":
		if !p.dirty() {
			a.say("Belum ada yang diubah", nil)
			return nil
		}
		return p.apply(a)
	case "z":
		p.draft = p.saved
		a.say("Perubahan dibatalkan", nil)
	default:
		p.selected = navigate(name, p.selected, len(rows), a.bodyHeight())
	}
	return nil
}

func (p *settingsPage) view(a *app) (string, string) {
	switch {
	case a.install == nil:
		return "  " + bad.Render(a.installErr.Error()), ""
	case p.err != nil:
		return "  " + bad.Render(p.err.Error()), ""
	case !p.loaded:
		return dim.Render("  Membaca konfigurasi…"), ""
	}
	lines, chosen, group := []string{}, 0, ""
	for i, row := range p.rows(a) {
		if row.group != group {
			if group != "" {
				lines = append(lines, "")
			}
			group = row.group
			lines = append(lines, "  "+strong.Render(group))
		}
		mark, value := "  ", row.value
		if row.changed {
			mark = accent.Render("● ")
		}
		if row.edit == nil {
			value = dim.Render(plain([]string{value})[0])
		}
		if i == p.selected {
			chosen = len(lines)
			lines = append(lines, current.Render(fit("› "+plain([]string{mark})[0]+fit(row.label, 27)+plain([]string{value})[0], a.width)))
			continue
		}
		lines = append(lines, "  "+mark+dim.Render(fit(row.label, 27))+value)
	}
	head := dim.Render("  Enter mengubah satu baris.")
	keys := "↑ ↓ pilih   Enter ubah"
	if p.dirty() {
		head = accent.Render("  ● Ada perubahan yang belum diterapkan. Tekan s untuk menerapkan.")
		keys += "   s terapkan   z batalkan"
	} else if p.saved.Custom {
		head = dim.Render("  Caddyfile pernah diubah dengan tangan; domain tetap bisa diganti dari sini.")
	}
	height := max(1, a.bodyHeight()-2)
	start := max(0, scrollStart(chosen, len(lines), height))
	return head + "\n\n" + strings.Join(lines[start:min(len(lines), start+height)], "\n"), keys
}

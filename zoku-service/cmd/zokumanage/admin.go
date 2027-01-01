package main

import (
	"context"
	"errors"
	"strings"
	"time"

	"github.com/KazokuCommunity/app/zoku-service/internal/manage"
	"github.com/KazokuCommunity/app/zoku-service/internal/release"
	tea "github.com/charmbracelet/bubbletea"
	"github.com/jackc/pgx/v5/pgxpool"
)

type adminPage struct {
	list     []release.OperatorAccount
	loaded   bool
	loading  bool
	selected int
	err      error
	// Kunci autentikator hanya tampil sampai layar ini ditutup.
	secret, owner string
}

type (
	adminsMsg struct {
		list []release.OperatorAccount
		err  error
	}
	secretMsg struct {
		username, secret string
		err              error
	}
)

var errNoService = errors.New("API tidak dipasang di server ini, jadi akun dikelola di server API")

// operator membuka fungsi akun dengan akun database milik aplikasi.
func operator(ctx context.Context, install *manage.Install, task func(context.Context, *release.Service) error) error {
	if install == nil || install.DatabaseURL == "" {
		return errNoService
	}
	ctx, cancel := context.WithTimeout(ctx, 30*time.Second)
	defer cancel()
	pool, err := pgxpool.New(ctx, install.DatabaseURL)
	if err != nil {
		return errors.New("DATABASE_URL tidak valid")
	}
	defer pool.Close()
	if err = pool.Ping(ctx); err != nil {
		return errors.New("database tidak menjawab; periksa layanan PostgreSQL")
	}
	return task(ctx, release.NewAccountOperator(pool, "", ""))
}

func (a *app) loadAdmins() tea.Cmd {
	if a.admin.loading {
		return nil
	}
	a.admin.loading = true
	install := a.install
	return func() tea.Msg {
		var list []release.OperatorAccount
		err := operator(a.ctx, install, func(ctx context.Context, s *release.Service) (err error) {
			list, err = s.OperatorAccounts(ctx)
			return
		})
		return adminsMsg{list, err}
	}
}

func (p *adminPage) receive(a *app, msg tea.Msg) tea.Cmd {
	switch m := msg.(type) {
	case adminsMsg:
		p.loading, p.loaded, p.err = false, true, m.err
		if m.err == nil {
			p.list = m.list
			p.selected = move(p.selected, 0, len(p.list))
		}
	case secretMsg:
		a.busy = ""
		a.say("", m.err)
		p.owner, p.secret = m.username, m.secret
		return a.loadAdmins()
	}
	return nil
}

func (a *app) makeAdmin(username, email, password string) tea.Cmd {
	if a.busy != "" {
		return nil
	}
	a.busy, a.notice = "Menyimpan admin "+username, ""
	install := a.install
	return func() tea.Msg {
		var secret string
		err := operator(a.ctx, install, func(ctx context.Context, s *release.Service) (err error) {
			secret, err = s.MakeAdmin(ctx, username, email, password)
			return
		})
		return secretMsg{strings.ToLower(username), secret, err}
	}
}

func (a *app) account(label, done string, task func(context.Context, *release.Service) error) tea.Cmd {
	install := a.install
	return a.work(label, func(ctx context.Context) (string, error) { return done, operator(ctx, install, task) }, a.loadAdmins)
}

// askPassword meminta kata sandi dua kali.
func (a *app) askPassword(title, text string, accept func(*app, string) tea.Cmd) {
	a.askSecret(title, text, false, func(a *app, first string) tea.Cmd {
		if len([]rune(first)) < 8 {
			a.say("", errors.New("kata sandi minimal 8 karakter"))
			return nil
		}
		a.askSecret("Ulangi kata sandi", "Ketik kata sandi yang sama sekali lagi.", false, func(a *app, second string) tea.Cmd {
			if first != second {
				a.say("", errors.New("kedua kata sandi tidak sama; belum ada yang disimpan"))
				return nil
			}
			return accept(a, first)
		})
		return nil
	})
}

func (p *adminPage) add(a *app) {
	a.askFor("Nama pengguna admin", "Bisa nama baru, atau akun yang sudah terdaftar di website. Huruf kecil, angka, titik, strip, atau garis bawah.", "", func(a *app, username string) tea.Cmd {
		username = strings.ToLower(username)
		for _, account := range p.list {
			if account.Username == username {
				if account.Admin {
					a.say("", errors.New(username+" sudah admin; tekan g untuk kunci autentikator baru"))
				} else {
					p.promote(a, account)
				}
				return nil
			}
		}
		a.askFor("Email "+username, "Dipakai untuk reset kata sandi. Langsung dianggap terverifikasi, jadi pastikan benar.", "", func(a *app, email string) tea.Cmd {
			a.askPassword("Kata sandi "+username, "Minimal 8 karakter.", func(a *app, password string) tea.Cmd {
				return a.makeAdmin(username, email, password)
			})
			return nil
		})
		return nil
	})
}

func (p *adminPage) promote(a *app, account release.OperatorAccount) {
	text := "Akun ini bisa membuka Panel dan mengatur semuanya. Kata sandinya tetap, dan ia perlu masuk ulang."
	if !account.Verified && account.Email != "" {
		text += " Email " + account.Email + " dianggap terverifikasi."
	}
	a.confirm("Jadikan "+account.Username+" admin?", text, "", func(a *app, _ string) tea.Cmd { return a.makeAdmin(account.Username, "", "") })
}

func (p *adminPage) key(a *app, name string) tea.Cmd {
	if p.secret != "" {
		if name == "enter" {
			p.secret, p.owner = "", ""
		}
		return nil
	}
	if p.err != nil || !p.loaded {
		if name == "u" {
			return a.loadAdmins()
		}
		return nil
	}
	if name == "t" {
		p.add(a)
		return nil
	}
	if name == "u" {
		return a.loadAdmins()
	}
	if p.selected < len(p.list) {
		account := p.list[p.selected]
		switch name {
		case "enter":
			if account.Admin {
				a.say(account.Username+" sudah admin", nil)
			} else {
				p.promote(a, account)
			}
			return nil
		case "g":
			if !account.Admin {
				a.say("", errors.New("hanya admin yang memakai autentikator; tekan Enter untuk menjadikannya admin"))
				return nil
			}
			a.confirm("Buat kunci autentikator baru?", "Kunci lama "+account.Username+" langsung tidak berlaku, dan ia keluar dari Panel.", "", func(a *app, _ string) tea.Cmd {
				return a.makeAdmin(account.Username, "", "")
			})
			return nil
		case "p":
			a.askPassword("Kata sandi baru "+account.Username, "Minimal 8 karakter. Akun ini keluar dari semua perangkat.", func(a *app, password string) tea.Cmd {
				return a.account("Mengganti kata sandi", "Kata sandi "+account.Username+" diganti", func(ctx context.Context, s *release.Service) error {
					return s.SetAccountPassword(ctx, account.ID, password)
				})
			})
			return nil
		case "x":
			if !account.Admin {
				return nil
			}
			a.confirm("Cabut akses admin "+account.Username+"?", "Akunnya tetap ada sebagai pemain, tetapi tidak bisa membuka Panel.", "", func(a *app, _ string) tea.Cmd {
				return a.account("Mencabut akses", account.Username+" bukan admin lagi", func(ctx context.Context, s *release.Service) error { return s.RevokeAdmin(ctx, account.ID) })
			})
			return nil
		}
	}
	p.selected = navigate(name, p.selected, len(p.list), a.bodyHeight())
	return nil
}

func (p *adminPage) view(a *app) (string, string) {
	if p.secret != "" {
		qr := terminalAuthenticatorQR(release.AuthenticatorQR(p.owner, p.secret), a.width, a.bodyHeight()-10)
		return strings.Join([]string{
			"  " + good.Render("✔ "+p.owner+" sekarang admin."), "",
			"  Tambahkan kunci ini di aplikasi autentikator (Google Authenticator, Aegis, dan lainnya):",
			"  Pindai QR jika tampil, atau masukkan kunci penyiapan berbasis waktu.", "",
			"    " + accent.Render(p.secret), "",
			qr,
			"  Kunci tidak ditampilkan lagi. Kalau hilang, buat yang baru dengan tombol g.",
			"  Setelah tersimpan, masuk di https://" + a.install.Env["PANEL_HOST"] + "/auth/login",
			"  dengan nama pengguna, kata sandi, dan kode 6 angka dari aplikasi itu.",
		}, "\n"), "Enter kunci sudah saya simpan"
	}
	if p.err != nil {
		return "  " + bad.Render(p.err.Error()), "u muat ulang"
	}
	if !p.loaded {
		return dim.Render("  Membaca akun…"), ""
	}
	if len(p.list) == 0 {
		return "  " + strong.Render("Belum ada akun.") + "\n\n  Tekan t untuk membuat admin pertama. Tidak perlu email verifikasi.", "t tambah admin"
	}
	rows, admins := [][]string{}, 0
	for _, account := range p.list {
		role, key, email := dim.Render("pemain"), "", account.Email
		if account.Admin {
			admins++
			role, key = accent.Render("admin"), good.Render("ada")
			if !account.Authenticator {
				key = bad.Render("belum")
			}
		}
		if !account.Active {
			role = bad.Render("nonaktif")
		}
		if email != "" && !account.Verified {
			email = bad.Render("? ") + email
		}
		rows = append(rows, []string{account.Username, role, key, email})
	}
	head := "  " + strong.Render(plural(admins, "admin")) + dim.Render("   ? di depan email berarti belum terverifikasi")
	if admins == 0 {
		head = "  " + bad.Render("Belum ada admin.") + " Tekan t untuk membuat, atau pilih akun lalu Enter."
	}
	return head + "\n\n" + table([]column{{"Nama pengguna", 0}, {"Peran", 9}, {"Autentikator", 12}, {"Email", 30}}, rows, p.selected, a.width, a.bodyHeight()-2),
		"t tambah   Enter jadikan admin   g kunci baru   p sandi   x cabut"
}

func terminalAuthenticatorQR(bitmap [][]bool, width, height int) string {
	if len(bitmap) == 0 {
		return ""
	}
	if len(bitmap)+4 > width || (len(bitmap)+1)/2 > height {
		return "  Perbesar jendela terminal untuk menampilkan QR."
	}
	var qr strings.Builder
	for y := 0; y < len(bitmap); y += 2 {
		qr.WriteString("  \x1b[30;107m")
		for x, top := range bitmap[y] {
			bottom := y+1 < len(bitmap) && bitmap[y+1][x]
			switch {
			case top && bottom:
				qr.WriteRune('█')
			case top:
				qr.WriteRune('▀')
			case bottom:
				qr.WriteRune('▄')
			default:
				qr.WriteByte(' ')
			}
		}
		qr.WriteString("\x1b[0m\n")
	}
	return qr.String()
}

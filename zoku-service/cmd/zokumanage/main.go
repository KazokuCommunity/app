// zokuManage: pengelola layanan, log, port, sumber daya, dan database di server Zoku.
package main

import (
	"context"
	"errors"
	"fmt"
	"log"
	"os"
	"os/signal"
	"syscall"
	"time"

	_ "github.com/KazokuCommunity/app/zoku-service/internal/darkterm"
	"github.com/KazokuCommunity/app/zoku-service/internal/manage"
	"github.com/KazokuCommunity/app/zoku-service/internal/release"
	tea "github.com/charmbracelet/bubbletea"
	"github.com/spf13/cobra"
)

func load() (*manage.Install, error) { return manage.Load(manage.ConfigDir()) }

func lanCommand() *cobra.Command {
	var port int
	var role, networks string
	root := &cobra.Command{Use: "lan", Short: "Akses database dari jaringan rumah (HeidiSQL)"}
	on := &cobra.Command{Use: "on", Short: "Nyalakan akses dan buat kata sandi baru", Args: cobra.NoArgs, RunE: func(c *cobra.Command, _ []string) error {
		install, err := load()
		if err != nil {
			return err
		}
		lan, homes, err := manage.DefaultLAN()
		if networks != "" {
			// Jaringan yang diisi sendiri tetap bisa dipakai tanpa deteksi.
			lan, err = manage.LAN{}, nil
			if lan.Networks, err = manage.ParseNetworks(networks); err != nil {
				return err
			}
		}
		if err != nil {
			return err
		}
		lan.Port, lan.Role = port, role
		password, err := install.EnableLAN(c.Context(), lan, true)
		if err != nil {
			return err
		}
		fmt.Print(connection(lan, homes, install, password))
		return nil
	}}
	on.Flags().IntVar(&port, "port", 5432, "port di jaringan rumah")
	on.Flags().StringVar(&role, "user", "heidisql", "nama akun database")
	on.Flags().StringVar(&networks, "network", "", "jaringan yang diizinkan, misalnya 192.168.1.0/24 (bawaan: terdeteksi)")
	off := &cobra.Command{Use: "off", Short: "Matikan akses", Args: cobra.NoArgs, RunE: func(c *cobra.Command, _ []string) error {
		install, err := load()
		if err != nil {
			return err
		}
		if err = install.DisableLAN(c.Context()); err == nil {
			fmt.Println("Akses database dari jaringan rumah dimatikan.")
		}
		return err
	}}
	root.AddCommand(on, off)
	return root
}

// connection adalah isian HeidiSQL dalam bentuk teks.
func connection(lan manage.LAN, homes []manage.Home, install *manage.Install, password string) string {
	host := "alamat IP server ini"
	for _, home := range homes {
		for _, network := range lan.Networks {
			if network.Contains(home.Address) {
				host = home.Address.String()
			}
		}
	}
	return fmt.Sprintf("Isian HeidiSQL:\n  Jenis jaringan   PostgreSQL (TCP/IP)\n  Library          libpq (PostgreSQL)\n  Host             %s\n  Pengguna         %s\n  Kata sandi       %s\n  Port             %d\n  Database         %s   (wajib diisi di kolom Databases)\n",
		host, lan.Role, password, lan.Port, install.OwnerLogin().Database)
}

// screen membuka layar pada halaman tertentu.
func screen(c *cobra.Command, first page) error {
	if info, err := os.Stdout.Stat(); err != nil || info.Mode()&os.ModeCharDevice == 0 {
		return errors.New("buka dari terminal, atau pakai perintah lan dan backup")
	}
	install, err := load()
	a := newApp(c.Context(), install, err)
	a.page = first
	_, err = tea.NewProgram(a, tea.WithAltScreen(), tea.WithContext(c.Context())).Run()
	if errors.Is(err, tea.ErrProgramKilled) {
		return nil
	}
	return err
}

// caddyCommand dan mailCommand dipakai install.sh, supaya aturannya hanya ada di satu tempat.
func caddyCommand() *cobra.Command {
	var s manage.Settings
	command := &cobra.Command{Use: "caddyfile TEMPLATE", Hidden: true, Args: cobra.ExactArgs(1), RunE: func(_ *cobra.Command, args []string) error {
		template, err := os.ReadFile(args[0])
		if err == nil {
			fmt.Print(manage.Caddyfile(string(template), s))
		}
		return err
	}}
	flags := command.Flags()
	flags.BoolVar(&s.Website, "website", false, "")
	flags.BoolVar(&s.Panel, "panel", false, "")
	flags.BoolVar(&s.Service, "service", false, "")
	flags.StringVar(&s.HTTPS, "https", manage.HTTPSAuto, "")
	flags.IntVar(&s.TunnelPort, "port", 80, "")
	flags.BoolVar(&s.TunnelLocal, "local", false, "")
	return command
}

func mailCommand() *cobra.Command {
	return &cobra.Command{Use: "check-email", Hidden: true, Args: cobra.NoArgs, RunE: func(c *cobra.Command, _ []string) error {
		ctx, cancel := context.WithTimeout(c.Context(), 20*time.Second)
		defer cancel()
		return mailProblem(release.CheckMail(ctx, os.Getenv("SMTP_USERNAME"), os.Getenv("SMTP_APP_PASSWORD")))
	}}
}

func main() {
	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()
	root := &cobra.Command{
		Use: "zokuManage", Short: "Pengelola server Zoku", SilenceUsage: true, SilenceErrors: true, Args: cobra.NoArgs,
		RunE: func(c *cobra.Command, _ []string) error { return screen(c, pageServices) },
	}
	root.CompletionOptions.DisableDefaultCmd = true
	root.AddCommand(&cobra.Command{Use: "install-command DIR", Hidden: true, Args: cobra.ExactArgs(1), RunE: func(_ *cobra.Command, args []string) error {
		return manage.InstallCommand(manage.ConfigDir(), args[0])
	}}, caddyCommand(), mailCommand(),
		&cobra.Command{Use: "admin", Short: "Buka halaman Admin", Args: cobra.NoArgs, RunE: func(c *cobra.Command, _ []string) error { return screen(c, pageAdmin) }},
		&cobra.Command{Use: "config", Short: "Buka halaman Konfigurasi", Args: cobra.NoArgs, RunE: func(c *cobra.Command, _ []string) error { return screen(c, pageSettings) }},
		lanCommand(), &cobra.Command{Use: "backup", Short: "Cadangkan database sekarang", Args: cobra.NoArgs, RunE: func(c *cobra.Command, _ []string) error {
			install, err := load()
			if err != nil {
				return err
			}
			name, err := install.CreateBackup(c.Context(), "")
			if err == nil {
				fmt.Printf("Cadangan tersimpan di %s/backups/%s\n", install.Dir, name)
			}
			return err
		}}, &cobra.Command{Use: "forward", Hidden: true, Args: cobra.NoArgs, RunE: func(c *cobra.Command, _ []string) error {
			return manage.ForwardFromEnv(c.Context(), log.Printf)
		}})
	if err := root.ExecuteContext(ctx); err != nil {
		fmt.Fprintln(os.Stderr, "zokuManage:", err)
		os.Exit(1)
	}
}

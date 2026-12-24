package manage

import (
	"bufio"
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net"
	"net/netip"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"time"
)

func (i *Install) command(ctx context.Context, name string, args ...string) *exec.Cmd {
	cmd := exec.CommandContext(ctx, name, args...)
	// Variabel di shell admin tidak boleh mengalahkan compose.env.
	cmd.Env = slices.DeleteFunc(os.Environ(), func(entry string) bool {
		key, _, _ := strings.Cut(entry, "=")
		if i == nil {
			return false
		}
		_, ours := i.Env[key]
		return ours
	})
	return cmd
}

func run(cmd *exec.Cmd) ([]byte, error) {
	var out, problem bytes.Buffer
	if cmd.Stdout == nil {
		cmd.Stdout = &out
	}
	cmd.Stderr = &problem
	err := cmd.Run()
	if err == nil {
		return out.Bytes(), nil
	}
	lines := strings.Split(strings.TrimSpace(problem.String()), "\n")
	last := lines[len(lines)-1]
	// Caddy menulis galat sebagai JSON; yang berguna hanya pesannya.
	var entry struct{ Msg, Error string }
	if json.Unmarshal([]byte(last), &entry) == nil && entry.Msg != "" {
		last = strings.TrimSpace(entry.Msg + " " + entry.Error)
	}
	if text := Clean(last); text != "" {
		return out.Bytes(), errors.New(text)
	}
	if errors.Is(err, exec.ErrNotFound) {
		return nil, fmt.Errorf("%s tidak ditemukan", filepath.Base(cmd.Path))
	}
	return out.Bytes(), err
}

func has(program string) bool { _, err := exec.LookPath(program); return err == nil }

// Services menggabungkan container Docker dengan layanan sistem.
func Services(ctx context.Context) ([]Service, error) {
	list := []Service{}
	out, err := run(exec.CommandContext(ctx, "docker", "ps", "-a", "--no-trunc", "--format", "{{json .}}"))
	if err == nil {
		list = ParseContainers(out)
	} else {
		err = fmt.Errorf("Docker: %w", err)
	}
	if has("rc-status") {
		out, _ := run(exec.CommandContext(ctx, "rc-status", "--all", "--nocolor"))
		list = append(list, ParseOpenRC(out)...)
	} else if has("systemctl") {
		out, _ := run(exec.CommandContext(ctx, "systemctl", "list-units", "--type=service", "--all", "--no-legend", "--plain", "--no-pager"))
		list = append(list, ParseSystemd(out)...)
	}
	return list, err
}

func ContainerStats(ctx context.Context) map[string]Stats {
	out, _ := run(exec.CommandContext(ctx, "docker", "stats", "--no-stream", "--no-trunc", "--format", "{{json .}}"))
	return ParseStats(out)
}

// Act menjalankan start, stop, atau restart.
func Act(ctx context.Context, s Service, action string) error {
	args := []string{"docker", action, s.ID}
	switch s.Kind {
	case "openrc":
		args = []string{"rc-service", s.ID, action}
	case "systemd":
		args = []string{"systemctl", action, s.ID}
	}
	_, err := run(exec.CommandContext(ctx, args[0], args[1:]...))
	return err
}

// Follow mengalirkan log ke lines sampai ctx selesai, lalu menutup lines.
func Follow(ctx context.Context, s Service, lines chan<- string) error {
	filter := ""
	args := []string{"docker", "logs", "--follow", "--tail", "500", s.ID}
	switch s.Kind {
	case "systemd":
		args = []string{"journalctl", "--unit", s.ID, "--follow", "--lines", "500", "--no-pager", "--output", "short-iso"}
	case "openrc":
		// OpenRC tidak menyimpan log per layanan; pesan syslog disaring dengan namanya.
		args = []string{"tail", "-n", "5000", "-F", "/var/log/messages"}
		filter = s.Name
	}
	cmd := exec.CommandContext(ctx, args[0], args[1:]...)
	reader, writer := io.Pipe()
	cmd.Stdout, cmd.Stderr = writer, writer
	if err := cmd.Start(); err != nil {
		close(lines)
		return err
	}
	go func() { _ = cmd.Wait(); writer.Close() }()
	go func() {
		defer close(lines)
		defer reader.Close()
		scanner := bufio.NewScanner(reader)
		scanner.Buffer(make([]byte, 64<<10), 1<<20)
		for scanner.Scan() {
			line := Clean(scanner.Text())
			if filter != "" && !strings.Contains(line, filter) {
				continue
			}
			select {
			case lines <- line:
			case <-ctx.Done():
				return
			}
		}
	}()
	return nil
}

func (i *Install) compose(ctx context.Context, in io.Reader, out io.Writer, args ...string) error {
	cmd := i.command(ctx, "docker", append(i.ComposeArgs(), args...)...)
	cmd.Stdin, cmd.Stdout = in, out
	_, err := run(cmd)
	return err
}

type Backup struct {
	Name string
	Size uint64
	Time time.Time
}

func (i *Install) backupDir() string { return filepath.Join(i.Dir, "backups") }

func (i *Install) Backups() []Backup {
	list := []Backup{}
	files, _ := os.ReadDir(i.backupDir())
	for _, file := range files {
		if info, err := file.Info(); err == nil && strings.HasSuffix(file.Name(), ".dump") {
			list = append(list, Backup{file.Name(), uint64(info.Size()), info.ModTime()})
		}
	}
	slices.SortFunc(list, func(a, b Backup) int { return b.Time.Compare(a.Time) })
	return list
}

var errRemote = errors.New("database ini tidak dipasang oleh installer; cadangkan dari server databasenya")

// CreateBackup menulis dump lengkap. Izin akun tidak ikut (--no-acl), supaya dump
// bisa dipulihkan di server yang belum punya akun HeidiSQL.
func (i *Install) CreateBackup(ctx context.Context, label string) (string, error) {
	if !i.LocalDB {
		return "", errRemote
	}
	if err := os.MkdirAll(i.backupDir(), 0o700); err != nil {
		return "", err
	}
	name := "zoku-" + time.Now().Format("20060102-150405") + label + ".dump"
	path := filepath.Join(i.backupDir(), name)
	file, err := os.OpenFile(path+".partial", os.O_CREATE|os.O_EXCL|os.O_WRONLY, 0o600)
	if err != nil {
		return "", err
	}
	defer os.Remove(path + ".partial")
	err = i.compose(ctx, nil, file, "exec", "-T", "db", "sh", "-c", `exec pg_dump -U "$POSTGRES_USER" -Fc --no-acl "$POSTGRES_DB"`)
	if err = errors.Join(err, file.Sync(), file.Close()); err != nil {
		return "", err
	}
	return name, os.Rename(path+".partial", path)
}

// Restore mencadangkan isi sekarang, lalu menggantinya. Bila gagal, transaksi
// dibatalkan PostgreSQL sehingga data lama tetap ada.
func (i *Install) Restore(ctx context.Context, name string) (safety string, err error) {
	if !i.LocalDB {
		return "", errRemote
	}
	file, err := os.Open(filepath.Join(i.backupDir(), filepath.Base(name)))
	if err != nil {
		return "", err
	}
	defer file.Close()
	if safety, err = i.CreateBackup(ctx, "-sebelum-pulih"); err != nil {
		return "", fmt.Errorf("cadangan pengaman gagal: %w", err)
	}
	if err = i.compose(ctx, nil, nil, "stop", "api", "worker"); err != nil {
		return safety, err
	}
	err = i.compose(ctx, file, nil, "exec", "-T", "db", "sh", "-c", `exec pg_restore -U "$POSTGRES_USER" -d "$POSTGRES_DB" --clean --if-exists --no-acl --single-transaction`)
	// Layanan dinyalakan lagi walaupun pemulihan gagal.
	return safety, errors.Join(err, i.compose(context.WithoutCancel(ctx), nil, nil, "start", "api", "worker"))
}

// EnableLAN membuat akun, menyalakan penerus, dan mengembalikan kata sandinya.
// Kata sandi yang tersimpan dipakai lagi, kecuali renew meminta yang baru.
func (i *Install) EnableLAN(ctx context.Context, lan LAN, renew bool) (string, error) {
	if !i.LocalDB {
		return "", errors.New("database ini tidak dipasang oleh installer; atur aksesnya di server databasenya")
	}
	if lan.Port < 1024 || lan.Port > 65535 {
		return "", errors.New("pilih port antara 1024 dan 65535")
	}
	if i.LAN == nil || i.LAN.Port != lan.Port {
		probe, err := net.Listen("tcp4", ":"+strconv.Itoa(lan.Port))
		if err != nil {
			return "", fmt.Errorf("port %d sudah dipakai program lain", lan.Port)
		}
		probe.Close()
	}
	db, err := OpenDatabase(ctx, i.DatabaseURL, true)
	if err != nil {
		return "", err
	}
	defer db.Close()
	password := i.HomePassword()
	if renew {
		password = ""
	}
	if password, err = db.GrantHome(ctx, lan.Role, password); err != nil {
		return "", err
	}
	saved := setEnv("", map[string]string{"LAN_PASSWORD": password})
	if err = replaceFile(i.loginFile(), &saved); err != nil {
		return "", err
	}
	if err = i.SaveLAN(lan); err != nil {
		return "", err
	}
	i.LAN = &lan
	if err = i.compose(ctx, nil, nil, "up", "-d", "--no-deps", "--force-recreate", "db-lan"); err == nil {
		err = waitPort(ctx, lan.Port)
	}
	if err != nil {
		return "", errors.Join(fmt.Errorf("akses rumah gagal dinyalakan: %w", err), i.DisableLAN(context.WithoutCancel(ctx)))
	}
	return password, nil
}

func waitPort(ctx context.Context, port int) error {
	for range 20 {
		conn, err := net.DialTimeout("tcp4", "127.0.0.1:"+strconv.Itoa(port), time.Second)
		if err == nil {
			conn.Close()
			return nil
		}
		select {
		case <-ctx.Done():
			return ctx.Err()
		case <-time.After(500 * time.Millisecond):
		}
	}
	return errors.New("penerus tidak menjawab; periksa lognya")
}

func (i *Install) DisableLAN(ctx context.Context) error {
	if i.LAN == nil {
		return nil
	}
	err := i.compose(ctx, nil, nil, "rm", "--stop", "--force", "db-lan")
	if err != nil {
		return err
	}
	role := i.LAN.Role
	if err = os.Remove(i.lanFile()); err != nil && !errors.Is(err, os.ErrNotExist) {
		return err
	}
	i.LAN = nil
	_ = os.Remove(i.loginFile())
	db, err := OpenDatabase(ctx, i.DatabaseURL, true)
	if err != nil {
		return fmt.Errorf("akses ditutup, tetapi akun %s belum dinonaktifkan: %w", role, err)
	}
	defer db.Close()
	return db.RevokeHome(ctx, role)
}

// DefaultLAN mengisi port dan jaringan yang terdeteksi.
func DefaultLAN() (LAN, []Home, error) {
	homes, err := HomeNetworks()
	if err != nil {
		return LAN{}, nil, err
	}
	if len(homes) == 0 {
		return LAN{}, nil, errors.New("server ini tidak terhubung ke jaringan rumah (tidak ada alamat 192.168.x.x, 10.x.x.x, atau 172.16-31.x.x)")
	}
	lan := LAN{Port: 5432, Role: "heidisql"}
	for _, home := range homes {
		if !slices.Contains(lan.Networks, home.Network) {
			lan.Networks = append(lan.Networks, home.Network)
		}
	}
	return lan, homes, nil
}

// ForwardFromEnv dijalankan container db-lan.
func ForwardFromEnv(ctx context.Context, logf func(string, ...any)) error {
	lan, err := parseLAN(map[string]string{"LAN_PORT": os.Getenv("LAN_PORT"), "LAN_NETWORKS": os.Getenv("LAN_NETWORKS")})
	if err != nil {
		return err
	}
	listener, err := net.Listen("tcp4", ":"+strconv.Itoa(lan.Port))
	if err != nil {
		return err
	}
	logf("menerima koneksi database di port %d dari %s", lan.Port, Networks(lan.Networks))
	// Loopback hanya untuk pemeriksaan kesiapan dari server ini sendiri.
	return Forward(ctx, listener, "127.0.0.1:55432", append(lan.Networks, netip.MustParsePrefix("127.0.0.0/8")), logf)
}

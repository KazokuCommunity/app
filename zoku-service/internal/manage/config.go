// Package manage membaca keadaan server untuk zokuManage.
package manage

import (
	"bufio"
	"errors"
	"fmt"
	"maps"
	"net/netip"
	"os"
	"path/filepath"
	"strconv"
	"strings"
)

// Install adalah pemasangan Zoku yang dibuat install.sh.
type Install struct {
	Dir, Root   string
	Env         map[string]string
	DatabaseURL string
	LocalDB     bool
	LAN         *LAN
}

// LAN menyimpan akses database dari jaringan rumah.
type LAN struct {
	Port     int
	Role     string
	Networks []netip.Prefix
}

// ConfigDir mengikuti aturan yang sama dengan install.sh.
func ConfigDir() string {
	if dir := os.Getenv("ZOKU_INSTALL_CONFIG_DIR"); dir != "" {
		return dir
	}
	base := os.Getenv("XDG_CONFIG_HOME")
	if base == "" {
		home, _ := os.UserHomeDir()
		base = filepath.Join(home, ".config")
	}
	return filepath.Join(base, "zoku-install")
}

// readEnv membaca berkas KUNCI='nilai' yang ditulis installer.
func readEnv(path string) (map[string]string, error) {
	file, err := os.Open(path)
	if err != nil {
		return nil, err
	}
	defer file.Close()
	values := map[string]string{}
	lines := bufio.NewScanner(file)
	for lines.Scan() {
		key, value, ok := strings.Cut(strings.TrimPrefix(strings.TrimSpace(lines.Text()), "export "), "=")
		if !ok || strings.HasPrefix(key, "#") {
			continue
		}
		if len(value) > 1 && value[0] == '\'' && value[len(value)-1] == '\'' {
			value = strings.ReplaceAll(value[1:len(value)-1], `\'`, `'`)
		} else {
			value = strings.Trim(value, `"`)
		}
		values[strings.TrimSpace(key)] = value
	}
	return values, lines.Err()
}

func exists(path string) bool { _, err := os.Stat(path); return err == nil }

func Load(dir string) (*Install, error) {
	root, err := os.ReadFile(filepath.Join(dir, "install-root"))
	if err != nil {
		return nil, fmt.Errorf("Zoku belum terpasang di %s", dir)
	}
	install := &Install{Dir: dir, Root: strings.TrimSpace(string(root)), LocalDB: exists(filepath.Join(dir, "postgres.env"))}
	if install.Env, err = readEnv(filepath.Join(dir, "compose.env")); err != nil {
		return nil, err
	}
	if values, err := readEnv(filepath.Join(dir, "migrator.env")); err == nil {
		install.DatabaseURL = values["DATABASE_URL"]
	}
	values, err := readEnv(filepath.Join(dir, "lan.env"))
	if errors.Is(err, os.ErrNotExist) {
		return install, nil
	}
	if err != nil {
		return nil, err
	}
	if install.LAN, err = parseLAN(values); err != nil {
		return nil, fmt.Errorf("lan.env rusak: %w", err)
	}
	return install, nil
}

func parseLAN(values map[string]string) (*LAN, error) {
	port, err := strconv.ParseUint(values["LAN_PORT"], 10, 16)
	if err != nil || port < 1024 {
		return nil, errors.New("LAN_PORT tidak valid")
	}
	networks, err := ParseNetworks(values["LAN_NETWORKS"])
	if err != nil {
		return nil, err
	}
	return &LAN{Port: int(port), Role: values["LAN_ROLE"], Networks: networks}, nil
}

func ParseNetworks(text string) ([]netip.Prefix, error) {
	list := []netip.Prefix{}
	for _, part := range strings.FieldsFunc(text, func(r rune) bool { return r == ',' || r == ' ' }) {
		network, err := netip.ParsePrefix(part)
		if err != nil {
			return nil, fmt.Errorf("jaringan %q tidak valid", part)
		}
		list = append(list, network.Masked())
	}
	if len(list) == 0 {
		return nil, errors.New("jaringan yang diizinkan belum diisi")
	}
	return list, nil
}

func (l LAN) networkText() string {
	names := []string{}
	for _, network := range l.Networks {
		names = append(names, network.String())
	}
	return strings.Join(names, ",")
}

// Clone dipakai pekerjaan latar yang mengubah pengaturan.
func (i *Install) Clone() *Install {
	other := *i
	other.Env = maps.Clone(i.Env)
	return &other
}

func (i *Install) lanFile() string { return filepath.Join(i.Dir, "lan.env") }

func (i *Install) SaveLAN(lan LAN) error {
	text := fmt.Sprintf("LAN_PORT='%d'\nLAN_ROLE='%s'\nLAN_NETWORKS='%s'\n", lan.Port, lan.Role, lan.networkText())
	temp := i.lanFile() + ".tmp"
	if err := os.WriteFile(temp, []byte(text), 0o600); err != nil {
		return err
	}
	if err := os.Rename(temp, i.lanFile()); err != nil {
		return err
	}
	if i.Env["ZOKU_LAN_ENV"] != "" {
		return nil
	}
	// Pemasangan lama belum mencatat lokasi berkas ini di compose.env.
	file, err := os.OpenFile(filepath.Join(i.Dir, "compose.env"), os.O_APPEND|os.O_WRONLY, 0o600)
	if err != nil {
		return err
	}
	_, err = fmt.Fprintf(file, "\nZOKU_LAN_ENV='%s'\n", i.lanFile())
	i.Env["ZOKU_LAN_ENV"] = i.lanFile()
	return errors.Join(err, file.Close())
}

// ComposeArgs adalah argumen docker untuk pemasangan ini, sama dengan zoku-compose.
func (i *Install) ComposeArgs() []string {
	staging := filepath.Join(i.Root, "ops", "staging")
	args := []string{"compose", "--project-name", "zoku-install", "--env-file", filepath.Join(i.Dir, "compose.env"), "-f", filepath.Join(staging, "compose.yaml")}
	if i.LocalDB {
		args = append(args, "-f", filepath.Join(staging, "postgres.yaml"))
	}
	if exists(filepath.Join(i.Dir, "tls.override.yaml")) {
		args = append(args, "-f", filepath.Join(i.Dir, "tls.override.yaml"))
	}
	if exists(i.lanFile()) {
		args = append(args, "-f", filepath.Join(staging, "lan.yaml"))
	}
	return args
}

package manage

import (
	"encoding/hex"
	"fmt"
	"net/netip"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
)

// Port adalah satu alamat yang menerima koneksi.
type Port struct {
	Proto, Address, Process string
	Number, PID             int
	Local                   bool
}

func (p Port) Reach() string {
	if p.Local {
		return "server ini"
	}
	return "jaringan"
}

func hexAddress(text string) (netip.Addr, bool) {
	raw, err := hex.DecodeString(text)
	if err != nil || len(raw)%4 != 0 {
		return netip.Addr{}, false
	}
	// Kernel menulis tiap 32 bit dalam urutan byte mesin (little endian).
	for i := 0; i < len(raw); i += 4 {
		slices.Reverse(raw[i : i+4])
	}
	addr, ok := netip.AddrFromSlice(raw)
	return addr.Unmap(), ok
}

func readPorts(proc string, owner func(inode string) (string, int)) ([]Port, error) {
	list, seen := []Port{}, map[string]bool{}
	for _, name := range []string{"tcp", "tcp6", "udp", "udp6"} {
		text, err := os.ReadFile(filepath.Join(proc, "net", name))
		if err != nil {
			if name == "tcp" {
				return nil, err
			}
			continue
		}
		proto := name[:3]
		for line := range strings.Lines(string(text)) {
			f := strings.Fields(line)
			if len(f) < 10 || !strings.HasSuffix(f[0], ":") || (proto == "tcp" && f[3] != "0A") || (proto == "udp" && f[3] != "07") {
				continue
			}
			host, portHex, _ := strings.Cut(f[1], ":")
			number, err := strconv.ParseUint(portHex, 16, 16)
			addr, ok := hexAddress(host)
			if err != nil || !ok {
				continue
			}
			p := Port{Proto: proto, Address: addr.String(), Number: int(number), Local: addr.IsLoopback()}
			if addr.IsUnspecified() {
				p.Address = "semua alamat"
			}
			// Soket IPv4 dan IPv6 untuk port yang sama cukup tampil sekali.
			key := fmt.Sprint(p.Proto, p.Address, p.Number)
			if seen[key] {
				continue
			}
			seen[key] = true
			p.Process, p.PID = owner(f[9])
			list = append(list, p)
		}
	}
	slices.SortStableFunc(list, func(a, b Port) int { return a.Number - b.Number })
	return list, nil
}

var socketLink = regexp.MustCompile(`^socket:\[(\d+)\]$`)

// ReadPorts memerlukan root supaya nama program milik pengguna lain terbaca.
func ReadPorts(proc string) ([]Port, error) {
	type process struct {
		name string
		pid  int
	}
	owners := map[string]process{}
	folders, _ := os.ReadDir(proc)
	for _, folder := range folders {
		pid, err := strconv.Atoi(folder.Name())
		if err != nil {
			continue
		}
		files, err := os.ReadDir(filepath.Join(proc, folder.Name(), "fd"))
		if err != nil {
			continue
		}
		name := ""
		for _, file := range files {
			target, err := os.Readlink(filepath.Join(proc, folder.Name(), "fd", file.Name()))
			if err != nil {
				continue
			}
			if m := socketLink.FindStringSubmatch(target); m != nil {
				if name == "" {
					comm, _ := os.ReadFile(filepath.Join(proc, folder.Name(), "comm"))
					name = strings.TrimSpace(string(comm))
				}
				if _, taken := owners[m[1]]; !taken {
					owners[m[1]] = process{name, pid}
				}
			}
		}
	}
	return readPorts(proc, func(inode string) (string, int) { return owners[inode].name, owners[inode].pid })
}

// Sample adalah pembacaan sesaat; CPU dan jaringan dihitung dari selisihnya.
type Sample struct {
	cpu                                          [][2]uint64 // total, menganggur; indeks 0 gabungan
	MemoryTotal, MemoryUsed, SwapTotal, SwapUsed uint64
	Received, Sent                               uint64
	Load                                         string
	Uptime                                       float64
}

func ReadSample(proc string) (Sample, error) {
	var s Sample
	stat, err := os.ReadFile(filepath.Join(proc, "stat"))
	if err != nil {
		return s, err
	}
	for line := range strings.Lines(string(stat)) {
		f := strings.Fields(line)
		if len(f) < 6 || !strings.HasPrefix(f[0], "cpu") {
			continue
		}
		var total, idle uint64
		// Kolom 9 dan 10 (guest) sudah termasuk di user dan nice.
		for i, text := range f[1:min(len(f), 9)] {
			n, _ := strconv.ParseUint(text, 10, 64)
			total += n
			if i == 3 || i == 4 {
				idle += n
			}
		}
		s.cpu = append(s.cpu, [2]uint64{total, idle})
	}
	memory := map[string]uint64{}
	text, _ := os.ReadFile(filepath.Join(proc, "meminfo"))
	for line := range strings.Lines(string(text)) {
		if f := strings.Fields(line); len(f) >= 2 {
			n, _ := strconv.ParseUint(f[1], 10, 64)
			memory[strings.TrimSuffix(f[0], ":")] = n << 10
		}
	}
	s.MemoryTotal, s.MemoryUsed = memory["MemTotal"], memory["MemTotal"]-memory["MemAvailable"]
	s.SwapTotal, s.SwapUsed = memory["SwapTotal"], memory["SwapTotal"]-memory["SwapFree"]
	text, _ = os.ReadFile(filepath.Join(proc, "loadavg"))
	if f := strings.Fields(string(text)); len(f) >= 3 {
		s.Load = strings.Join(f[:3], " ")
	}
	text, _ = os.ReadFile(filepath.Join(proc, "uptime"))
	if f := strings.Fields(string(text)); len(f) > 0 {
		s.Uptime, _ = strconv.ParseFloat(f[0], 64)
	}
	text, _ = os.ReadFile(filepath.Join(proc, "net", "dev"))
	for line := range strings.Lines(string(text)) {
		name, rest, ok := strings.Cut(line, ":")
		f := strings.Fields(rest)
		if !ok || len(f) < 9 || virtualInterface(strings.TrimSpace(name)) {
			continue
		}
		received, _ := strconv.ParseUint(f[0], 10, 64)
		sent, _ := strconv.ParseUint(f[8], 10, 64)
		s.Received += received
		s.Sent += sent
	}
	return s, nil
}

// CPUSince mengembalikan persen pemakaian; indeks 0 gabungan, sisanya tiap inti.
func (s Sample) CPUSince(before Sample) []float64 {
	usage := []float64{}
	for i, now := range s.cpu {
		if i >= len(before.cpu) || now[0] <= before.cpu[i][0] {
			usage = append(usage, 0)
			continue
		}
		total := float64(now[0] - before.cpu[i][0])
		idle := float64(now[1]) - float64(before.cpu[i][1])
		usage = append(usage, min(100, max(0, (total-idle)/total*100)))
	}
	return usage
}

func virtualInterface(name string) bool {
	if name == "lo" {
		return true
	}
	for _, prefix := range []string{"docker", "br-", "veth", "virbr", "wt", "tun", "tap", "wg", "tailscale", "zt"} {
		if strings.HasPrefix(name, prefix) {
			return true
		}
	}
	return false
}

func Bytes(n uint64) string {
	value, unit := float64(n), 0
	units := []string{"B", "KB", "MB", "GB", "TB"}
	for value >= 1024 && unit < len(units)-1 {
		value /= 1024
		unit++
	}
	if unit == 0 || value >= 100 {
		return fmt.Sprintf("%.0f %s", value, units[unit])
	}
	return strings.Replace(fmt.Sprintf("%.1f %s", value, units[unit]), ".", ",", 1)
}

func Duration(seconds float64) string {
	minutes := int(seconds) / 60
	switch days, hours := minutes/1440, minutes/60%24; {
	case days > 0:
		return fmt.Sprintf("%d hari %d jam", days, hours)
	case hours > 0:
		return fmt.Sprintf("%d jam %d menit", hours, minutes%60)
	default:
		return fmt.Sprintf("%d menit", minutes)
	}
}

var escapes = regexp.MustCompile("\x1b\\[[0-9;?]*[ -/]*[@-~]|\x1b\\][^\x07\x1b]*(\x07|\x1b\\\\)?|\x1b.|\u009b[0-9;?]*[ -/]*[@-~]")

// Clean membuang kode terminal: isi log dan database tidak boleh mengendalikan layar admin.
func Clean(text string) string {
	text = escapes.ReplaceAllString(text, "")
	return strings.Map(func(r rune) rune {
		if r < ' ' || r >= 0x7f && r < 0xa0 {
			return -1
		}
		return r
	}, strings.NewReplacer("\t", "    ", "\r\n", " ", "\n", " ").Replace(text))
}

package manage

import (
	"context"
	"io"
	"net"
	"net/netip"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"
)

func write(t *testing.T, root string, files map[string]string) {
	t.Helper()
	for name, text := range files {
		path := filepath.Join(root, name)
		if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(path, []byte(text), 0o600); err != nil {
			t.Fatal(err)
		}
	}
}

func TestLayananDocker(t *testing.T) {
	out := `{"ID":"aaa","Names":"zoku-install-api-1","State":"running","Status":"Up 3 hours","Labels":"com.docker.compose.project=zoku-install,com.docker.compose.service=api,x=a,b"}
{"ID":"bbb","Names":"blog","State":"exited","Status":"Exited (1) 2 days ago","Labels":""}
{"ID":"ccc","Names":"zoku-install-db-1","State":"running","Status":"Up 3 hours (unhealthy)","Labels":"com.docker.compose.service=db,com.docker.compose.project=zoku-install"}
rusak`
	list := ParseContainers([]byte(out))
	if len(list) != 3 || list[0].Label != "API" || !list[0].Zoku || !list[0].Running || list[1].Label != "PostgreSQL" || !list[1].Trouble {
		t.Fatalf("%+v", list)
	}
	if blog := list[2]; blog.Name != "blog" || blog.Zoku || blog.Running || !blog.Trouble {
		t.Fatalf("container lain harus di belakang: %+v", blog)
	}
	stats := ParseStats([]byte(`{"ID":"aaa","CPUPerc":"1.25%","MemUsage":"20MiB / 1.8GiB"}`))
	if stats["aaa"].CPU != "1.25%" || stats["aaa"].Memory != "20MiB" {
		t.Fatalf("%+v", stats)
	}
}

func TestLayananSistem(t *testing.T) {
	rc := "Runlevel: default\n sshd                 [  started  ]\n docker               [  started 01:02:03 (0) ]\nDynamic Runlevel: manual\n crond                [  crashed  ]\n sshd                 [  started  ]\n chronyd              [  stopped  ]\n"
	list := ParseOpenRC([]byte(rc))
	if len(list) != 4 || list[0].Name != "sshd" || !list[0].Running || !list[1].Running || !list[2].Trouble || list[3].Running || list[3].Trouble {
		t.Fatalf("%+v", list)
	}
	sd := "ssh.service loaded active running OpenBSD Secure Shell server\nfoo.service loaded failed failed Foo\nbar.service not-found inactive dead bar\n"
	list = ParseSystemd([]byte(sd))
	if len(list) != 2 || list[0].Name != "ssh" || !list[0].Running || !list[1].Trouble {
		t.Fatalf("%+v", list)
	}
}

func TestPort(t *testing.T) {
	root := t.TempDir()
	write(t, root, map[string]string{
		"net/tcp":  "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n   0: 0100007F:D8F0 00000000:0000 0A 00000000:00000000 00:00000000 00000000     0        0 101 1\n   1: 00000000:01BB 00000000:0000 0A 00000000:00000000 00:00000000 00000000     0        0 102 1\n   2: 0100007F:1F90 0100007F:9999 01 00000000:00000000 00:00000000 00000000     0        0 103 1\n",
		"net/tcp6": "  sl  local_address                         remote_address                        st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n   0: 00000000000000000000000000000000:01BB 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000     0        0 104 1\n   1: 00000000000000000000000001000000:0277 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000     0        0 105 1\n",
		"net/udp":  "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n   0: 0A01A8C0:0044 00000000:0000 07 00000000:00000000 00:00000000 00000000     0        0 106 1\n",
		"77/comm":  "caddy\n",
	})
	owner := func(inode string) (string, int) {
		if inode == "102" || inode == "104" {
			return "caddy", 77
		}
		return "", 0
	}
	ports, err := readPorts(root, owner)
	if err != nil {
		t.Fatal(err)
	}
	got := []string{}
	for _, p := range ports {
		got = append(got, strings.Join([]string{p.Proto, p.Address, p.Process, p.Reach()}, "|"))
	}
	want := []string{"udp|192.168.1.10||jaringan", "tcp|semua alamat|caddy|jaringan", "tcp|::1||server ini", "tcp|127.0.0.1||server ini"}
	if strings.Join(got, "\n") != strings.Join(want, "\n") || ports[1].Number != 443 || ports[3].Number != 55536 {
		t.Fatalf("%v", got)
	}
}

func TestSumberDaya(t *testing.T) {
	root := t.TempDir()
	write(t, root, map[string]string{
		"stat":    "cpu  100 0 100 800 0 0 0 0 0 0\ncpu0 100 0 100 800 0 0 0 0 0 0\nintr 1\n",
		"meminfo": "MemTotal: 2000 kB\nMemFree: 100 kB\nMemAvailable: 500 kB\nSwapTotal: 1000 kB\nSwapFree: 750 kB\n",
		"loadavg": "0.50 0.40 0.30 1/100 999\n", "uptime": "90061.5 1.0\n",
		"net/dev": "Inter-|   Receive  |  Transmit\n face |bytes\n    lo: 999 0 0 0 0 0 0 0 999 0 0 0 0 0 0 0\n  eth0: 1000 1 0 0 0 0 0 0 500 1 0 0 0 0 0 0\nveth1a: 7 0 0 0 0 0 0 0 7 0 0 0 0 0 0 0\n",
	})
	first, err := ReadSample(root)
	if err != nil {
		t.Fatal(err)
	}
	write(t, root, map[string]string{"stat": "cpu  150 0 150 900 0 0 0 0 0 0\ncpu0 150 0 150 900 0 0 0 0 0 0\n"})
	second, _ := ReadSample(root)
	if usage := second.CPUSince(first); len(usage) != 2 || usage[0] != 50 {
		t.Fatalf("CPU %v", usage)
	}
	if second.MemoryUsed != 1500<<10 || second.SwapUsed != 250<<10 || second.Received != 1000 || second.Sent != 500 || second.Load != "0.50 0.40 0.30" {
		t.Fatalf("%+v", second)
	}
	if Duration(second.Uptime) != "1 hari 1 jam" || Bytes(1536<<20) != "1,5 GB" || Bytes(900) != "900 B" {
		t.Fatal(Duration(second.Uptime), Bytes(1536<<20))
	}
}

func TestKonfigurasi(t *testing.T) {
	dir := t.TempDir()
	write(t, dir, map[string]string{
		"install-root": "/opt/zoku/server-v0.3.0\n", "components": "1 1 1\n", "compose.env": "WEB_HOST='zokuy.net'\n",
		"postgres.env": "POSTGRES_USER='kazoku'\n", "migrator.env": "DATABASE_URL='postgres://kazoku:it\\'s@127.0.0.1:55432/data?sslmode=disable'\n",
	})
	install, err := Load(dir)
	if err != nil {
		t.Fatal(err)
	}
	if !install.LocalDB || install.DatabaseURL != "postgres://kazoku:it's@127.0.0.1:55432/data?sslmode=disable" || install.Env["WEB_HOST"] != "zokuy.net" {
		t.Fatalf("%+v", install)
	}
	args := strings.Join(install.ComposeArgs(), " ")
	if !strings.Contains(args, "postgres.yaml") || strings.Contains(args, "lan.yaml") {
		t.Fatal(args)
	}
	if err = install.SaveLAN(LAN{Port: 5432, Role: "heidisql", Networks: []netip.Prefix{netip.MustParsePrefix("192.168.1.0/24")}}); err != nil {
		t.Fatal(err)
	}
	if install, err = Load(dir); err != nil || install.LAN == nil || install.LAN.Port != 5432 || !strings.Contains(strings.Join(install.ComposeArgs(), " "), "lan.yaml") {
		t.Fatalf("%v %+v", err, install.LAN)
	}
	if install.Env["ZOKU_LAN_ENV"] != filepath.Join(dir, "lan.env") {
		t.Fatal("lokasi lan.env tidak dicatat")
	}
	if _, err = Load(t.TempDir()); err == nil {
		t.Fatal("folder tanpa instalasi diterima")
	}
}

func TestJaringanRumah(t *testing.T) {
	addr := func(text string) *net.IPNet {
		ip, network, _ := net.ParseCIDR(text)
		network.IP = ip
		return network
	}
	list := homeNetworks([]iface{
		{"lo", []net.Addr{addr("127.0.0.1/8")}}, {"docker0", []net.Addr{addr("172.17.0.1/16")}}, {"br-12ab", []net.Addr{addr("172.18.0.1/16")}},
		{"eth0", []net.Addr{addr("192.168.1.10/24"), addr("fe80::1/64")}}, {"eth1", []net.Addr{addr("203.0.113.5/24")}}, {"wt0", []net.Addr{addr("100.64.1.1/16")}},
	})
	if len(list) != 1 || list[0].Address.String() != "192.168.1.10" || list[0].Network.String() != "192.168.1.0/24" {
		t.Fatalf("%+v", list)
	}
}

func TestPenerusHanyaMenerimaJaringanRumah(t *testing.T) {
	target, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	defer target.Close()
	go func() {
		for {
			conn, err := target.Accept()
			if err != nil {
				return
			}
			go func() { defer conn.Close(); _, _ = io.Copy(conn, conn) }()
		}
	}()
	try := func(network string) string {
		listener, err := net.Listen("tcp4", "127.0.0.1:0")
		if err != nil {
			t.Fatal(err)
		}
		ctx, stop := context.WithCancel(t.Context())
		done := make(chan error, 1)
		go func() {
			done <- Forward(ctx, listener, target.Addr().String(), []netip.Prefix{netip.MustParsePrefix(network)}, t.Logf)
		}()
		conn, err := net.Dial("tcp", listener.Addr().String())
		if err != nil {
			t.Fatal(err)
		}
		_ = conn.SetDeadline(time.Now().Add(3 * time.Second))
		_, _ = conn.Write([]byte("halo"))
		_ = conn.(*net.TCPConn).CloseWrite()
		reply, _ := io.ReadAll(conn)
		conn.Close()
		stop()
		if err = <-done; err != nil {
			t.Fatal(err)
		}
		return string(reply)
	}
	if got := try("127.0.0.0/8"); got != "halo" {
		t.Fatalf("jaringan yang diizinkan: %q", got)
	}
	if got := try("192.168.1.0/24"); got != "" {
		t.Fatalf("jaringan lain harus ditolak: %q", got)
	}
}

func TestTeksDibersihkan(t *testing.T) {
	if got := Clean("\x1b[31mmerah\x1b[0m\x07\ta\r\nb\x1b]0;judul\x07c\u009b2J"); got != "merah    a bc" {
		t.Fatalf("%q", got)
	}
}

func TestPerintahTidakMenimpaProgramLain(t *testing.T) {
	dir := t.TempDir()
	if err := InstallCommand("/root/it's/zoku-install", dir); err != nil {
		t.Fatal(err)
	}
	script, _ := os.ReadFile(filepath.Join(dir, "zokumanage"))
	if !strings.Contains(string(script), `ZOKU_INSTALL_CONFIG_DIR='/root/it'\''s/zoku-install'`) {
		t.Fatal(string(script))
	}
	if err := InstallCommand("/lain", dir); err != nil {
		t.Fatalf("pemasangan ulang: %v", err)
	}
	write(t, dir, map[string]string{"zokuManage": "#!/bin/sh\necho milik orang\n"})
	if err := InstallCommand("/lain", dir); err == nil {
		t.Fatal("program lain ditimpa")
	}
}

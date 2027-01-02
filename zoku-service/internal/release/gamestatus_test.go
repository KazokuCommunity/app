package release

import (
	"bufio"
	"io"
	"net"
	"testing"
	"time"
)

// minecraftPalsu menerima satu koneksi, membaca handshake dan permintaan status,
// lalu membalas dengan byte yang diberikan.
func minecraftPalsu(t *testing.T, reply []byte) (string, <-chan []byte) {
	t.Helper()
	l, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { l.Close() })
	seen := make(chan []byte, 1)
	go func() {
		c, err := l.Accept()
		if err != nil {
			return
		}
		defer c.Close()
		c.SetDeadline(time.Now().Add(2 * time.Second))
		r := bufio.NewReader(c)
		var got []byte
		for range 2 {
			n, err := readVarInt(r)
			if err != nil {
				return
			}
			packet := make([]byte, n)
			if _, err := io.ReadFull(r, packet); err != nil {
				return
			}
			got = append(got, packet...)
		}
		seen <- got
		c.Write(reply)
	}()
	return l.Addr().String(), seen
}

func statusPacket(json string) []byte {
	body := append([]byte{0}, appendVarInt(nil, len(json))...)
	body = append(body, json...)
	return append(appendVarInt(nil, len(body)), body...)
}

func TestVarInt(t *testing.T) {
	for value, want := range map[int]string{0: "\x00", 127: "\x7f", 128: "\x80\x01", 25565: "\xdd\xc7\x01"} {
		if got := string(appendVarInt(nil, value)); got != want {
			t.Errorf("appendVarInt(%d) = %q, mau %q", value, got, want)
		}
	}
}

func TestPingPlayers(t *testing.T) {
	addr, seen := minecraftPalsu(t, statusPacket(`{"version":{"name":"1.21.1"},"players":{"max":50,"online":12},"description":"x"}`))
	players, open := pingGame(addr, time.Second)
	if !open || players == nil || players.Online != 12 || players.Max != 50 {
		t.Fatalf("players=%+v open=%v", players, open)
	}
	// Handshake: id 0, protokol, alamat, port, lalu keadaan 1; disusul permintaan status.
	got := <-seen
	if got[0] != 0 || got[len(got)-2] != 1 || got[len(got)-1] != 0 {
		t.Fatalf("permintaan = %x", got)
	}
}

func TestGamePingReusesResultAndFollowsAddress(t *testing.T) {
	var cache gamePingCache
	addr, _ := minecraftPalsu(t, statusPacket(`{"players":{"max":50,"online":12}}`))
	start := time.Now()
	first, online := cache.status(addr)
	cold := time.Since(start)
	if !online || first == nil || first.Online != 12 {
		t.Fatalf("cold ping: %+v online=%v", first, online)
	}
	start = time.Now()
	next, online := cache.status(addr)
	t.Logf("cold ping %s, reused ping %s", cold, time.Since(start))
	if !online || next != first {
		t.Fatalf("cached ping: %+v online=%v", next, online)
	}
	other, _ := minecraftPalsu(t, statusPacket(`{"players":{"max":50,"online":4}}`))
	players, online := cache.status(other)
	if !online || players == nil || players.Online != 4 {
		t.Fatalf("new address: %+v online=%v", players, online)
	}
}

func TestPingTanpaJawabanStatus(t *testing.T) {
	// Port terbuka tetapi balasannya rusak, terlalu besar, atau tanpa data pemain.
	for name, reply := range map[string][]byte{
		"kosong":        nil,
		"sampah":        []byte("HTTP/1.1 400 Bad Request\r\n\r\n"),
		"terlalu besar": appendVarInt(nil, 1<<30),
		"tanpa pemain":  statusPacket(`{"description":"x"}`),
		"angka negatif": statusPacket(`{"players":{"max":-1,"online":-5}}`),
	} {
		addr, _ := minecraftPalsu(t, reply)
		if players, open := pingGame(addr, time.Second); !open || players != nil {
			t.Errorf("%s: players=%+v open=%v", name, players, open)
		}
	}
}

func TestPingServerMati(t *testing.T) {
	l, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	addr := l.Addr().String()
	l.Close()
	if players, open := pingGame(addr, 500*time.Millisecond); open || players != nil {
		t.Fatalf("players=%+v open=%v", players, open)
	}
}

func TestDiscordInvite(t *testing.T) {
	for _, ok := range []string{"https://discord.gg/abc123", "https://discord.com/invite/abc-123", " https://discord.gg/abc \n"} {
		if discordInvite(ok) == "" {
			t.Errorf("%q ditolak", ok)
		}
	}
	for _, bad := range []string{
		"", "http://discord.gg/abc", "https://discord.gg/", "https://discord.com/channels/1",
		"https://jahat.example/discord.gg/abc", "https://discord.gg.jahat.example/abc",
		"https://user@discord.gg/abc", "https://discord.gg:8443/abc", "file:///C:/x.exe",
	} {
		if got := discordInvite(bad); got != "" {
			t.Errorf("%q diterima sebagai %q", bad, got)
		}
	}
}

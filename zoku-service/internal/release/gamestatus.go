package release

import (
	"bufio"
	"encoding/binary"
	"encoding/json"
	"errors"
	"io"
	"net"
	"net/url"
	"strconv"
	"strings"
	"sync"
	"time"
)

type gamePlayers struct {
	Online int `json:"online"`
	Max    int `json:"max"`
}

// The public website, launcher, and Panel share a short-lived ping result.
// Keep the address in the key so Panel changes take effect on the next request.
type gamePingCache struct {
	mu      sync.Mutex
	address string
	checked time.Time
	players *gamePlayers
	online  bool
}

func (c *gamePingCache) status(address string) (*gamePlayers, bool) {
	c.mu.Lock()
	defer c.mu.Unlock()
	if c.address != address || time.Since(c.checked) >= 10*time.Second {
		c.players, c.online = pingGame(address, 2*time.Second)
		c.address, c.checked = address, time.Now()
	}
	return c.players, c.online
}

// Balasan status bisa memuat ikon server (base64), jadi batasnya longgar.
const statusLimit = 256 << 10

func appendVarInt(b []byte, value int) []byte {
	return binary.AppendUvarint(b, uint64(uint32(value)))
}

func readVarInt(r io.ByteReader) (int, error) {
	value, err := binary.ReadUvarint(r)
	if err != nil || value > 1<<31-1 {
		return 0, errors.New("varint tidak valid")
	}
	return int(value), nil
}

// pingGame memakai Server List Ping Minecraft. open berarti port menerima
// koneksi; players nil bila server tidak menjawab status dengan data pemain.
func pingGame(addr string, timeout time.Duration) (players *gamePlayers, open bool) {
	deadline := time.Now().Add(timeout)
	conn, err := net.DialTimeout("tcp", addr, timeout)
	if err != nil {
		return nil, false
	}
	defer conn.Close()
	_ = conn.SetDeadline(deadline)
	players, _ = queryPlayers(conn, addr)
	return players, true
}

func queryPlayers(conn net.Conn, addr string) (*gamePlayers, error) {
	host, port, err := net.SplitHostPort(addr)
	if err != nil {
		return nil, err
	}
	number, err := strconv.ParseUint(port, 10, 16)
	if err != nil {
		return nil, err
	}
	// Paket 0x00, protokol 767 (1.21.1), alamat, port, lalu keadaan "status".
	hello := appendVarInt([]byte{0}, 767)
	hello = append(appendVarInt(hello, len(host)), host...)
	hello = append(binary.BigEndian.AppendUint16(hello, uint16(number)), 1)
	request := append(appendVarInt(nil, len(hello)), hello...)
	if _, err = conn.Write(append(request, 1, 0)); err != nil {
		return nil, err
	}
	r := bufio.NewReader(conn)
	size, err := readVarInt(r)
	if err != nil || size < 1 || size > statusLimit {
		return nil, errors.New("panjang status tidak valid")
	}
	packet := io.LimitReader(r, int64(size))
	body := bufio.NewReader(packet)
	if id, err := readVarInt(body); err != nil || id != 0 {
		return nil, errors.New("paket status tidak dikenal")
	}
	length, err := readVarInt(body)
	if err != nil || length > size {
		return nil, errors.New("panjang JSON tidak valid")
	}
	var reply struct {
		Players *gamePlayers `json:"players"`
	}
	if err = json.NewDecoder(io.LimitReader(body, int64(length))).Decode(&reply); err != nil {
		return nil, err
	}
	if p := reply.Players; p == nil || p.Online < 0 || p.Max < 0 {
		return nil, errors.New("data pemain tidak ada")
	}
	return reply.Players, nil
}

// gameAddress melengkapi port bawaan Minecraft; kosong berarti tidak diisi.
func gameAddress(value string) (string, bool) {
	value = strings.TrimSpace(value)
	if value == "" {
		return "", true
	}
	host, port, err := net.SplitHostPort(value)
	if err != nil {
		host, port, err = net.SplitHostPort(value + ":25565")
	}
	number, portErr := strconv.ParseUint(port, 10, 16)
	if err != nil || portErr != nil || number == 0 || host == "" || len(value) > 253 ||
		strings.ContainsAny(host, " /\\?#@") {
		return "", false
	}
	return net.JoinHostPort(host, port), true
}

// discordInvite mengembalikan undangan yang aman dibuka launcher, atau kosong.
func discordInvite(value string) string {
	value = strings.TrimSpace(value)
	u, err := url.Parse(value)
	if err != nil || u.Scheme != "https" || u.User != nil {
		return ""
	}
	code := ""
	switch u.Host {
	case "discord.gg":
		code = strings.TrimPrefix(u.Path, "/")
	case "discord.com":
		code, _ = strings.CutPrefix(u.Path, "/invite/")
	}
	if code == "" || strings.Contains(code, "/") {
		return ""
	}
	return value
}

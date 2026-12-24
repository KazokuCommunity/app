package manage

import (
	"context"
	"errors"
	"io"
	"net"
	"net/netip"
	"strings"
	"sync"
	"time"
)

// Home adalah alamat server di satu jaringan rumah.
type Home struct {
	Interface string
	Address   netip.Addr
	Network   netip.Prefix
}

type iface struct {
	name  string
	addrs []net.Addr
}

func homeNetworks(list []iface) []Home {
	found := []Home{}
	for _, item := range list {
		if virtualInterface(item.name) {
			continue
		}
		for _, addr := range item.addrs {
			prefix, err := netip.ParsePrefix(addr.String())
			if err == nil && prefix.Addr().Is4() && prefix.Addr().IsPrivate() {
				found = append(found, Home{item.name, prefix.Addr(), prefix.Masked()})
			}
		}
	}
	return found
}

// HomeNetworks mencari jaringan privat tempat server terhubung, tanpa Docker dan VPN.
func HomeNetworks() ([]Home, error) {
	interfaces, err := net.Interfaces()
	if err != nil {
		return nil, err
	}
	list := []iface{}
	for _, item := range interfaces {
		if item.Flags&net.FlagUp == 0 {
			continue
		}
		if addrs, err := item.Addrs(); err == nil {
			list = append(list, iface{item.Name, addrs})
		}
	}
	return homeNetworks(list), nil
}

const maxForwarded = 64

// Forward meneruskan koneksi ke database, hanya dari jaringan yang diizinkan.
// Penerus terpisah ini membuat database sendiri tetap hanya mendengarkan loopback,
// dan perubahan alamat IP server tidak menghentikan database.
func Forward(ctx context.Context, listener net.Listener, target string, allowed []netip.Prefix, logf func(string, ...any)) error {
	var active sync.WaitGroup
	defer active.Wait()
	ctx, cancel := context.WithCancel(ctx)
	defer cancel()
	stop := context.AfterFunc(ctx, func() { listener.Close() })
	defer stop()
	slots := make(chan struct{}, maxForwarded)
	for {
		client, err := listener.Accept()
		if err != nil {
			if ctx.Err() != nil {
				return nil
			}
			var temporary net.Error
			if errors.As(err, &temporary) && temporary.Timeout() {
				continue
			}
			return err
		}
		remote, err := netip.ParseAddrPort(client.RemoteAddr().String())
		permitted := false
		for _, network := range allowed {
			permitted = permitted || err == nil && network.Contains(remote.Addr().Unmap())
		}
		if !permitted {
			logf("ditolak: %s di luar jaringan rumah", client.RemoteAddr())
			client.Close()
			continue
		}
		select {
		case slots <- struct{}{}:
		default:
			logf("ditolak: sudah ada %d koneksi", maxForwarded)
			client.Close()
			continue
		}
		active.Add(1)
		go func() {
			defer active.Done()
			defer func() { <-slots }()
			defer client.Close()
			server, err := net.DialTimeout("tcp", target, 5*time.Second)
			if err != nil {
				logf("database tidak menjawab: %v", err)
				return
			}
			defer server.Close()
			logf("tersambung: %s", remote.Addr())
			release := context.AfterFunc(ctx, func() { client.Close(); server.Close() })
			defer release()
			pipe(client.(*net.TCPConn), server.(*net.TCPConn))
		}()
	}
}

func pipe(a, b *net.TCPConn) {
	var both sync.WaitGroup
	copyHalf := func(to, from *net.TCPConn) {
		defer both.Done()
		_, _ = io.Copy(to, from)
		_ = to.CloseWrite()
	}
	both.Add(2)
	go copyHalf(a, b)
	go copyHalf(b, a)
	both.Wait()
}

func Networks(list []netip.Prefix) string {
	return strings.ReplaceAll(LAN{Networks: list}.networkText(), ",", ", ")
}

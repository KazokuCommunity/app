//go:build !linux

package manage

import "errors"

// zokuManage hanya dipakai di server Linux; ini supaya paket tetap terkompilasi di Windows.
func DiskUsage(string) (used, total uint64, err error) {
	return 0, 0, errors.New("hanya tersedia di Linux")
}

package manage

import "syscall"

func DiskUsage(path string) (used, total uint64, err error) {
	var s syscall.Statfs_t
	if err = syscall.Statfs(path, &s); err != nil {
		return
	}
	size := uint64(s.Bsize)
	return (s.Blocks - s.Bfree) * size, (s.Blocks - s.Bfree + s.Bavail) * size, nil
}

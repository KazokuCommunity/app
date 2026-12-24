package manage

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"strings"
)

const commandMark = "# Dibuat installer Zoku"

// InstallCommand memasang perintah zokuManage di folder PATH. Skripnya membaca
// lokasi paket yang sedang aktif, jadi tetap benar setelah update.
func InstallCommand(config, dir string) error {
	quote := func(text string) string { return "'" + strings.ReplaceAll(text, "'", `'\''`) + "'" }
	script := fmt.Sprintf(`#!/bin/sh
%s
ZOKU_INSTALL_CONFIG_DIR=%s
export ZOKU_INSTALL_CONFIG_DIR
root=$(cat "$ZOKU_INSTALL_CONFIG_DIR/install-root") || exit 1
exec "$root/ops/build/bin/zokumanage" "$@"
`, commandMark, quote(config))
	if err := os.MkdirAll(dir, 0o755); err != nil {
		return err
	}
	// Dua penulisan, karena Linux membedakan huruf besar dan kecil.
	for _, name := range []string{"zokuManage", "zokumanage"} {
		path := filepath.Join(dir, name)
		if old, err := os.ReadFile(path); err == nil && !strings.Contains(string(old), commandMark) {
			return fmt.Errorf("%s sudah dipakai program lain", path)
		} else if err != nil && !errors.Is(err, os.ErrNotExist) {
			return err
		}
		if err := os.WriteFile(path+".tmp", []byte(script), 0o755); err != nil {
			return err
		}
		// umask installer membatasi berkas baru; perintah ini boleh dibaca semua pengguna.
		if err := errors.Join(os.Chmod(path+".tmp", 0o755), os.Rename(path+".tmp", path)); err != nil {
			return err
		}
	}
	return nil
}

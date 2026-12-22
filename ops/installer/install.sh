#!/bin/sh
set -eu
umask 077
cd "$(dirname "$0")"
base=${XDG_DATA_HOME:-"$HOME/.local/share"}/Kazoku/launcher
bin=$HOME/.local/bin
mkdir -p "$base" "$bin"
entry=$bin/zoku-launcher
if [ -e "$entry" ] || [ -L "$entry" ]; then
  case "$(readlink "$entry")" in
    "$base"/release-*/zoku-launcher) ;;
    *) echo "Tujuan sudah dipakai aplikasi lain" >&2; exit 1 ;;
  esac
fi
if [ "${1:-}" = --rollback ]; then
  dest=$(readlink "$base/previous")
  case "$dest" in "$base"/release-*/zoku-launcher) test -x "$dest";; *) exit 1;; esac
else
  dest=$(mktemp -d "$base/release-XXXXXXXX")/zoku-launcher
  install -m 755 zoku-launcher "$dest"
fi
if [ -L "$entry" ]; then
  ln -s "$(readlink "$entry")" "$base/.prev-$$"
  mv -Tf "$base/.prev-$$" "$base/previous"
fi
ln -s "$dest" "$bin/.zoku-$$"
mv -Tf "$bin/.zoku-$$" "$entry"
printf 'Buka %s\n' "$entry"

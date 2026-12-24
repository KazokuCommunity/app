#!/bin/sh
# Pasang ZokuLauncher di Linux. Pertanyaan muncul bila dijalankan dari terminal.
set -eu
umask 077
cd "$(dirname "$0")"

usage() {
  cat <<'TEKS'
Pemakaian: sh install.sh [opsi]
  --dir FOLDER   folder pemasangan
  --desktop      buat shortcut di desktop
  --no-desktop   jangan buat shortcut di desktop
  --open         buka ZokuLauncher setelah selesai
  --rollback     kembali ke versi sebelumnya
TEKS
}
die() { printf '%s\n' "$*" >&2; exit 1; }

folder='' desktop='' open='' rollback=0
while [ $# -gt 0 ]; do
  case "$1" in
    --dir) [ $# -ge 2 ] || die 'Isi folder setelah --dir.'; folder=$2; shift ;;
    --desktop) desktop=y ;;
    --no-desktop) desktop=n ;;
    --open) open=y ;;
    --rollback) rollback=1 ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; exit 2 ;;
  esac
  shift
done

data=${XDG_DATA_HOME:-"$HOME/.local/share"}
record=${XDG_CONFIG_HOME:-"$HOME/.config"}/zoku-launcher/folder
bin=$HOME/.local/bin
entry=$bin/zoku-launcher
base=$data/Kazoku/launcher
if [ -f "$record" ]; then base=$(cat "$record"); fi

# Tautan lama hanya boleh diganti bila memang milik pemasangan ini.
if [ -e "$entry" ] || [ -L "$entry" ]; then
  case "$(readlink "$entry")" in
    "$base"/release-*/zoku-launcher) ;;
    *) die "$entry sudah dipakai aplikasi lain." ;;
  esac
fi
link() {
  ln -s "$1" "$bin/.zoku-$$"
  mv -Tf "$bin/.zoku-$$" "$entry"
}

if [ "$rollback" = 1 ]; then
  dest=$(readlink "$base/previous") || die 'Belum ada versi sebelumnya.'
  case "$dest" in "$base"/release-*/zoku-launcher) [ -x "$dest" ] ;; *) false ;; esac || die 'Versi sebelumnya tidak ditemukan.'
  ln -s "$(readlink "$entry")" "$base/.prev-$$"
  mv -Tf "$base/.prev-$$" "$base/previous"
  link "$dest"
  printf 'Kembali ke versi sebelumnya. Buka %s\n' "$entry"
  exit 0
fi

[ -f zoku-launcher ] || die 'Berkas zoku-launcher tidak ada. Ekstrak seluruh arsip dulu.'
ask() {
  printf '%s [%s]: ' "$1" "$2" >&2
  read -r reply || reply=''
  printf '%s' "${reply:-$2}"
}
yes_no() {
  while :; do
    case "$(ask "$1 (y/n)" "$2")" in
      [yY]|ya|Ya) printf y; return ;;
      [nN]|tidak|Tidak) printf n; return ;;
    esac
  done
}
if [ -z "$folder" ]; then
  if [ -t 0 ]; then folder=$(ask 'Folder pemasangan' "$base"); else folder=$base; fi
fi
case "$folder" in "~/"*) folder=$HOME/${folder#"~/"} ;; esac
case "$folder" in /*) ;; *) die 'Gunakan folder dengan jalur lengkap, misalnya /home/nama/ZokuLauncher.' ;; esac
folder=${folder%/}
mkdir -p "$folder" "$bin" "$(dirname "$record")" "$data/applications" 2>/dev/null && [ -w "$folder" ] ||
  die "Folder $folder tidak bisa ditulisi. Pilih folder lain."

dest=$(mktemp -d "$folder/release-XXXXXXXX")/zoku-launcher
install -m 755 zoku-launcher "$dest"
icon=$folder/zoku-launcher.png
if [ -f zoku-launcher.png ]; then install -m 644 zoku-launcher.png "$icon"; fi
if [ -L "$entry" ] && [ "$folder" = "$base" ]; then
  ln -s "$(readlink "$entry")" "$folder/.prev-$$"
  mv -Tf "$folder/.prev-$$" "$folder/previous"
fi
link "$dest"
printf '%s\n' "$folder" > "$record"

# Tanda kutip dan garis miring terbalik perlu diloloskan di berkas .desktop.
quoted=$(printf '%s' "$entry" | sed 's/[\\"`$]/\\\\&/g')
menu=$data/applications/zoku-launcher.desktop
cat > "$menu" <<TEKS
[Desktop Entry]
Type=Application
Name=ZokuLauncher
Comment=Main di server Minecraft Kazoku
Exec="$quoted"
Icon=$icon
Terminal=false
Categories=Game;
TEKS
chmod 644 "$menu"
printf 'ZokuLauncher terpasang di %s\n' "$folder"

screen=$(xdg-user-dir DESKTOP 2>/dev/null) || screen=$HOME/Desktop
shortcut=$screen/zoku-launcher.desktop
if [ -z "$desktop" ] && [ -t 0 ] && [ -d "$screen" ]; then desktop=$(yes_no 'Buat shortcut di desktop' y); fi
case "$desktop" in
  y)
    if [ -d "$screen" ]; then
      install -m 755 "$menu" "$shortcut"
      # GNOME meminta persetujuan sebelum shortcut bisa dibuka.
      gio set "$shortcut" metadata::trusted true 2>/dev/null || true
      printf 'Shortcut dibuat di %s\n' "$shortcut"
    else printf 'Folder desktop tidak ditemukan, shortcut dilewati.\n'; fi ;;
  n) rm -f "$shortcut" ;;
esac
if [ -z "$open" ] && [ -t 0 ]; then open=$(yes_no 'Buka ZokuLauncher sekarang' y); fi
if [ "$open" = y ]; then
  # Lepas dari terminal, supaya launcher tetap terbuka saat terminal ditutup.
  if command -v setsid >/dev/null; then setsid "$entry" </dev/null >/dev/null 2>&1 &
  else nohup "$entry" </dev/null >/dev/null 2>&1 & fi
  sleep 1
else printf 'Buka lewat menu aplikasi atau jalankan %s\n' "$entry"; fi

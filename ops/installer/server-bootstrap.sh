#!/usr/bin/env bash
set -euo pipefail
umask 077

tag='@@TAG@@'
checksum='@@SHA256@@'
mode='@@MODE@@'
asset='zoku-server-linux-amd64.tar.gz'
# Repo rilis hanya berisi hasil build; get.zokuy.net mengarah ke rilis terbarunya.
url="https://github.com/KazokuCommunity/get/releases/download/$tag/$asset"

die() { printf 'Zoku: %s\n' "$*" >&2; exit 1; }

main() {
  case "${1:-}" in
    -h|--help)
      if [[ $mode == update ]]; then
        printf 'Update paket server Zoku ke %s. Gunakan akun yang memasang Zoku.\nOpsi: --smtp untuk mengatur email ZokuAccount.\n' "$tag"
      else
        printf 'Installer server Zoku untuk Linux AMD64.\nOpsi: --configure-only untuk menyimpan konfigurasi tanpa menjalankan Docker.\n'
      fi
      return
      ;;
    ''|--configure-only|--smtp) ;;
    *) die 'Opsi tidak dikenal. Gunakan --help.' ;;
  esac
  (( $# <= 1 )) || die 'Gunakan maksimal satu opsi.'
  [[ $(uname -s) == Linux && $(uname -m) == x86_64 ]] || die 'Paket ini memerlukan Linux AMD64.'
  [[ $tag =~ ^server-v[0-9]+\.[0-9]+\.[0-9]+$ && $checksum =~ ^[0-9a-f]{64}$ ]] ||
    die 'Gunakan install.sh dari https://get.zokuy.net/install.sh.'
  if [[ $mode == update ]]; then
    [[ ${1:-} == '' || $1 == --smtp ]] || die 'Opsi update yang tersedia: --smtp, --help.'
    local config=${ZOKU_INSTALL_CONFIG_DIR:-"${XDG_CONFIG_HOME:-"$HOME/.config"}/zoku-install"}
    [[ -f $config/install-root ]] || die 'Instalasi Zoku tidak ditemukan.'
    if [[ ${1:-} == --smtp && ! -t 0 ]]; then
      if ! { exec 3</dev/tty; } 2>/dev/null; then
        die 'Pengaturan SMTP memerlukan terminal interaktif.'
      fi
    fi
  else
    [[ ${1:-} != --smtp ]] || die 'Gunakan --smtp dengan update.sh.'
  fi

  local base target tmp digest
  if (( EUID == 0 )); then
    base=/opt/zoku
  else
    base=${XDG_DATA_HOME:-"$HOME/.local/share"}/zoku-server
  fi
  mkdir -p -- "$base"
  target="$base/$tag"

  if [[ -e $target || -L $target ]]; then
    [[ ! -L $target && -f $target/install.sh && -f $target/.zoku-release &&
       $(<"$target/.zoku-release") == "$checksum" ]] ||
      die "Folder $target sudah dipakai. Letakkan paket pada folder yang kosong."
  else
    tmp=$(mktemp -d "$base/.unduhan-XXXXXXXX")
    trap 'rm -r -- "$tmp"' EXIT
    printf 'Mengunduh paket Zoku %s…\n' "$tag"
    if command -v curl >/dev/null; then
      curl -fsSL --proto '=https' --proto-redir '=https' --retry 2 -o "$tmp/$asset" "$url"
    elif command -v wget >/dev/null; then
      wget -q -O "$tmp/$asset" "$url"
    else
      die 'curl atau wget diperlukan.'
    fi

    digest=$(cd "$tmp" && sha256sum "$asset") || die 'Gagal menghitung SHA-256 paket.'
    [[ ${digest%%[[:space:]]*} == "$checksum" ]] || die 'Checksum paket tidak cocok.'
    mkdir "$tmp/paket"
    (umask 022; tar -xzf "$tmp/$asset" --no-same-owner --no-same-permissions -C "$tmp/paket")
    [[ -f $tmp/paket/install.sh ]] || die 'Paket tidak berisi installer.'
    printf '%s\n' "$checksum" > "$tmp/paket/.zoku-release"
    mv -Tn -- "$tmp/paket" "$target"
    [[ ! -d $tmp/paket ]] || die 'Proses lain sudah memasang paket ini.'
    rm -r -- "$tmp"
    trap - EXIT
  fi

  printf 'Paket Zoku tersedia di %s.\n' "$target"
  if [[ $mode == update ]]; then
    if [[ ${1:-} == --smtp && ! -t 0 ]]; then
      exec bash "$target/ops/installer/server-maintenance.sh" update "$target" --smtp <&3 3<&-
    fi
    exec bash "$target/ops/installer/server-maintenance.sh" update "$target" "$@"
  fi
  if [[ -t 0 ]]; then
    exec bash "$target/install.sh" "$@"
  fi
  # A curl/wget pipeline occupies stdin. Give the interactive installer the terminal.
  if ! { exec 3</dev/tty; } 2>/dev/null; then
    die "Terminal interaktif diperlukan. Jalankan bash '$target/install.sh' dari terminal."
  fi
  exec bash "$target/install.sh" "$@" <&3 3<&-
}

main "$@"

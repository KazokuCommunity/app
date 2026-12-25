#!/usr/bin/env bash
set -euo pipefail
umask 077

# Kurung ini membuat bash membaca skrip sampai habis sebelum menjalankannya,
# supaya perintah di dalamnya tidak ikut memakan masukan dari curl | bash.
{
die() { printf 'Zoku: %s\n' "$*" >&2; exit 1; }

usage() {
  cat <<'EOF'
Pemakaian: bash uninstall.sh [--simpan | --hapus-semua] [--yes]
  --simpan        lepas layanan; database, modpack, installer, dan konfigurasi tetap ada
  --hapus-semua   hapus semuanya, termasuk database, modpack, dan cadangan
  --yes           tanpa pertanyaan (tanpa pilihan lain berarti --simpan)
EOF
}
mode=uninstall choice='' confirm=1
if [[ ${1:-} == update ]]; then
  mode=update
  [[ $# == 2 || ( $# == 3 && $3 == --smtp ) ]] || die 'Gunakan update.sh dari https://get.zokuy.net/update.sh.'
else
  for option in "$@"; do
    case "$option" in
      -h|--help) usage; exit 0 ;;
      --simpan|--hapus-semua) [[ -z $choice ]] || die 'Pilih salah satu: --simpan atau --hapus-semua.'; choice=${option#--} ;;
      --yes) confirm=0 ;;
      *) usage >&2; die 'Opsi tidak dikenal.' ;;
    esac
  done
fi

config=${ZOKU_INSTALL_CONFIG_DIR:-"${XDG_CONFIG_HOME:-"$HOME/.config"}/zoku-install"}
[[ $config == /* && $config != / && ! -L $config && -f $config/install-root &&
   -f $config/components && -f $config/compose.env ]] || die 'Konfigurasi instalasi Zoku tidak ditemukan.'
if (( EUID == 0 )); then
  base=/opt/zoku
else
  base=${XDG_DATA_HOME:-"$HOME/.local/share"}/zoku-server
fi
[[ -d $base ]] || die 'Direktori paket installer tidak ditemukan.'
base=$(cd -- "$base" && pwd -P)

managed_path() {
  [[ ${1%/*} == "$base" && ${1##*/} =~ ^server-v[0-9]+\.[0-9]+\.[0-9]+$ ]]
}

managed_package() {
  managed_path "$1" && [[ -d $1 && ! -L $1 && -f $1/install.sh &&
    -f $1/ops/staging/compose.yaml && -f $1/.zoku-release &&
    $(<"$1/.zoku-release") =~ ^[a-f0-9]{64}$ ]]
}

compose() (
  local root=$1
  shift
  local -a args=(--project-name zoku-install --env-file "$config/compose.env" -f "$root/ops/staging/compose.yaml")
  if [[ -f $config/postgres.env ]]; then args+=(-f "$root/ops/staging/postgres.yaml"); fi
  if [[ -f $config/tls.override.yaml ]]; then args+=(-f "$config/tls.override.yaml"); fi
  if [[ -f $config/lan.env && -f $root/ops/staging/lan.yaml ]]; then args+=(-f "$root/ops/staging/lan.yaml"); fi
  unset SERVICE_UID SERVICE_GID WEB_HOST PANEL_HOST API_HOST ZOKU_STORAGE_HOST_DIR MIGRATOR_ENV API_ENV WORKER_ENV CADDY_CONFIG ZOKU_TLS_DIR ZOKU_DB_ENV ZOKU_LAN_ENV
  docker compose "${args[@]}" "$@"
)

wait_api() {
  local attempt
  for (( attempt=1; attempt<=30; attempt++ )); do
    if curl -fsS --max-time 2 http://127.0.0.1:8080/readyz >/dev/null 2>&1; then return 0; fi
    sleep 2
  done
  return 1
}

container_ready() {
  local root=$1 name=$2 id status attempt
  for (( attempt=1; attempt<=5; attempt++ )); do
    id=$(compose "$root" ps -q "$name") || return 1
    if [[ -n $id ]]; then
      status=$(docker inspect -f '{{.State.Status}}' "$id") || return 1
      [[ $status == running ]] || return 1
    else
      return 1
    fi
    sleep 1
  done
}

start_services() {
  local root=$1
  if (( service )); then
    compose "$root" up -d --force-recreate api worker || return 1
    wait_api && container_ready "$root" worker || return 1
  else
    wait_api || return 1
  fi
  compose "$root" up -d --force-recreate edge && container_ready "$root" edge || return 1
  # Akses HeidiSQL tidak boleh menggagalkan update layanan utama.
  if [[ -f $config/lan.env && -f $root/ops/staging/lan.yaml ]]; then
    compose "$root" up -d --no-deps --force-recreate db-lan ||
      printf 'Akses database dari jaringan rumah gagal dinyalakan. Periksa lewat zokuManage.\n' >&2
  fi
}

if (( EUID == 0 )); then command_dir=/usr/local/bin; else command_dir=$HOME/.local/bin; fi
install_command() {
  local tool=$1/ops/build/bin/zokumanage
  [[ -x $tool ]] && (( service )) || return 0
  ZOKU_INSTALL_CONFIG_DIR="$config" "$tool" install-command "$command_dir" ||
    printf 'Perintah zokuManage belum terpasang di %s.\n' "$command_dir" >&2
}

configure_smtp() (
  local root=$1 api_env sender password backup draft changed=0
  api_env=$(sed -n 's/^API_ENV=//p' "$config/compose.env")
  case "$api_env" in
    \'*\') api_env=${api_env:1:-1} ;;
    \"*\") api_env=${api_env:1:-1} ;;
  esac
  [[ $api_env == /* && $api_env != *$'\n'* && -f $api_env && ! -L $api_env ]] ||
    die 'Berkas API_ENV tidak ditemukan. Periksa compose.env.'

  printf 'Email Gmail atau Google Workspace pengirim: ' >&2
  IFS= read -r sender || die 'Pengaturan SMTP dihentikan.'
  [[ $sender =~ ^[^[:space:]@]+@[^[:space:]@]+\.[^[:space:]@]+$ ]] || die 'Alamat email pengirim tidak valid.'
  printf 'Gmail App Password: ' >&2
  IFS= read -rs password || die 'Pengaturan SMTP dihentikan.'
  printf '\n' >&2
  password=${password// /}
  [[ -n $password && $password != *$'\r'* ]] || die 'App Password wajib diisi.'

  backup=$(mktemp "${api_env}.backup.XXXXXXXX")
  draft=
  trap 'if (( changed )); then
    if mv -f -- "$backup" "$api_env"; then
      compose "$root" up -d --no-deps --force-recreate api >/dev/null 2>&1 ||
        printf "Zoku: konfigurasi dipulihkan. Jalankan ulang API.\n" >&2
    else
      printf "Zoku: konfigurasi cadangan tersimpan di %s.\n" "$backup" >&2
    fi
  else
    rm -f -- "$backup"
  fi
  if [[ -n $draft ]]; then rm -f -- "$draft"; fi' EXIT
  cp -- "$api_env" "$backup"
  draft=$(mktemp "${api_env}.smtp.XXXXXXXX")
  awk '!/^[[:space:]]*(export[[:space:]]+)?SMTP_(USERNAME|APP_PASSWORD)[[:space:]]*=/' "$api_env" > "$draft"
  printf "SMTP_USERNAME='%s'\nSMTP_APP_PASSWORD='%s'\n" "${sender//\'/\\\'}" "${password//\'/\\\'}" >> "$draft"
  unset sender password
  mv -f -- "$draft" "$api_env"
  changed=1
  if ! compose "$root" up -d --no-deps --force-recreate api >/dev/null 2>&1 ||
     ! wait_api ||
     ! compose "$root" exec -T api sh -c 'test -n "$SMTP_USERNAME" && test -n "$SMTP_APP_PASSWORD"' >/dev/null 2>&1; then
    die 'SMTP belum terbaca oleh API. Konfigurasi sebelumnya akan dipulihkan.'
  fi
  changed=0
  printf 'Konfigurasi SMTP terbaca oleh API. Uji kirim email melalui pendaftaran atau pemulihan kata sandi.\n'
)

read -r website panel service < "$config/components"
[[ $website =~ ^[01]$ && $panel =~ ^[01]$ && $service =~ ^[01]$ ]] || die 'Pilihan komponen tidak valid.'
(( website || panel || service )) || die 'Tidak ada komponen terpilih.'
if [[ ${3:-} == --smtp ]] && (( ! service )); then
  die 'SMTP hanya bisa diatur pada instalasi ZokuService.'
fi
docker compose version >/dev/null </dev/null || die 'Docker Compose v2 diperlukan.'

reply=''
ask_user() {
  printf '%s' "$1" >&2
  if [[ -t 0 ]]; then IFS= read -r reply; else IFS= read -r reply </dev/tty; fi
}

# remove_tree FOLDER PENANDA: hanya menghapus folder yang benar-benar dibuat installer.
# Alamat kosong, terlalu pendek, tautan, atau folder yang memuat folder rumah ditolak.
remove_tree() {
  local path=${1:?} marker=${2:?} real home
  [[ $path == /*/* && ! -L $path && -d $path && -f $path/$marker ]] || die "Folder ini tidak dihapus karena isinya tidak dikenali: $path"
  real=$(cd -- "$path" && pwd -P)
  home=$(cd -- "${HOME:?}" && pwd -P)
  [[ $real == /*/* && $home/ != "$real"/* ]] || die "Folder ini tidak dihapus demi keamanan: $real"
  rm -r -- "${real:?}"
}

if [[ $mode == uninstall ]]; then
  docker info >/dev/null 2>&1 </dev/null || die 'Docker tidak menjawab, jadi layanan belum bisa dilepas. Nyalakan Docker dulu.'
  if [[ -z $choice && $confirm == 0 ]]; then choice=simpan; fi
  if [[ -z $choice ]]; then
    active=$(<"$config/install-root")
    cat >&2 <<EOF

Copot Zoku ${active##*/}

  1) Lepas layanan, simpan data
     Tetap ada: database, modpack, installer launcher, konfigurasi, dan paket
     installer. Jalankan install.sh lagi untuk menyalakannya kembali.

  2) Hapus semua data
     Kembali seperti server yang belum pernah dipasangi Zoku.

EOF
    while [[ -z $choice ]]; do
      ask_user 'Pilih 1 atau 2 (Enter untuk batal): '
      case "$reply" in
        1) choice=simpan ;;
        2) choice=hapus-semua ;;
        '') printf 'Dibatalkan.\n'; exit 0 ;;
      esac
    done
  fi
  if (( confirm )); then
    if [[ $choice == hapus-semua ]]; then
      printf '\nDihapus selamanya:\n' >&2
      if [[ -f $config/postgres.env ]]; then printf '  - database: akun admin, akun pemain, dan catatan rilis\n' >&2; fi
      printf '  - modpack dan installer launcher yang diunggah\n  - cadangan database di %s/backups\n  - konfigurasi, kata sandi, dan sertifikat\n  - paket di %s\n' "$config" "$base" >&2
      printf 'Tidak disentuh: Docker, Cloudflare Tunnel, dan container lain.\n\n' >&2
      ask_user 'Ketik HAPUS SEMUA untuk melanjutkan: '
      if [[ $reply != 'HAPUS SEMUA' ]]; then printf 'Dibatalkan. Tidak ada yang dihapus.\n'; exit 0; fi
    else
      ask_user 'Website, Panel, dan API berhenti. Lanjutkan? (y/n): '
      if [[ ${reply,,} != y && ${reply,,} != ya ]]; then printf 'Dibatalkan.\n'; exit 0; fi
    fi
  fi
fi

lock="$config/.maintenance.lock"
mkdir -- "$lock" || die 'Maintenance lain berjalan. Periksa proses sebelum membuka lock.'
pointer=
trap 'if [[ -n $pointer ]]; then rm -f -- "$pointer"; fi; if [[ -d $lock ]]; then rmdir -- "$lock"; fi' EXIT

if [[ $mode == uninstall ]]; then
  # Lewat label, supaya tetap bisa walaupun paket versi lamanya sudah tidak ada.
  # on_project JENIS SARINGAN PERINTAH
  on_project() {
    local ids
    ids=$(docker "$1" ls "$2" --filter label=com.docker.compose.project=zoku-install </dev/null) || return 1
    [[ -n $ids ]] || return 0
    # shellcheck disable=SC2086
    docker "$1" "$3" $ids </dev/null >/dev/null
  }
  printf 'Menghentikan layanan…\n'
  on_project container -q stop
  on_project container -aq rm
  on_project network -q rm
  for name in zokuManage zokumanage; do
    if grep -qs '^# Dibuat installer Zoku$' "$command_dir/$name"; then rm -- "${command_dir:?}/${name:?}"; fi
  done
  if [[ $choice == simpan ]]; then
    printf 'Layanan dilepas. Konfigurasi dan modpack tetap ada di %s.\n' "$config"
    if [[ -f $config/postgres.env ]]; then printf 'Database tetap ada di volume Docker zoku-install_database.\n'; fi
    printf 'Nyalakan lagi dengan: bash %s/install.sh\n' "$(<"$config/install-root")"
    exit 0
  fi
  printf 'Menghapus data…\n'
  on_project volume -q rm
  storage=$(sed -n "s/^ZOKU_STORAGE_HOST_DIR='\(.*\)'$/\1/p" "$config/compose.env")
  remote=0
  if [[ $service == 1 && ! -f $config/postgres.env ]]; then remote=1; fi
  remove_tree "$config" install-root
  for package in "$base"/server-v*; do
    if managed_package "$package" && [[ $package != "${ZOKU_KEEP_PACKAGE:-}" ]]; then remove_tree "$package" .zoku-release; fi
  done
  rmdir -- "$base" 2>/dev/null || true
  printf 'Semua data Zoku di server ini sudah dihapus.\n'
  if [[ -n $storage && $storage != "$config"/* && -d $storage ]]; then printf 'Folder modpack di luar konfigurasi tidak dihapus: %s\n' "$storage"; fi
  if (( remote )); then printf 'Database di server lain tidak dihapus.\n'; fi
  for package in "$config"-lama-*; do
    if [[ -d $package ]]; then printf 'Cadangan lama masih ada dan memuat kata sandi: %s\n' "$package"; fi
  done
  exit 0
fi

old=$(<"$config/install-root")
managed_path "$old" || die 'Paket aktif berada di luar lokasi yang dikelola installer.'

target=$(cd -- "$2" && pwd -P)
managed_package "$target" || die 'Paket update tidak valid.'
if [[ $old == "$target" ]]; then
  if [[ ${3:-} == --smtp ]]; then configure_smtp "$target"; exit 0; fi
  if ! start_services "$target"; then die 'Layanan tidak siap. Periksa log Docker Compose.'; fi
  printf 'Paket %s aktif.\n' "${target##*/}"
  exit 0
fi
IFS=. read -r -a before <<< "${old##*server-v}"
IFS=. read -r -a after <<< "${target##*server-v}"
for index in 0 1 2; do
  if (( 10#${after[index]} > 10#${before[index]} )); then break; fi
  if (( 10#${after[index]} < 10#${before[index]} )); then die 'Versi tujuan lebih lama.'; fi
done

previous=0
if [[ -e $old || -L $old ]]; then
  managed_package "$old" || die 'Paket sebelumnya tidak dikenali.'
  previous=1
fi
compose "$target" config --quiet
if (( service )); then
  if ! compose "$target" --profile maintenance run --rm migrate; then
    rm -r -- "$target"
    die 'Migrasi gagal. Layanan yang berjalan belum diganti.'
  fi
fi
pointer=$(mktemp "$config/.install-root.XXXXXXXX")
printf '%s\n' "$target" > "$pointer"
if ! start_services "$target"; then
  printf 'Update gagal.\n' >&2
  if (( previous )); then
    start_services "$old" || die 'Paket sebelumnya gagal dijalankan kembali. Periksa log.'
  else
    compose "$target" down --remove-orphans
  fi
  rm -r -- "$target"
  die 'Update dibatalkan. Periksa log sebelum mencoba lagi.'
fi
mv -f -- "$pointer" "$config/install-root"
pointer=
install_command "$target"
if (( previous )); then
  rm -r -- "$old"
fi
printf 'Update ke %s selesai. Paket lama dibersihkan.\n' "${target##*/}"
if [[ ${3:-} == --smtp ]]; then configure_smtp "$target"; fi
exit 0
}

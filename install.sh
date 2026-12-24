#!/usr/bin/env bash
set -euo pipefail
umask 077

usage() {
  cat <<'EOF'
Pemakaian: bash install.sh [--configure-only]

Pasang ZokuWebsite, ZokuPanel, dan/atau ZokuService pada satu host Linux.
Jalankan dari paket staging Linux AMD64 yang telah diekstrak.
--configure-only  Simpan konfigurasi tanpa menjalankan container atau migrasi.

Di terminal, installer menampilkan layar bertahap dengan pilihan panah. Isi
ZOKU_PLAIN=1 untuk pertanyaan baris biasa.

Konfigurasi disimpan di ~/.config/zoku-install, kecuali ZOKU_INSTALL_CONFIG_DIR
diisi dengan lokasi lain. Menjalankan installer ulang memakai konfigurasi yang
sudah disimpan.
EOF
}

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
[[ -f $root/ops/installer/tui.sh ]] || { printf 'Zoku: paket tidak lengkap.\n' >&2; exit 1; }
# shellcheck source=ops/installer/tui.sh
. "$root/ops/installer/tui.sh"

configure_only=0
case "${1:-}" in
  '') ;;
  --configure-only) configure_only=1 ;;
  -h|--help) usage; exit 0 ;;
  *) usage >&2; exit 2 ;;
esac
(( $# <= 1 )) || die 'Gunakan maksimal satu opsi.'
[[ $(uname -s) == Linux && $(uname -m) == x86_64 ]] || die 'Paket ini memerlukan Linux AMD64.'

config=${ZOKU_INSTALL_CONFIG_DIR:-"${XDG_CONFIG_HOME:-"$HOME/.config"}/zoku-install"}
[[ $config == /* && $config != / && $config != */ && $config != *:* && $config != *$'\r'* && $config != *$'\n'* ]] ||
  die 'Gunakan lokasi konfigurasi absolut tanpa titik dua atau baris baru.'
[[ -f $root/ops/staging/compose.yaml && -f $root/ops/staging/Caddyfile ]] ||
  die 'Konfigurasi paket staging tidak ditemukan.'

draft=''
cleanup() {
  show_cursor
  if [[ -n $draft && -d $draft ]]; then rm -r -- "$draft"; fi
}
trap cleanup EXIT

valid_domain() {
  local domain=$1 label
  local -a labels
  [[ $domain =~ ^[a-z0-9.-]+$ && $domain == *.* && ${#domain} -le 253 &&
     $domain != .* && $domain != *. && $domain != *..* ]] || return 1
  IFS=. read -r -a labels <<< "$domain"
  for label in "${labels[@]}"; do
    [[ $label =~ ^[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?$ ]] || return 1
  done
  [[ ${labels[-1]} =~ [a-z] ]]
}

ask_domain() {
  while true; do
    ask "$1" "${2:-}"
    answer=${answer,,}
    if valid_domain "$answer"; then return; fi
    warn_line 'Masukkan nama domain tanpa http://, port, atau path.' >&2
  done
}
# Hanya informasi: server di belakang NAT atau tunnel memang memakai alamat lain.
show_dns() {
  local address
  (( tui )) || return 0
  address=$(getent hosts "$1" 2>/dev/null | awk '{ print $1; exit }') || true
  if [[ -n $address ]]; then ok_line "$1 mengarah ke $address"
  else warn_line "$1 belum punya alamat DNS. HTTPS baru aktif setelah domain diarahkan ke server ini."; fi
}

# Nama yang aman dipakai PostgreSQL tanpa tanda kutip.
ask_identifier() {
  while true; do
    ask "$1" "$2"
    if [[ $answer =~ ^[a-z_][a-z0-9_]{0,62}$ && $answer != pg_* && $answer != template[01] ]]; then return; fi
    warn_line 'Pakai huruf kecil, angka, dan garis bawah; diawali huruf; tidak diawali pg_.' >&2
  done
}
url_encode() {
  local LC_ALL=C value=$1 out='' char index
  for (( index=0; index<${#value}; index++ )); do
    char=${value:index:1}
    case "$char" in
      [A-Za-z0-9._~-]) out+=$char ;;
      *) printf -v char '%%%02X' "$(( $(printf '%d' "'$char") & 255 ))"; out+=$char ;;
    esac
  done
  printf '%s' "$out"
}

port_used() {
  local hex
  printf -v hex ':%04X' "$1"
  awk -v port="$hex" '$4 == "0A" && substr($2, length($2) - 4) == port { found = 1 } END { exit !found }' \
    /proc/net/tcp /proc/net/tcp6 2>/dev/null
}
inspect_server() {
  local name memory disk target port
  name=$(sed -n 's/^PRETTY_NAME="\{0,1\}\([^"]*\)"\{0,1\}$/\1/p' /etc/os-release 2>/dev/null) || true
  memory=$(awk '/^MemTotal:/ { printf "%d", $2 / 1024 }' /proc/meminfo)
  target=$HOME
  if [[ -d /var/lib/docker ]]; then target=/var/lib/docker; fi
  disk=$(df -Pk "$target" | awk 'NR == 2 { printf "%d", $4 / 1048576 }')
  fact 'Sistem' "${name:-Linux} ($(uname -m))"
  fact 'Prosesor' "$(grep -c '^processor' /proc/cpuinfo) inti"
  fact 'RAM' "$memory MB"
  fact 'Ruang kosong' "$disk GB"
  if command -v docker >/dev/null; then fact 'Docker' "$(docker --version 2>/dev/null | sed 's/,.*//')"
  elif [[ -f /etc/alpine-release ]] && (( $(id -u) == 0 )); then fact 'Docker' 'belum ada, akan dipasang'
  else fact 'Docker' 'belum ada'; warn_line 'Pasang Docker dan Docker Compose v2 sebelum melanjutkan.'; fi
  printf '\n'
  if (( memory < 900 )); then warn_line 'RAM di bawah 1 GB. Database dan layanan bisa kehabisan memori.'; fi
  if (( disk < 5 )); then warn_line 'Ruang kosong di bawah 5 GB. Modpack dan image Docker butuh tempat.'; fi
  for port in 80 443; do
    if port_used "$port"; then warn_line "Port $port sedang dipakai program lain. Sertifikat otomatis memerlukan port 80 dan 443."; fi
  done
}

# Compose dotenv supports literal single-quoted values and escaped apostrophes.
env_line() {
  local key=$1 value=$2
  [[ $value != *$'\r'* && $value != *$'\n'* ]] || die "Nilai $key harus satu baris."
  value=${value//\'/\\\'}
  printf "%s='%s'\n" "$key" "$value"
}

check_selection() {
  [[ $website =~ ^[01]$ && $panel =~ ^[01]$ && $service =~ ^[01]$ ]] ||
    die 'Pilihan komponen pada konfigurasi tidak valid.'
  (( website || panel || service )) || die 'Pilih setidaknya satu komponen.'
  if (( website )); then
    [[ -f $root/kazoku-website/dist/index.html ]] || die 'Build ZokuWebsite belum tersedia.'
  fi
  if (( panel )); then
    [[ -f $root/zoku-panel/dist/index.html ]] || die 'Build ZokuPanel belum tersedia.'
  fi
  if (( service )); then
    [[ -x $root/ops/build/bin/zoku && -x $root/ops/build/bin/zokuservice &&
       -x $root/ops/build/bin/migrator && -x $root/ops/build/bin/zokumanage && -f $root/zoku-service/db/migrations/014_chunked_pack_uploads.sql ]] ||
      die 'Biner layanan atau migrasi belum tersedia. Jalankan dari paket staging.'
  fi
}

# Konfigurasi dari versi lain: tawarkan jalan keluar, jangan menimpa.
if [[ -f $config/install-root && ! -L $config && $(<"$config/install-root") != "$root" ]]; then
  previous=$(<"$config/install-root")
  maintenance="$root/ops/installer/server-maintenance.sh"
  (( tui && ! configure_only )) ||
    die "Server ini masih menyimpan konfigurasi ${previous##*/}. Pakai update.sh untuk memperbarui, atau uninstall.sh untuk menghapusnya."
  screen 1 'Pemasangan lama ditemukan' "Server ini sudah punya Zoku ${previous##*/} di $config." \
    'Memperbarui mempertahankan akun, modpack, dan pengaturan. Domain, HTTPS, dan email' \
    'bisa diubah setelahnya lewat zokuManage, halaman Konfigurasi.'
  menu 0 "Perbarui ke ${root##*/}, data tetap" 'Hapus semuanya, lalu pasang dari awal' 'Batal'
  printf '\n'
  case "$answer" in
    0) ZOKU_INSTALL_CONFIG_DIR="$config" bash "$maintenance" update "$root" || die 'Pembaruan belum selesai. Versi lama tetap dipakai.' ;;
    1) ZOKU_INSTALL_CONFIG_DIR="$config" ZOKU_KEEP_PACKAGE="$root" bash "$maintenance" --hapus-semua || die 'Penghapusan belum selesai.'
       if [[ -e $config ]]; then exit 0; fi ;;
    *) exit 0 ;;
  esac
  pause
fi

existing=0 want_lan=0
if [[ -e $config || -L $config ]]; then
  existing=1
  [[ ! -L $config && -f $config/install-root && -f $config/components &&
     -f $config/compose.env && -s $config/Caddyfile ]] || die "Konfigurasi tidak lengkap: $config"
  [[ $(<"$config/install-root") == "$root" ]] || die 'Konfigurasi ini terhubung ke direktori paket lain.'
  read -r website panel service < "$config/components"
  check_selection
  printf 'Memakai konfigurasi yang sudah disimpan di %s.\n' "$config"
else
  if (( tui )); then
    screen 1 'Pemeriksaan server' 'Installer ini memasang website, panel admin, API, dan database Zoku' \
      'di Docker pada server ini. Belum ada yang diubah sampai Anda menyetujui' 'ringkasan di langkah terakhir.'
    inspect_server
    pause
  fi

  screen 2 'Layanan yang dipasang' 'Website   halaman publik dan unduhan untuk pemain' \
    'Panel     tempat admin mengatur modpack, pemain, dan rilis' 'Service   API, worker, dan database yang dipakai keduanya'
  if (( tui )); then
    menu 0 'Semuanya (untuk satu server)' 'Website dan Panel saja' 'Service saja' 'Pilih satu per satu'
    case "$answer" in
      0) website=1 panel=1 service=1 ;;
      1) website=1 panel=1 service=0 ;;
      2) website=0 panel=0 service=1 ;;
      *) answer='' ;;
    esac
  else answer=''; fi
  if [[ -z $answer ]]; then
    ask_yes 'Pasang ZokuWebsite' y; website=$answer
    ask_yes 'Pasang ZokuPanel' y; panel=$answer
    ask_yes 'Pasang ZokuService beserta worker' y; service=$answer
  fi
  check_selection

  screen 3 'Domain' 'Setiap layanan memakai domain sendiri yang mengarah ke server ini.' \
    'Contoh: zokuy.net, panel.zokuy.net, dan api.zokuy.net.'
  web_host=inactive-web.invalid
  panel_host=inactive-panel.invalid
  api_host=inactive-api.invalid
  if (( website || service )); then ask_domain 'Domain ZokuWebsite'; web_host=$answer; fi
  default_base=''
  if [[ $web_host != inactive-web.invalid ]]; then default_base=$web_host; fi
  if (( panel || service )); then
    ask_domain 'Domain ZokuPanel' "${default_base:+panel.$default_base}"
    panel_host=$answer
  fi
  if (( service )); then
    ask_domain 'Domain ZokuService' "${default_base:+api.$default_base}"
    api_host=$answer
  fi
  [[ $web_host != "$panel_host" && $web_host != "$api_host" && $panel_host != "$api_host" ]] ||
    die 'Gunakan domain berbeda untuk Website, Panel, dan API.'
  if (( tui )); then
    printf '\n'
    for host in "$web_host" "$panel_host" "$api_host"; do
      if [[ $host != inactive-* ]]; then show_dns "$host"; fi
    done
    pause
  fi

  local_db=0 want_lan=0 db_user='' db_name='' db_place=''
  if (( service )); then
    screen 4 'Database PostgreSQL' 'Menyimpan akun admin, daftar pemain, dan data rilis.' \
      'Modpack dan installer launcher disimpan terpisah di disk server.'
    ask_yes 'Pasang PostgreSQL di server ini' y; local_db=$answer
    if (( local_db )); then
      [[ -f $root/ops/staging/postgres.yaml ]] || die 'Konfigurasi PostgreSQL tidak ada di paket.'
      ask_identifier 'Username PostgreSQL' zoku; db_user=$answer
      ask_identifier 'Nama database' zoku; db_name=$answer
      db_password=$(od -An -N24 -tx1 /dev/urandom | tr -d ' \n')
      (( ${#db_password} == 48 )) || die 'Gagal membuat kata sandi database.'
      database="postgres://$db_user:$db_password@127.0.0.1:55432/$db_name?sslmode=disable"
      db_place='di server ini (kata sandi dibuat otomatis)'
      if (( tui )); then
        printf '\n'
        info 'HeidiSQL di komputer rumah bisa membuka database ini dengan akun sendiri.'
        info 'Hanya jaringan rumah yang diterima. Bisa diubah nanti lewat zokuManage.'
      fi
      ask_yes 'Izinkan akses database dari jaringan rumah' n; want_lan=$answer
    else
      while true; do
        ask 'Alamat PostgreSQL (host atau host:port)' 127.0.0.1:5432
        [[ $answer == *:* ]] || answer=$answer:5432
        if [[ $answer =~ ^[A-Za-z0-9.-]+:[0-9]{1,5}$ ]]; then db_place=$answer; break; fi
        warn_line 'Contoh yang benar: db.example.net:5432' >&2
      done
      ask_identifier 'Username PostgreSQL' zoku; db_user=$answer
      ask_identifier 'Nama database' zoku; db_name=$answer
      ask_secret "Kata sandi $db_user"
      [[ -n $answer ]] || die 'Kata sandi PostgreSQL wajib diisi.'
      db_password=$(url_encode "$answer")
      # Database di komputer lain wajib lewat TLS dengan sertifikat yang diperiksa.
      db_tls=verify-full
      if [[ ${db_place%:*} == 127.0.0.1 || ${db_place%:*} == localhost ]]; then db_tls=disable; fi
      database="postgres://$db_user:$db_password@$db_place/$db_name?sslmode=$db_tls"
      unset db_password
    fi
  else
    printf 'Website dan Panel memakai ZokuService yang sudah berjalan pada 127.0.0.1:8080.\n'
  fi

  sender=''
  if (( service )); then
    screen 5 'Email pengirim' 'Dipakai untuk pendaftaran, login, dan reset kata sandi. Harus akun Gmail' \
      'yang benar-benar ada, dengan App Password yang dibuat di akun itu:' 'https://myaccount.google.com/apppasswords'
    ask_yes 'Atur email pengirim sekarang' y
    if (( answer )); then
      while true; do
        ask 'Email Gmail atau Google Workspace pengirim'; sender=$answer
        [[ $sender =~ ^[^[:space:]@]+@[^[:space:]@]+\.[^[:space:]@]+$ ]] && break
        warn_line 'Alamat email tidak valid.' >&2
      done
      ask_secret 'Gmail App Password'
      app_password=${answer// /}
      answer=''
      [[ -n $app_password ]] || die 'App Password wajib diisi.'
      # Salah alamat atau sandi baru terasa saat orang mendaftar, jadi dicoba sekarang.
      if (( tui )); then
        printf '\n'; info 'Mencoba masuk ke Gmail…'
        while ! problem=$(SMTP_USERNAME="$sender" SMTP_APP_PASSWORD="$app_password" "$root/ops/build/bin/zokumanage" check-email 2>&1); do
          warn_line "${problem#zokuManage: }"
          printf '\n'
          menu 0 'Isi ulang alamat dan App Password' 'Lewati, atur nanti di zokuManage' 'Tetap pakai isian ini'
          if (( answer == 1 )); then sender='' app_password=''; break; elif (( answer == 2 )); then break; fi
          ask 'Email Gmail atau Google Workspace pengirim' "$sender"; sender=$answer
          ask_secret 'Gmail App Password'; app_password=${answer// /}; answer=''
          printf '\n'
        done
        if [[ -z ${problem:-} ]]; then ok_line 'Gmail menerima alamat dan App Password ini.'; pause; fi
      fi
    fi
  fi

  tls_dir='' tunnel_port='' tunnel_bind=''
  screen 6 'HTTPS' 'Otomatis   server punya IP publik, port 80 dan 443 terbuka' \
    'Tunnel     domain lewat Cloudflare Tunnel; HTTPS diurus Cloudflare' 'Sendiri    Anda punya berkas sertifikat, misalnya untuk jaringan lokal'
  if (( ! tui )); then printf 'Cara HTTPS:\n'; fi
  menu 0 'Sertifikat otomatis (Let'"'"'s Encrypt)' 'Cloudflare Tunnel' 'Sertifikat sendiri'
  https_mode=$answer
  if (( https_mode == 1 )); then
    while true; do
      ask 'Port lokal yang dihubungi Tunnel' 80; tunnel_port=$answer
      if [[ ! $tunnel_port =~ ^[1-9][0-9]{0,4}$ ]] || (( tunnel_port > 65535 )); then warn_line 'Isi angka 1 sampai 65535.' >&2
      elif [[ $tunnel_port == 8080 || $tunnel_port == 55432 ]]; then warn_line 'Port itu dipakai Zoku. Pilih yang lain.' >&2
      elif port_used "$tunnel_port"; then warn_line "Port $tunnel_port sedang dipakai program lain." >&2
      else break; fi
    done
    ask_yes 'cloudflared berjalan langsung di server ini (bukan di Docker atau komputer lain)' y
    # Selama cloudflared ada di server ini, jaringan tidak perlu bisa membuka port HTTP-nya.
    if (( answer )); then tunnel_bind=127.0.0.1; fi
  elif (( https_mode == 2 )); then
    ask 'Folder sertifikat absolut, berisi fullchain.pem dan privkey.pem'; tls_dir=$answer
    [[ $tls_dir == /* && -r $tls_dir/fullchain.pem && -r $tls_dir/privkey.pem ]] ||
      die 'Folder harus berisi fullchain.pem dan privkey.pem yang dapat dibaca.'
  fi

  screen 7 'Ringkasan' 'Periksa sebelum dipasang.'
  if (( website )); then fact 'Website' "https://$web_host"; fi
  if (( panel )); then fact 'Panel' "https://$panel_host"; fi
  if (( service )); then
    fact 'API' "https://$api_host"
    fact 'PostgreSQL' "$db_place"
    fact 'Username DB' "$db_user"
    fact 'Nama DB' "$db_name"
    if (( local_db )); then
      if (( want_lan )); then fact 'Jaringan rumah' 'boleh membuka database'; else fact 'Jaringan rumah' 'database tertutup'; fi
    fi
    fact 'Email' "${sender:-belum diatur}"
  fi
  if [[ -n $tunnel_port ]]; then fact 'HTTPS' "Cloudflare Tunnel, port lokal $tunnel_port"; else fact 'Sertifikat' "${tls_dir:-otomatis}"; fi
  fact 'Konfigurasi' "$config"
  ask_yes 'Lanjutkan' y
  (( answer )) || exit 0

  parent=$(dirname -- "$config")
  mkdir -p -- "$parent"
  draft=$(mktemp -d "$parent/.zoku-install.XXXXXXXX")
  uid=$(id -u); gid=$(id -g)
  if (( uid == 0 )); then uid=65534; gid=65534; fi
  {
    env_line SERVICE_UID "$uid"
    env_line SERVICE_GID "$gid"
    env_line WEB_HOST "$web_host"
    env_line PANEL_HOST "$panel_host"
    env_line API_HOST "$api_host"
    env_line ZOKU_STORAGE_HOST_DIR "$config/storage"
    env_line MIGRATOR_ENV "$config/migrator.env"
    env_line API_ENV "$config/api.env"
    env_line WORKER_ENV "$config/worker.env"
    env_line CADDY_CONFIG "$config/Caddyfile"
    env_line ZOKU_TLS_DIR "$tls_dir"
    if [[ -n $tunnel_port ]]; then env_line ZOKU_TUNNEL "${tunnel_bind:-IP-SERVER}:$tunnel_port"; fi
    if (( local_db )); then
      env_line ZOKU_DB_ENV "$config/postgres.env"
      env_line ZOKU_LAN_ENV "$config/lan.env"
    fi
  } > "$draft/compose.env"
  if (( local_db )); then
    {
      env_line POSTGRES_USER "$db_user"
      env_line POSTGRES_PASSWORD "$db_password"
      env_line POSTGRES_DB "$db_name"
    } > "$draft/postgres.env"
    unset db_password
  fi

  : > "$draft/migrator.env"
  : > "$draft/api.env"
  : > "$draft/worker.env"
  if (( service )); then
    mkdir -m 0700 -- "$draft/storage"
    if (( $(id -u) == 0 )); then chown "$uid:$gid" "$draft/storage"; fi
    env_line DATABASE_URL "$database" > "$draft/migrator.env"
    {
      env_line DATABASE_URL "$database"
      env_line WEB_ORIGIN "https://$web_host"
      env_line PANEL_ORIGIN "https://$panel_host"
      env_line ZOKU_STORAGE_DIR /storage
    } > "$draft/api.env"
    cp -- "$draft/api.env" "$draft/worker.env"
    if [[ -n $sender ]]; then
      {
        env_line SMTP_USERNAME "$sender"
        env_line SMTP_APP_PASSWORD "$app_password"
      } >> "$draft/api.env"
      unset app_password
    fi
    unset database
  fi

  caddy_args=(--port "${tunnel_port:-80}")
  if (( website )); then caddy_args+=(--website); fi
  if (( panel )); then caddy_args+=(--panel); fi
  if (( service )); then caddy_args+=(--service); fi
  if [[ -n $tunnel_port ]]; then caddy_args+=(--https tunnel); elif [[ -n $tls_dir ]]; then caddy_args+=(--https sertifikat); fi
  if [[ -n $tunnel_bind ]]; then caddy_args+=(--local); fi
  "$root/ops/build/bin/zokumanage" caddyfile "$root/ops/staging/Caddyfile" "${caddy_args[@]}" > "$draft/Caddyfile" ||
    die 'Gagal menghasilkan konfigurasi Caddy.'
  [[ -s $draft/Caddyfile ]] || die 'Gagal menghasilkan konfigurasi Caddy.'
  if [[ -n $tls_dir ]]; then
    cat > "$draft/tls.override.yaml" <<'EOF'
services:
  edge:
    volumes:
      - type: bind
        source: ${ZOKU_TLS_DIR:?}
        target: /certs
        read_only: true
EOF
  fi
  # Perintah operator tanpa harus mengingat daftar berkas compose.
  {
    printf '#!/bin/sh\n# Contoh: %s ps | logs api | restart api\n' "$config/zoku-compose"
    printf 'c=%q\n' "$config"
    cat <<'EOF'
root=$(cat "$c/install-root")
extra=
if [ -f "$c/postgres.env" ]; then extra="-f $root/ops/staging/postgres.yaml"; fi
if [ -f "$c/tls.override.yaml" ]; then extra="$extra -f $c/tls.override.yaml"; fi
if [ -f "$c/lan.env" ]; then extra="$extra -f $root/ops/staging/lan.yaml"; fi
unset SERVICE_UID SERVICE_GID WEB_HOST PANEL_HOST API_HOST ZOKU_STORAGE_HOST_DIR MIGRATOR_ENV API_ENV WORKER_ENV CADDY_CONFIG ZOKU_TLS_DIR ZOKU_DB_ENV ZOKU_LAN_ENV
# shellcheck disable=SC2086
exec docker compose --project-name zoku-install --env-file "$c/compose.env" -f "$root/ops/staging/compose.yaml" $extra "$@"
EOF
  } > "$draft/zoku-compose"
  chmod 700 "$draft/zoku-compose"
  printf '%s\n' "$root" > "$draft/install-root"
  printf '%s %s %s\n' "$website" "$panel" "$service" > "$draft/components"
  mv -Tn -- "$draft" "$config"
  [[ ! -d $draft ]] || die 'Direktori konfigurasi sudah diisi oleh proses lain.'
  draft=''
  printf 'Konfigurasi tersimpan di %s.\n' "$config"
fi

if (( configure_only )); then exit 0; fi

compose_args=(--project-name zoku-install --env-file "$config/compose.env" -f "$root/ops/staging/compose.yaml")
if [[ -f $config/postgres.env ]]; then compose_args+=(-f "$root/ops/staging/postgres.yaml"); fi
if [[ -f $config/tls.override.yaml ]]; then compose_args+=(-f "$config/tls.override.yaml"); fi
if [[ -f $config/lan.env ]]; then compose_args+=(-f "$root/ops/staging/lan.yaml"); fi
compose() (
  unset SERVICE_UID SERVICE_GID WEB_HOST PANEL_HOST API_HOST ZOKU_STORAGE_HOST_DIR MIGRATOR_ENV API_ENV WORKER_ENV CADDY_CONFIG ZOKU_TLS_DIR ZOKU_DB_ENV ZOKU_LAN_ENV
  docker compose "${compose_args[@]}" "$@"
)
setting() { sed -n "s/^$1='\(.*\)'$/\1/p" "$config/compose.env"; }

# Server Alpine baru belum punya Docker; pasang dengan persetujuan operator.
prepare_docker() {
  local attempt
  if [[ -f /etc/alpine-release ]] && (( $(id -u) == 0 )) &&
     ! { command -v docker && command -v curl && docker compose version; } >/dev/null 2>&1; then
    ask_yes 'Pasang Docker, Docker Compose, dan curl dengan apk' y
    (( answer )) || die 'Docker diperlukan untuk menjalankan layanan.'
    task 'Memasang Docker' apk add --no-cache docker docker-cli-compose curl ca-certificates ||
      die 'apk gagal. Pastikan repositori community aktif di /etc/apk/repositories.'
    if command -v rc-update >/dev/null; then
      rc-update add docker default >/dev/null 2>&1 || true
      rc-service docker start >/dev/null 2>&1 || true
    fi
    for (( attempt=1; attempt<=30; attempt++ )); do
      if docker info >/dev/null 2>&1; then break; fi
      sleep 2
    done
  fi
  command -v docker >/dev/null || die 'Docker belum terpasang.'
  command -v curl >/dev/null || die 'curl belum terpasang.'
  docker compose version >/dev/null || die 'Plugin Docker Compose v2 diperlukan.'
}

wait_ready() {
  local attempt
  for (( attempt=1; attempt<=30; attempt++ )); do
    if curl -fsS --max-time 2 http://127.0.0.1:8080/readyz >/dev/null 2>&1; then return 0; fi
    sleep 2
  done
  return 1
}

start_all() {
  if (( tui )); then
    task_log="$config/install.log"
    : > "$task_log"
    printf '\033[H\033[2J\n  %s⛩  Memasang Zoku%s\n\n' "$bold$accent" "$reset"
    info 'Pemasangan pertama mengunduh image Docker, biasanya beberapa menit.'
    printf '\n'
  fi
  prepare_docker
  task 'Memeriksa konfigurasi' compose config --quiet || die 'Konfigurasi Docker Compose tidak valid.'
  if (( service )); then
    task 'Menyiapkan database' compose --profile maintenance run --rm migrate ||
      die 'Migrasi database gagal. Periksa alamat, username, dan nama database.'
    task 'Menyalakan API dan worker' compose up -d api worker || die 'API atau worker gagal dinyalakan.'
  fi
  # Website dan Panel memakai API loopback yang sama walaupun dipasang terpisah.
  task 'Menunggu API siap' wait_ready ||
    die 'ZokuService belum siap di 127.0.0.1:8080. Periksa database, izin storage dan log API, lalu jalankan ulang installer.'
  task 'Menyalakan website dan HTTPS' compose up -d edge || die 'Caddy gagal dinyalakan. Periksa apakah portnya dipakai program lain.'
  if [[ -f $config/lan.env ]]; then
    task 'Menyalakan akses jaringan rumah' compose up -d db-lan || warn_line 'Akses jaringan rumah gagal. Periksa lewat zokuManage.'
  fi
  if (( service )); then
    if (( $(id -u) == 0 )); then command_dir=/usr/local/bin; else command_dir=$HOME/.local/bin; fi
    manager install-command "$command_dir" || warn_line "Perintah zokuManage belum terpasang di $command_dir."
  fi
}

manager() { ZOKU_INSTALL_CONFIG_DIR="$config" "$root/ops/build/bin/zokumanage" "$@"; }

# Isinya memuat kata sandi, jadi tidak masuk catatan.
open_home_access() {
  printf '\n'
  if manager lan on; then info 'Bisa dilihat lagi di zokuManage, halaman Database, tombol l.'
  else warn_line 'Akses jaringan rumah belum menyala. Coba lagi lewat zokuManage, halaman Database, tombol l.'; fi
}

smtp_ready() { grep -q '^[[:space:]]*SMTP_USERNAME=' "$(setting API_ENV)"; }

# Isian untuk dashboard Cloudflare, menu Networks > Tunnels > Public Hostname.
tunnel_guide() {
  local target=$1 host
  printf '\n'
  info 'Di dashboard Cloudflare Tunnel, arahkan tiap nama ke layanan ini:'
  printf '\n'
  for host in "$(setting WEB_HOST)" "$(setting PANEL_HOST)" "$(setting API_HOST)"; do
    if [[ $host != inactive-* ]]; then printf '    %-30s HTTP   %s\n' "$host" "${target/127.0.0.1/localhost}"; fi
  done
  printf '\n'
  info 'Jenisnya HTTP, bukan HTTPS. Biarkan HTTP Host Header kosong.'
  info 'Jangan memasang tantangan (Under Attack, Bot Fight) pada domain API:'
  info 'launcher dan server Minecraft tidak bisa melewatinya.'
}

summary() {
  printf '\n'
  if (( website )); then fact 'Website' "https://$(setting WEB_HOST)"; fi
  if (( panel )); then fact 'Panel' "https://$(setting PANEL_HOST)"; fi
  if (( service )); then fact 'API' "https://$(setting API_HOST)"; fi
  fact 'Konfigurasi' "$config"
  if (( service )); then fact 'Pengelola' 'ketik zokuManage di terminal server ini'; fi
}

manage() {
  local start=$1
  local -a labels actions
  while true; do
    printf '\033[H\033[2J\n  %s⛩  Zoku%s  %ssudah terpasang%s\n' "$bold$accent" "$reset" "$dim" "$reset"
    summary
    printf '\n'
    if (( service )); then
      labels=('Buka zokuManage (layanan, log, database, konfigurasi)' 'Buat atau kelola admin') actions=(manager admin)
    else labels=('Lihat status layanan' 'Lihat log terakhir') actions=(status logs); fi
    if [[ -n $(setting ZOKU_TUNNEL) ]]; then labels+=('Lihat isian Cloudflare Tunnel'); actions+=(tunnel); fi
    labels+=('Nyalakan ulang semua layanan' 'Copot pemasangan' 'Selesai')
    actions+=(start uninstall quit)
    menu "$start" "${labels[@]}"
    start=0
    case "${actions[answer]}" in
      status) printf '\n'; compose ps || true; pause ;;
      admin) manager admin || pause ;;
      uninstall)
        ZOKU_INSTALL_CONFIG_DIR="$config" bash "$root/ops/installer/server-maintenance.sh" || true
        # Dibatalkan berarti layanan masih ada, jadi kembali ke menu.
        if [[ ! -e $config || -z $(docker ps -q --filter label=com.docker.compose.project=zoku-install) ]]; then exit 0; fi
        pause ;;
      manager) manager || pause ;;
      tunnel) tunnel_guide "$(setting ZOKU_TUNNEL)"; pause ;;
      logs) printf '\n'; compose logs --tail=40 || true; pause ;;
      start) start_all; pause ;;
      quit) return ;;
    esac
  done
}

if (( tui )); then
  if (( existing )) && curl -fsS --max-time 3 http://127.0.0.1:8080/readyz >/dev/null 2>&1; then
    prepare_docker
    manage 0
  else
    start_all
    printf '\n'
    ok_line 'Zoku sudah menyala.'
    tunnel=$(setting ZOKU_TUNNEL)
    if [[ -n $tunnel ]]; then tunnel_guide "$tunnel"; fi
    if (( want_lan )); then open_home_access; fi
    pause
    # Setelah pasang baru, langkah berikutnya adalah admin pertama.
    manage "$service"
  fi
  exit 0
fi

start_all
compose ps
printf 'Layanan yang dipilih sudah dijalankan. Periksa DNS dan HTTPS dari komputer pemain.\n'
tunnel=$(setting ZOKU_TUNNEL)
if [[ -n $tunnel ]]; then tunnel_guide "$tunnel"; fi
if (( want_lan )); then open_home_access; fi
if (( service )) && [[ -x $config/zoku-compose ]]; then
  cat <<EOF

Langkah berikutnya, admin pertama:
  1. Buka https://$(setting WEB_HOST)/auth/register dan buat akun.
  2. $config/zoku-compose exec api /bin-kazoku/zokuservice bootstrap NAMA_AKUN
  3. $config/zoku-compose exec api /bin-kazoku/zokuservice enroll-staff NAMA_AKUN
EOF
  if ! smtp_ready; then
    printf '\nSMTP belum diatur, jadi pendaftaran akun masih ditolak. Isi SMTP_USERNAME dan\n'
    printf 'SMTP_APP_PASSWORD di %s, lalu jalankan:\n  %s/zoku-compose up -d --force-recreate api\n' "$(setting API_ENV)" "$config"
  fi
fi

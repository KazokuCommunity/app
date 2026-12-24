#!/usr/bin/env bash
set -euo pipefail
umask 077

usage() {
  cat <<'EOF'
Pemakaian: bash install.sh [--configure-only]

Pasang ZokuWebsite, ZokuPanel, dan/atau ZokuService pada satu host Linux.
Jalankan dari paket staging Linux AMD64 yang telah diekstrak.
--configure-only  Simpan konfigurasi tanpa menjalankan container atau migrasi.

Konfigurasi disimpan di ~/.config/zoku-install, kecuali ZOKU_INSTALL_CONFIG_DIR
diisi dengan lokasi lain. Menjalankan installer ulang memakai konfigurasi yang
sudah disimpan.
EOF
}

die() { printf 'Zoku: %s\n' "$*" >&2; exit 1; }

configure_only=0
case "${1:-}" in
  '') ;;
  --configure-only) configure_only=1 ;;
  -h|--help) usage; exit 0 ;;
  *) usage >&2; exit 2 ;;
esac
(( $# <= 1 )) || die 'Gunakan maksimal satu opsi.'
[[ $(uname -s) == Linux && $(uname -m) == x86_64 ]] || die 'Paket ini memerlukan Linux AMD64.'

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
config=${ZOKU_INSTALL_CONFIG_DIR:-"${XDG_CONFIG_HOME:-"$HOME/.config"}/zoku-install"}
[[ $config == /* && $config != / && $config != */ && $config != *:* && $config != *$'\r'* && $config != *$'\n'* ]] ||
  die 'Gunakan lokasi konfigurasi absolut tanpa titik dua atau baris baru.'
[[ -f $root/ops/staging/compose.yaml && -f $root/ops/staging/Caddyfile ]] ||
  die 'Konfigurasi paket staging tidak ditemukan.'

ask() {
  local prompt=$1 default=${2:-}
  if [[ -n $default ]]; then
    printf '%s [%s]: ' "$prompt" "$default" >&2
  else
    printf '%s: ' "$prompt" >&2
  fi
  IFS= read -r answer || die 'Input dihentikan.'
  answer=${answer%$'\r'}
  answer=${answer:-$default}
}

ask_yes() {
  while true; do
    ask "$1 (y/n)" "$2"
    case "${answer,,}" in
      y|ya) answer=1; return ;;
      n|tidak) answer=0; return ;;
    esac
  done
}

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
    printf 'Masukkan nama domain tanpa http://, port, atau path.\n' >&2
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
       -x $root/ops/build/bin/migrator && -f $root/zoku-service/db/migrations/011_launcher_settings.sql ]] ||
      die 'Biner layanan atau migrasi belum tersedia. Jalankan dari paket staging.'
  fi
}

if [[ -e $config || -L $config ]]; then
  [[ ! -L $config && -f $config/install-root && -f $config/components &&
     -f $config/compose.env && -s $config/Caddyfile ]] || die "Konfigurasi tidak lengkap: $config"
  [[ $(<"$config/install-root") == "$root" ]] || die 'Konfigurasi ini terhubung ke direktori paket lain.'
  read -r website panel service < "$config/components"
  check_selection
  printf 'Memakai konfigurasi yang sudah disimpan di %s.\n' "$config"
else
  ask_yes 'Pasang ZokuWebsite' y; website=$answer
  ask_yes 'Pasang ZokuPanel' y; panel=$answer
  ask_yes 'Pasang ZokuService beserta worker' y; service=$answer
  check_selection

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

  local_db=0
  if (( service )); then
    printf '\nZokuService memakai PostgreSQL. Modpack dan installer Windows disimpan di disk server.\n'
    ask_yes 'Pasang PostgreSQL di server ini' y; local_db=$answer
    if (( local_db )); then
      [[ -f $root/ops/staging/postgres.yaml ]] || die 'Konfigurasi PostgreSQL tidak ada di paket.'
      db_password=$(od -An -N24 -tx1 /dev/urandom | tr -d ' \n')
      (( ${#db_password} == 48 )) || die 'Gagal membuat kata sandi database.'
      database="postgres://zoku:$db_password@127.0.0.1:55432/zoku?sslmode=disable"
    else
      ask 'DATABASE_URL PostgreSQL'; database=$answer
      [[ $database == postgres://* || $database == postgresql://* ]] || die 'Gunakan DSN PostgreSQL yang valid.'
    fi
  else
    printf 'Website dan Panel memakai ZokuService yang sudah berjalan pada 127.0.0.1:8080.\n'
  fi

  sender=''
  if (( service )); then
    printf '\nPendaftaran akun dan login pemain memerlukan email pengirim (Gmail).\n'
    ask_yes 'Atur email pengirim sekarang' y
    if (( answer )); then
      while true; do
        ask 'Email Gmail atau Google Workspace pengirim'; sender=$answer
        [[ $sender =~ ^[^[:space:]@]+@[^[:space:]@]+\.[^[:space:]@]+$ ]] && break
        printf 'Alamat email tidak valid.\n' >&2
      done
      printf 'Gmail App Password (tidak ditampilkan): ' >&2
      IFS= read -rs app_password || die 'Input dihentikan.'
      printf '\n' >&2
      app_password=${app_password%$'\r'}
      app_password=${app_password// /}
      [[ -n $app_password ]] || die 'App Password wajib diisi.'
    fi
  fi

  tls_dir=''
  ask_yes 'Pakai sertifikat TLS yang sudah ada' n
  if (( answer )); then
    ask 'Folder sertifikat absolut, berisi fullchain.pem dan privkey.pem'; tls_dir=$answer
    [[ $tls_dir == /* && -r $tls_dir/fullchain.pem && -r $tls_dir/privkey.pem ]] ||
      die 'Folder harus berisi fullchain.pem dan privkey.pem yang dapat dibaca.'
  fi

  printf '\nKonfigurasi yang akan disimpan di %s\n' "$config"
  if (( website )); then printf '  Website: https://%s\n' "$web_host"; fi
  if (( panel )); then printf '  Panel:   https://%s\n' "$panel_host"; fi
  if (( service )); then printf '  API:     https://%s\n' "$api_host"; fi
  ask_yes 'Lanjutkan' y
  (( answer )) || exit 0

  parent=$(dirname -- "$config")
  mkdir -p -- "$parent"
  draft=$(mktemp -d "$parent/.zoku-install.XXXXXXXX")
  trap 'if [[ -d $draft ]]; then rm -r -- "$draft"; fi' EXIT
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
    if (( local_db )); then env_line ZOKU_DB_ENV "$config/postgres.env"; fi
  } > "$draft/compose.env"
  if (( local_db )); then
    {
      env_line POSTGRES_USER zoku
      env_line POSTGRES_PASSWORD "$db_password"
      env_line POSTGRES_DB zoku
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

  awk -v web="$website" -v panel="$panel" -v api="$service" -v tls="${tls_dir:+1}" '
    /^\{\$WEB_HOST\} \{/   { enabled = web; host = 1 }
    /^\{\$PANEL_HOST\} \{/ { enabled = panel; host = 1 }
    /^\{\$API_HOST\} \{/   { enabled = api; host = 1 }
    enabled {
      print
      if (host && tls) print "    tls /certs/fullchain.pem /certs/privkey.pem"
    }
    { host = 0 }
  ' "$root/ops/staging/Caddyfile" > "$draft/Caddyfile"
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
    printf '#!/bin/sh\n# Contoh: %s ps | logs api | exec db pg_dump -U zoku -Fc zoku\n' "$config/zoku-compose"
    printf 'c=%q\n' "$config"
    cat <<'EOF'
root=$(cat "$c/install-root")
extra=
if [ -f "$c/postgres.env" ]; then extra="-f $root/ops/staging/postgres.yaml"; fi
if [ -f "$c/tls.override.yaml" ]; then extra="$extra -f $c/tls.override.yaml"; fi
unset SERVICE_UID SERVICE_GID WEB_HOST PANEL_HOST API_HOST ZOKU_STORAGE_HOST_DIR MIGRATOR_ENV API_ENV WORKER_ENV CADDY_CONFIG ZOKU_TLS_DIR ZOKU_DB_ENV
# shellcheck disable=SC2086
exec docker compose --project-name zoku-install --env-file "$c/compose.env" -f "$root/ops/staging/compose.yaml" $extra "$@"
EOF
  } > "$draft/zoku-compose"
  chmod 700 "$draft/zoku-compose"
  printf '%s\n' "$root" > "$draft/install-root"
  printf '%s %s %s\n' "$website" "$panel" "$service" > "$draft/components"
  mv -Tn -- "$draft" "$config"
  [[ ! -d $draft ]] || die 'Direktori konfigurasi sudah diisi oleh proses lain.'
  trap - EXIT
  printf 'Konfigurasi tersimpan di %s.\n' "$config"
fi

if (( configure_only )); then exit 0; fi

# Server Alpine baru belum punya Docker; pasang dengan persetujuan operator.
if [[ -f /etc/alpine-release ]] && (( $(id -u) == 0 )) &&
   ! { command -v docker && command -v curl && docker compose version; } >/dev/null 2>&1; then
  ask_yes 'Pasang Docker, Docker Compose, dan curl dengan apk' y
  (( answer )) || die 'Docker diperlukan untuk menjalankan layanan.'
  apk add --no-cache docker docker-cli-compose curl ca-certificates ||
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
compose_args=(--project-name zoku-install --env-file "$config/compose.env" -f "$root/ops/staging/compose.yaml")
if [[ -f $config/postgres.env ]]; then compose_args+=(-f "$root/ops/staging/postgres.yaml"); fi
if [[ -f $config/tls.override.yaml ]]; then compose_args+=(-f "$config/tls.override.yaml"); fi
compose() (
  unset SERVICE_UID SERVICE_GID WEB_HOST PANEL_HOST API_HOST ZOKU_STORAGE_HOST_DIR MIGRATOR_ENV API_ENV WORKER_ENV CADDY_CONFIG ZOKU_TLS_DIR ZOKU_DB_ENV
  docker compose "${compose_args[@]}" "$@"
)
compose config --quiet

if (( service )); then
  compose --profile maintenance run --rm migrate
  compose up -d api worker
fi

# Website and Panel use the same loopback API even when another installation owns it.
for (( attempt=1; attempt<=30; attempt++ )); do
  if curl -fsS --max-time 2 http://127.0.0.1:8080/readyz >/dev/null 2>&1; then break; fi
  if (( attempt == 30 )); then
    die 'ZokuService belum siap di 127.0.0.1:8080. Periksa database, izin storage dan log API, lalu jalankan ulang installer.'
  fi
  sleep 2
done

compose up -d edge
compose ps
printf 'Layanan yang dipilih sudah dijalankan. Periksa DNS dan HTTPS dari komputer pemain.\n'
if (( service )) && [[ -x $config/zoku-compose ]]; then
  web=$(sed -n "s/^WEB_HOST='\(.*\)'$/\1/p" "$config/compose.env")
  cat <<EOF

Langkah berikutnya, admin pertama:
  1. Buka https://$web/auth/register dan buat akun.
  2. $config/zoku-compose exec api /bin-kazoku/zokuservice bootstrap NAMA_AKUN
  3. $config/zoku-compose exec api /bin-kazoku/zokuservice enroll-staff NAMA_AKUN
EOF
  api_env=$(sed -n "s/^API_ENV='\(.*\)'$/\1/p" "$config/compose.env")
  if ! grep -q '^[[:space:]]*SMTP_USERNAME=' "$api_env"; then
    printf '\nSMTP belum diatur, jadi pendaftaran akun masih ditolak. Isi SMTP_USERNAME dan\n'
    printf 'SMTP_APP_PASSWORD di %s, lalu jalankan:\n  %s/zoku-compose up -d --force-recreate api\n' "$api_env" "$config"
  fi
fi

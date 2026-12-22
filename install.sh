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
  local prompt=$1 default=${2:-} secret=${3:-}
  if [[ -n $default ]]; then
    printf '%s [%s]: ' "$prompt" "$default" >&2
  else
    printf '%s: ' "$prompt" >&2
  fi
  if [[ $secret == secret ]]; then
    IFS= read -rs answer || die 'Input dihentikan.'
    printf '\n' >&2
  else
    IFS= read -r answer || die 'Input dihentikan.'
  fi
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
       -x $root/ops/build/bin/migrator && -f $root/zoku-service/db/migrations/008_zip_pack_uploads.sql ]] ||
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

  if (( service )); then
    printf '\nSiapkan PostgreSQL dan bucket S3 privat yang bisa diakses lewat HTTPS.\n'
    ask 'DATABASE_URL PostgreSQL' '' secret; database=$answer
    [[ $database == postgres://* || $database == postgresql://* ]] || die 'Gunakan DSN PostgreSQL yang valid.'
    ask 'Endpoint S3, contoh objects.example.net'; s3_endpoint=${answer,,}
    valid_domain "${s3_endpoint%%:*}" || die 'Endpoint S3 harus berupa hostname tanpa skema atau path.'
    if [[ $s3_endpoint == *:* ]]; then
      s3_port=${s3_endpoint#*:}
      [[ $s3_port =~ ^[1-9][0-9]{0,4}$ ]] && (( s3_port <= 65535 )) || die 'Port S3 tidak valid.'
    fi
    ask 'Nama bucket privat' kazoku-staging; bucket=$answer
    [[ $bucket =~ ^[a-z0-9][a-z0-9-]{1,61}[a-z0-9]$ && $bucket != kazoku-dev ]] ||
      die 'Pakai nama bucket staging yang valid, misalnya kazoku-staging.'
    ask 'S3 access key' '' secret; s3_access=$answer
    ask 'S3 secret key' '' secret; s3_secret=$answer
    [[ -n $s3_access && -n $s3_secret ]] || die 'Access key dan secret key S3 wajib diisi.'
  else
    printf 'Website dan Panel memakai ZokuService yang sudah berjalan pada 127.0.0.1:8080.\n'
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
  # The mount contains only detached public signatures. The parent stays private.
  mkdir -m 0755 -- "$draft/signatures"
  uid=$(id -u); gid=$(id -g)
  if (( uid == 0 )); then uid=65534; gid=65534; fi
  {
    env_line SERVICE_UID "$uid"
    env_line SERVICE_GID "$gid"
    env_line WEB_HOST "$web_host"
    env_line PANEL_HOST "$panel_host"
    env_line API_HOST "$api_host"
    env_line SIGNATURE_DIR "$config/signatures"
    env_line MIGRATOR_ENV "$config/migrator.env"
    env_line API_ENV "$config/api.env"
    env_line WORKER_ENV "$config/worker.env"
    env_line CADDY_CONFIG "$config/Caddyfile"
    env_line ZOKU_TLS_DIR "$tls_dir"
  } > "$draft/compose.env"

  : > "$draft/migrator.env"
  : > "$draft/api.env"
  : > "$draft/worker.env"
  if (( service )); then
    "$root/ops/build/bin/zoku" keygen > "$draft/release-sign.env"
    "$root/ops/build/bin/zoku" keygen | sed 's/^RELEASE_/UPDATE_/' > "$draft/update-sign.env"
    release_key=$(sed -n 's/^RELEASE_PUBLIC_KEY=//p' "$draft/release-sign.env")
    release_seed=$(sed -n 's/^RELEASE_PRIVATE_SEED=//p' "$draft/release-sign.env")
    update_key=$(sed -n 's/^UPDATE_PUBLIC_KEY=//p' "$draft/update-sign.env")
    env_line DATABASE_URL "$database" > "$draft/migrator.env"
    {
      env_line DATABASE_URL "$database"
      env_line WEB_ORIGIN "https://$web_host"
      env_line PANEL_ORIGIN "https://$panel_host"
      env_line S3_ENDPOINT "$s3_endpoint"
      env_line S3_ACCESS_KEY "$s3_access"
      env_line S3_SECRET_KEY "$s3_secret"
      env_line ZOKU_BUCKET "$bucket"
      env_line RELEASE_PUBLIC_KEY "$release_key"
    } > "$draft/api.env"
    cp -- "$draft/api.env" "$draft/worker.env"
    env_line RELEASE_PRIVATE_SEED "$release_seed" >> "$draft/worker.env"
    env_line UPDATE_PUBLIC_KEY "$update_key" >> "$draft/api.env"
    unset database s3_access s3_secret release_seed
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
  printf '%s\n' "$root" > "$draft/install-root"
  printf '%s %s %s\n' "$website" "$panel" "$service" > "$draft/components"
  mv -Tn -- "$draft" "$config"
  [[ ! -d $draft ]] || die 'Direktori konfigurasi sudah diisi oleh proses lain.'
  trap - EXIT
  printf 'Konfigurasi tersimpan di %s.\n' "$config"
fi

if (( configure_only )); then exit 0; fi

command -v docker >/dev/null || die 'Docker belum terpasang.'
command -v curl >/dev/null || die 'curl belum terpasang.'
docker compose version >/dev/null || die 'Plugin Docker Compose v2 diperlukan.'
compose_args=(--project-name zoku-install --env-file "$config/compose.env" -f "$root/ops/staging/compose.yaml")
if [[ -f $config/tls.override.yaml ]]; then compose_args+=(-f "$config/tls.override.yaml"); fi
compose() (
  unset SERVICE_UID SERVICE_GID WEB_HOST PANEL_HOST API_HOST SIGNATURE_DIR MIGRATOR_ENV API_ENV WORKER_ENV CADDY_CONFIG ZOKU_TLS_DIR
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
    die 'ZokuService belum siap di 127.0.0.1:8080. Periksa database, S3 dan log API, lalu jalankan ulang installer.'
  fi
  sleep 2
done

compose up -d edge
compose ps
printf 'Layanan yang dipilih sudah dijalankan. Periksa DNS dan HTTPS dari komputer pemain.\n'

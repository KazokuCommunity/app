#!/bin/sh
# Uji installer server dengan curl dan docker tiruan. Jalankan di container Alpine:
#   docker run --rm -e SERVER_TAG=server-v9.9.9 -v "$PWD/out:/assets:ro" \
#     -v "$PWD/ops/lab:/lab:ro" alpine:3.22 sh /lab/installer-test.sh
set -e
apk add --no-cache bash
mkdir /tmp/mock
cat > /tmp/mock/curl <<'MOCK'
#!/bin/sh
while [ "$#" -gt 0 ]; do
  if [ "$1" = http://127.0.0.1:8080/readyz ]; then
    exit 0
  fi
  if [ "$1" = -o ]; then
    if [ "${CORRUPT_ASSET:-0}" = 1 ]; then
      printf 'corrupt' > "$2"
    else
      cp /assets/zoku-server-linux-amd64.tar.gz "$2"
    fi
    exit
  fi
  shift
done
exit 1
MOCK
chmod +x /tmp/mock/curl
cat > /tmp/mock/docker <<'MOCK'
#!/bin/sh
case "$*" in
  *echo-args) echo "$*" ;;
  'compose version') exit 0 ;;
  inspect*) printf 'running\n' ;;
  *' ps -q '*) printf 'fixture-container\n' ;;
  *' exec -T api '*) test "${ZOKU_FIXTURE_SMTP_UNREAD:-0}" = 0 ;;
  *' up '*)
    if [ "${ZOKU_FIXTURE_FAILURE:-0}" = 1 ] && printf '%s\n' "$*" | grep -Fq "/$SERVER_TAG/"; then
      exit 1
    fi ;;
esac
MOCK
chmod +x /tmp/mock/docker
export PATH="/tmp/mock:$PATH"
if CORRUPT_ASSET=1 bash /assets/install.sh --configure-only > /tmp/corrupt.log 2>&1; then
  exit 1
fi
grep -F 'Checksum paket tidak cocok.' /tmp/corrupt.log
test ! -d "/opt/zoku/$SERVER_TAG"
if bash /assets/install.sh --configure-only > /tmp/download.log 2>&1; then
  exit 1
fi
cat /tmp/download.log
grep -F 'Terminal interaktif diperlukan.' /tmp/download.log
test -x "/opt/zoku/$SERVER_TAG/ops/build/bin/zokuservice"
printf '%s\n' y y y example.net '' '' n db.example.net 'Nama Salah' kazoku_app kazoku_data 'p@ss/w ord' n '' y |
  bash "/opt/zoku/$SERVER_TAG/install.sh" --configure-only
grep -F "API_HOST='api.example.net'" "$HOME/.config/zoku-install/compose.env"
grep -F "ZOKU_STORAGE_DIR='/storage'" "$HOME/.config/zoku-install/api.env"
grep -F "ZOKU_STORAGE_DIR='/storage'" "$HOME/.config/zoku-install/worker.env"
! grep -q '^S3_' "$HOME/.config/zoku-install/api.env"
grep -Fx "DATABASE_URL='postgres://kazoku_app:p%40ss%2Fw%20ord@db.example.net:5432/kazoku_data?sslmode=verify-full'" \
  "$HOME/.config/zoku-install/migrator.env"
test "$(stat -c '%a:%u:%g' "$HOME/.config/zoku-install/storage")" = 700:65534:65534
test "$(stat -c '%a' "$HOME/.config/zoku-install/migrator.env")" = 600
local_db="$HOME/db-bawaan"
printf '%s\n' y y y example.net '' '' '' kazoku_user kazoku_db '' '' smtp@example.net 'abcd efgh' 1 y |
  ZOKU_INSTALL_CONFIG_DIR="$local_db" bash "/opt/zoku/$SERVER_TAG/install.sh" --configure-only > /tmp/db.log 2>&1
! grep -q 'abcd' /tmp/db.log
grep -Fx "SMTP_USERNAME='smtp@example.net'" "$local_db/api.env"
grep -Fx "SMTP_APP_PASSWORD='abcdefgh'" "$local_db/api.env"
! grep -q '^SMTP_' "$local_db/worker.env"
! grep -q '^SMTP_' "$local_db/migrator.env"
! grep -q '^SMTP_' "$HOME/.config/zoku-install/api.env"
secret=$(sed -n "s/^POSTGRES_PASSWORD='\(.*\)'$/\1/p" "$local_db/postgres.env")
test "${#secret}" -eq 48
dsn="DATABASE_URL='postgres://kazoku_user:$secret@127.0.0.1:55432/kazoku_db?sslmode=disable'"
grep -Fx "$dsn" "$local_db/api.env"
grep -Fx "$dsn" "$local_db/worker.env"
grep -Fx "$dsn" "$local_db/migrator.env"
grep -Fx "POSTGRES_USER='kazoku_user'" "$local_db/postgres.env"
grep -Fx "POSTGRES_DB='kazoku_db'" "$local_db/postgres.env"
grep -Fx "ZOKU_DB_ENV='$local_db/postgres.env'" "$local_db/compose.env"
test "$(stat -c '%a' "$local_db/postgres.env")" = 600
test -x "$local_db/zoku-compose"
# Pembantu harus menyertakan berkas compose database.
"$local_db/zoku-compose" echo-args > /tmp/args.log 2>&1 || true
grep -F 'ops/staging/postgres.yaml' /tmp/args.log
test ! -e "$HOME/.config/zoku-install/postgres.env"
grep -Fx "ZOKU_LAN_ENV='$local_db/lan.env'" "$local_db/compose.env"
! grep -F 'lan.yaml' /tmp/args.log
printf "LAN_PORT='5432'\nLAN_ROLE='heidisql'\nLAN_NETWORKS='192.168.1.0/24'\n" > "$local_db/lan.env"
"$local_db/zoku-compose" echo-args > /tmp/args.log 2>&1 || true
grep -F 'ops/staging/lan.yaml' /tmp/args.log
rm "$local_db/lan.env"
# Cloudflare Tunnel: Caddy melayani HTTP di loopback, tanpa sertifikat.
tunnel="$HOME/tunnel"
printf '%s\n' y y y example.net '' '' '' '' '' '' n 2 8080 70000 8081 y y |
  ZOKU_INSTALL_CONFIG_DIR="$tunnel" bash "/opt/zoku/$SERVER_TAG/install.sh" --configure-only > /tmp/tunnel.log 2>&1
test "$(grep -c '^http://{$[A-Z]*_HOST}:8081 {$' "$tunnel/Caddyfile")" = 3
test "$(grep -c '^    bind 127.0.0.1$' "$tunnel/Caddyfile")" = 3
! grep -q 'tls ' "$tunnel/Caddyfile"
grep -Fx "ZOKU_TUNNEL='127.0.0.1:8081'" "$tunnel/compose.env"
test "$(grep -c '^{$[A-Z]*_HOST} {$' "$local_db/Caddyfile")" = 3
# Server Alpine tanpa Docker: installer memasangnya lewat apk (tiruan).
mkdir /tmp/apk-mock
cat > /tmp/apk-mock/apk <<'MOCK'
#!/bin/sh
echo "$*" >> /tmp/apk.log
cp /tmp/mock/docker /tmp/mock/curl /tmp/apk-mock/
MOCK
chmod +x /tmp/apk-mock/apk
printf 'y\n' |
  PATH="/tmp/apk-mock:$(echo "$PATH" | sed 's@/tmp/mock:@@')" ZOKU_INSTALL_CONFIG_DIR="$local_db" \
  bash "/opt/zoku/$SERVER_TAG/install.sh" > /tmp/apk-install.log
grep -Fx 'add --no-cache docker docker-cli-compose curl ca-certificates' /tmp/apk.log
grep -F 'https://example.net/auth/register' /tmp/apk-install.log
grep -F 'zoku-compose exec api /bin-kazoku/zokuservice bootstrap' /tmp/apk-install.log
! grep -F 'SMTP belum diatur' /tmp/apk-install.log
# Perintah zokuManage terpasang dan membaca paket yang aktif.
grep -Fx "ZOKU_INSTALL_CONFIG_DIR='$local_db'" /usr/local/bin/zokuManage
zokuManage --help | grep -F 'Pengelola server Zoku'
rm /usr/local/bin/zokuManage /usr/local/bin/zokumanage
c="$HOME/.config/zoku-install"
old=/opt/zoku/server-v0.0.0
target="/opt/zoku/$SERVER_TAG"
cp -a "$target" "$old"
rm -r "$target"
printf '%s\n' "$old" > "$c/install-root"
printf '\n# Fixture Cloudflare Tunnel\n' >> "$c/Caddyfile"
printf 'fixture\n' > "$c/storage/fixture"
if ZOKU_FIXTURE_FAILURE=1 bash /assets/update.sh; then exit 1; fi
test ! -e "$target"
test "$(cat "$c/install-root")" = "$old"
bash /assets/update.sh
test ! -e "$old"
test "$(cat "$c/install-root")" = "$target"
grep -F '# Fixture Cloudflare Tunnel' "$c/Caddyfile"
test -x /usr/local/bin/zokuManage
test "$(cat "$c/storage/fixture")" = fixture
# Installer versi lain tidak menimpa konfigurasi yang ada, dan menyebut jalan keluarnya.
cp "$c/compose.env" /tmp/compose.before
printf '%s\n' "$old" > "$c/install-root"
if bash "$target/install.sh" --configure-only < /dev/null > /tmp/lama.log 2>&1; then exit 1; fi
grep -F 'konfigurasi server-v0.0.0. Pakai update.sh' /tmp/lama.log
cmp /tmp/compose.before "$c/compose.env"
printf '%s\n' "$target" > "$c/install-root"
cp "$c/api.env" "$c/api-custom.env"
printf "\nexport SMTP_USERNAME='old@example.net'\nSMTP_APP_PASSWORD='old-fixture'\n" >> "$c/api-custom.env"
sed -i 's@/api.env@/api-custom.env@' "$c/compose.env"
cp "$c/api-custom.env" /tmp/api.before
if printf '%s\n' smtp@example.net 'smtp-fixture-secret' |
  ZOKU_FIXTURE_SMTP_UNREAD=1 bash "$target/ops/installer/server-maintenance.sh" update "$target" --smtp > /tmp/smtp.log 2>&1; then
  exit 1
fi
cmp /tmp/api.before "$c/api-custom.env"
printf '%s\n' smtp@example.net 'smtp-fixture-secret' |
  bash "$target/ops/installer/server-maintenance.sh" update "$target" --smtp >> /tmp/smtp.log 2>&1
! grep -Fq 'smtp-fixture-secret' /tmp/smtp.log
grep -Fq 'Konfigurasi SMTP terbaca oleh API' /tmp/smtp.log
grep -Fq "SMTP_USERNAME='smtp@example.net'" "$c/api-custom.env"
test "$(grep -c 'SMTP_USERNAME=' "$c/api-custom.env")" = 1
! grep -q '^SMTP_' "$c/api.env"
test "$(stat -c '%a' "$c/api-custom.env")" = 600
# Simpan data: hanya layanan yang dilepas. Skrip lewat pipa harus tetap terbaca utuh.
cat /assets/uninstall.sh | bash -s -- --yes
test ! -e /usr/local/bin/zokuManage
test -x "$target/install.sh"
test "$(cat "$c/storage/fixture")" = fixture
test -s "$c/api.env"
# Hapus semua: folder yang memuat folder rumah ditolak, sisanya bersih.
mkdir "$HOME/luar"
sed -i "s@^ZOKU_STORAGE_HOST_DIR=.*@ZOKU_STORAGE_HOST_DIR='$HOME/luar'@" "$c/compose.env"
cp "$c/install-root" "$c/components" "$c/compose.env" "$HOME/"
if ZOKU_INSTALL_CONFIG_DIR="$HOME" bash /assets/uninstall.sh --hapus-semua --yes > /tmp/tolak.log 2>&1; then exit 1; fi
grep -F 'tidak dihapus' /tmp/tolak.log
test -s "$c/api.env"
test -x "$target/install.sh"
if bash /assets/uninstall.sh --simpan --hapus-semua --yes; then exit 1; fi
bash /assets/uninstall.sh --hapus-semua --yes > /tmp/hapus.log
cat /tmp/hapus.log
grep -F "$HOME/luar" /tmp/hapus.log
test -d "$HOME/luar"
test ! -e "$c"
test ! -e /opt/zoku
test -s "$local_db/api.env"

#!/bin/sh
set -eu
umask 077
cd "$(dirname "$0")"
if [ -e .env ]; then
  echo "ops/.env sudah ada" >&2
  exit 1
fi
case "${1:-}" in ""|--lab) ;; *) echo "setup-local.sh [--lab]" >&2; exit 1 ;; esac
secret() { openssl rand -hex 32; }
app_password=$(secret)
tmp=$(mktemp .env.XXXXXX)
trap 'rm -f "$tmp"' EXIT
cat > "$tmp" <<VARS
ZOKU_ENV=local
POSTGRES_PASSWORD=$(secret)
KAZOKU_PASSWORD=$app_password
DATABASE_URL=postgres://kazoku:$app_password@127.0.0.1:55432/kazoku?sslmode=disable
ZOKU_STORAGE_DIR=$PWD/build/storage
WEB_ORIGIN=http://localhost:5173
PANEL_ORIGIN=http://127.0.0.1:5174
VARS
if [ "${1:-}" = --lab ]; then echo "ZOKU_LAB_TOKEN=$(secret)" >> "$tmp"; fi
mkdir -p build/storage
mv "$tmp" .env

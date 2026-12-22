#!/bin/sh
# Jalankan dari checkout lokal. Batasi variabel yang diwariskan tiap proses.
set -eu
cd "$(dirname "$0")/.."
if [ "${1:-}" = launcher-local ]; then
  if [ -z "${MICROSOFT_CLIENT_ID:-}" ] && [ -r ops/.env ]; then
    MICROSOFT_CLIENT_ID=$(sed -n 's/^MICROSOFT_CLIENT_ID=\([a-fA-F0-9-]*\)$/\1/p' ops/.env)
    export MICROSOFT_CLIENT_ID
  fi
  if [ -z "${JAVA_HOME:-}" ] && [ -x "$HOME/.local/share/PrismLauncher/java/java-runtime-delta/bin/java" ]; then
    export JAVA_HOME="$HOME/.local/share/PrismLauncher/java/java-runtime-delta"
  fi
  exec ./zoku-launcher/target/debug/zoku-launcher --uji-lokal
fi
. ./ops/.env
[ "$ZOKU_ENV" = local ] || exit 1
export ZOKU_ENV
bin=$PWD/ops/build/bin
export XDG_CONFIG_HOME=$PWD/ops/build/config
case "${1:-}" in
  launcher)
    export RELEASE_PUBLIC_KEY
    export MICROSOFT_CLIENT_ID ZOKU_MINECRAFT_HOME ZOKU_GAME_LOGIN
    exec ./zoku-launcher/target/debug/zoku-launcher ;;
  sync-whitelist) export DATABASE_URL; exec "$bin/zokuservice" "$@" ;;
  migrate)
    export DATABASE_URL
    cd zoku-service
    exec "$bin/migrator" up ;;
  serve|worker|bootstrap|enroll-staff|publish-pack)
    if [ "$1" = serve ] && [ -r ops/.env.smtp ]; then
      . ./ops/.env.smtp
      export SMTP_USERNAME SMTP_APP_PASSWORD
    fi
    export GAME_STATUS_ADDR
    export UPDATE_DIR UPDATE_PUBLIC_KEY
    if [ "$1" = worker ]; then export DISCORD_WEBHOOK RELEASE_PRIVATE_SEED; fi
    if [ "$1" = publish-pack ]; then export RELEASE_PRIVATE_SEED; fi
    export DATABASE_URL S3_ENDPOINT S3_ACCESS_KEY S3_SECRET_KEY RELEASE_PUBLIC_KEY
    export WEB_ORIGIN PANEL_ORIGIN
    export ZOKU_LAB_TOKEN
    exec "$bin/zokuservice" "$@" ;;
  cli)
    shift
    case "$*" in
      'auth login --lab') export ZOKU_LAB_TOKEN ;;
      'release upload '*) export RELEASE_PRIVATE_SEED ;;
    esac
    exec "$bin/zoku" "$@" ;;
  test-release)
    export RELEASE_PRIVATE_SEED ZOKU_CLI=$bin/zoku
    exec python3 ops/lab/release.py ;;
  *)
    echo "local.sh migrate | serve | worker | bootstrap USERNAME | enroll-staff USERNAME | cli ... | test-release | launcher | publish-pack DIR VERSION | sync-whitelist DIR" >&2
    exit 1 ;;
esac

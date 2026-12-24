#!/bin/sh
# Supply consistent, read-only snapshots. Authentication via libpq service files.
set -eu
umask 077
: "${RESTIC_REPOSITORY:?}" "${RESTIC_PASSWORD_FILE:?}" "${SNAPSHOT_ROOT:?}" "${PRIVATE_TMP:?}"
test -s "$SNAPSHOT_ROOT/release.json"
for item in world config artifacts; do
  test -d "$SNAPSHOT_ROOT/$item"
done
tmp=$(mktemp -d "$PRIVATE_TMP/kazoku.XXXXXXXX")
trap 'rm -f "$tmp/kazoku.dump" "$tmp/logto.dump"; rmdir "$tmp"' EXIT
pg_dump --dbname=service=kazoku_backup -Fc -f "$tmp/kazoku.dump"
# Hanya instalasi lama yang masih menyimpan database Logto.
if [ "${BACKUP_LOGTO:-0}" = 1 ]; then
  pg_dump --dbname=service=logto_backup -Fc -f "$tmp/logto.dump"
fi
restic backup --tag kazoku -- "$tmp" "$SNAPSHOT_ROOT"

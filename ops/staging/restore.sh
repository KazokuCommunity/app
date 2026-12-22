#!/bin/sh
# Restore files only. Never connect to a live database or overwrite a world.
set -eu
umask 077
: "${RESTIC_REPOSITORY:?}" "${RESTIC_PASSWORD_FILE:?}"
id=${1:?snapshot ID}
dest=${2:?new absolute directory}
case "$id" in *[!0-9a-f]*) exit 2;; esac
test "${#id}" -eq 64
case "$dest" in /*) ;; *) exit 2;; esac
mkdir -m 700 -- "$dest"
restic restore "$id" --target "$dest" --verify
find "$dest" -name '*.dump' -print

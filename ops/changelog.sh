#!/bin/sh
# Mencetak catatan satu versi dari CHANGELOG.md, untuk catatan rilis.
# Pakai: sh ops/changelog.sh server-v0.4.0
#        sh ops/changelog.sh launcher-v0.2.0
set -eu
[ $# -eq 1 ] || { echo "Pakai: sh ops/changelog.sh server-vX.Y.Z | launcher-vX.Y.Z" >&2; exit 2; }
notes=$(awk -v name="$1" '
  { sub(/\r$/, "") }
  /^## / { found = ($2 == name); next }
  found { print }
' "$(dirname "$0")/../CHANGELOG.md" | sed '/./,$!d')
[ -n "$notes" ] || { echo "CHANGELOG.md belum punya catatan untuk $1." >&2; exit 1; }
printf '%s\n' "$notes"

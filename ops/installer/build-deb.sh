#!/bin/sh
set -eu

if [ "$#" -ne 3 ]; then
  printf 'Usage: sh %s VERSION BINARY OUTPUT_DIRECTORY\n' "$0" >&2
  exit 2
fi

version=$1 binary=$2 output=$3
installer_dir=$(CDPATH='' cd -- "$(dirname "$0")" && pwd)
dpkg --validate-version "$version"
header=$(LC_ALL=C readelf -h "$binary")
if ! printf '%s\n' "$header" | grep -Eq 'Class:.*ELF64' ||
   ! printf '%s\n' "$header" | grep -Eq 'Machine:.*X86-64'; then
  printf 'A Linux x86_64 ELF binary is required.\n' >&2
  exit 1
fi
glibc=$(LC_ALL=C readelf --version-info "$binary" |
  sed -n 's/.*Name: GLIBC_\([0-9.]*\) .*/\1/p' | sort -Vu | tail -n 1)
if [ -z "$glibc" ]; then
  printf 'Could not determine the glibc version required by the launcher.\n' >&2
  exit 1
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
chmod 755 "$work"
mkdir -p "$output" "$work/DEBIAN" "$work/usr/bin" "$work/usr/share/applications"
install -Dm755 "$binary" "$work/usr/lib/zoku-launcher/zoku-launcher"
ln -s ../lib/zoku-launcher/zoku-launcher "$work/usr/bin/zoku-launcher"
install -Dm644 "$installer_dir/zoku-launcher.png" "$work/usr/share/pixmaps/zoku-launcher.png"

cat > "$work/DEBIAN/control" <<EOF
Package: zokulauncher
Version: $version
Architecture: amd64
Section: games
Priority: optional
Maintainer: Kazoku Community
Depends: libc6 (>= $glibc), libgcc-s1, libxcb1, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libfontconfig1, libvulkan1, ca-certificates, xdg-utils
Homepage: https://zokuy.my.id
Description: Minecraft launcher for Kazoku Survival SMP
 Installs Minecraft, NeoForge and the Kazoku modpack and keeps them up to date.
EOF

cat > "$work/usr/share/applications/zokulauncher.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=ZokuLauncher
Comment=Play Minecraft on Kazoku Survival SMP
Exec=/usr/bin/zoku-launcher
Icon=zoku-launcher
Terminal=false
Categories=Game;
EOF

dpkg-deb --root-owner-group -Zxz --build "$work" "$output/zokulauncher_${version}_amd64.deb"

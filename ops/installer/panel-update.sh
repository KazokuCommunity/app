#!/usr/bin/env bash
# Run from the installer owner's scheduler. Only the release version is read
# from the API mailbox. The executable and origin are fixed here.
set -euo pipefail
umask 077

config=${ZOKU_INSTALL_CONFIG_DIR:-"${XDG_CONFIG_HOME:-"$HOME/.config"}/zoku-install"}
storage="$config/storage"
[[ $config == /* && ! -L $config && -f $config/install-root && -d $storage && ! -L $storage ]]
export ZOKU_INSTALL_CONFIG_DIR="$config"
exec 9>"$config/panel-update.lock"
flock -n 9 || exit 0

work=$(mktemp -d "$config/.panel-update-XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
tag_pattern='^server-v[0-9]{1,9}\.[0-9]{1,9}\.[0-9]{1,9}$'
active=$(<"$config/install-root")
current=${active##*/}
[[ $current =~ $tag_pattern ]]
latest=$current
state=unavailable
origin=https://github.com/KazokuCommunity/get/releases
download() {
  curl -fsSL --proto '=https' --proto-redir '=https' --connect-timeout 8 \
    --max-time 25 --max-filesize 65536 -o "$work/updater" "$1"
}
script_tag() {
  sed -n "s/^tag='\([^']*\)'$/\1/p" "$work/updater"
}
write_state() {
  printf '{"current":"%s","latest":"%s","state":"%s","checked":%s}\n' \
    "$current" "$latest" "$state" "$(date +%s)" > "$work/status"
  chmod 0644 "$work/status"
  mv -fT -- "$work/status" "$storage/panel-update.json"
}

if download "$origin/latest/download/update.sh"; then
  next=$(script_tag)
  if [[ $next =~ $tag_pattern ]]; then
    latest=$next
    state=current
    if [[ $latest != "$current" && $(printf '%s\n' "$current" "$latest" | sort -V | tail -n1) == "$latest" ]]; then
      state=available
    fi
  fi
fi

if [[ $state == available ]] && mv -T -- "$storage/panel-update.request" "$work/request" 2>/dev/null; then
  requested=''
  if [[ -f $work/request && ! -L $work/request ]]; then
    requested=$(head -c 64 "$work/request")
  fi
  if [[ $requested == "$latest" ]] && download "$origin/download/$latest/update.sh" &&
      [[ $(script_tag) == "$latest" ]] && grep -qx "mode='update'" "$work/updater"; then
    state=running
    write_state
    if bash "$work/updater" </dev/null; then
      active=$(<"$config/install-root")
      current=${active##*/}
      [[ $current =~ $tag_pattern ]]
      state=current
    else
      state=failed
    fi
  fi
elif [[ $state == current ]]; then
  rm -f -- "$storage/panel-update.request"
fi
write_state

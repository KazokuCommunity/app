# shellcheck shell=bash
# Tampilan terminal untuk install.sh. Hanya bash dan kode ANSI, tanpa program tambahan.
# Tanpa terminal (masukan lewat pipa) semua fungsi kembali ke pertanyaan baris biasa.

tui=0
if [[ -t 0 && -t 1 && ${TERM:-dumb} != dumb && ${ZOKU_PLAIN:-0} != 1 ]]; then tui=1; fi
bold='' dim='' accent='' good='' warn='' bad='' reset=''
if (( tui )) && [[ -z ${NO_COLOR:-} ]]; then
  bold=$'\033[1m' dim=$'\033[2m' accent=$'\033[38;5;215m' good=$'\033[32m' warn=$'\033[33m' bad=$'\033[31m' reset=$'\033[0m'
fi

die() {
  if (( tui )); then printf '\n%s  ✖ %s%s\n' "$bad" "$*" "$reset" >&2; else printf 'Zoku: %s\n' "$*" >&2; fi
  exit 1
}
show_cursor() { if (( tui )); then printf '\033[?25h' >&2; fi; }

steps=(Server Layanan Domain Database Email HTTPS Ringkasan)
# screen NOMOR JUDUL [PENJELASAN...]: layar baru dengan kemajuan langkah.
screen() {
  local number=$1 title=$2 index; shift 2
  if (( ! tui )); then printf '\n%s\n' "$title"; return; fi
  printf '\033[H\033[2J\033[3J\n  %s⛩  Zoku%s  %sinstaller server%s\n\n  ' "$bold$accent" "$reset" "$dim" "$reset"
  for index in "${!steps[@]}"; do
    if (( index + 1 < number )); then printf '%s✔ %s%s  ' "$good" "${steps[index]}" "$reset"
    elif (( index + 1 == number )); then printf '%s● %s%s  ' "$bold$accent" "${steps[index]}" "$reset"
    else printf '%s○ %s%s  ' "$dim" "${steps[index]}" "$reset"; fi
  done
  printf '\n\n  %s%s%s\n\n' "$bold" "$title" "$reset"
  for index in "$@"; do info "$index"; done
  if (( $# )); then printf '\n'; fi
}
info() { if (( tui )); then printf '  %s│%s %s\n' "$accent" "$reset" "$*"; else printf '%s\n' "$*"; fi; }
fact() { printf '  %-16s %s\n' "$1" "$2"; }
ok_line() { printf '  %s✔%s %s\n' "$good" "$reset" "$*"; }
warn_line() { printf '  %s!%s %s\n' "$warn" "$reset" "$*"; }

# ask PERTANYAAN [BAWAAN]: jawaban ada di $answer.
ask() {
  local prompt=$1 default=${2:-}
  if (( tui )); then
    printf '\n  %s%s%s' "$bold" "$prompt" "$reset" >&2
    if [[ -n $default ]]; then printf ' %s(Enter: %s)%s' "$dim" "$default" "$reset" >&2; fi
    printf '\n  %s›%s ' "$accent" "$reset" >&2
  elif [[ -n $default ]]; then printf '%s [%s]: ' "$prompt" "$default" >&2
  else printf '%s: ' "$prompt" >&2; fi
  IFS= read -r answer || die 'Input dihentikan.'
  answer=${answer%$'\r'}
  answer=${answer:-$default}
}
ask_secret() {
  if (( tui )); then printf '\n  %s%s%s %s(tidak ditampilkan)%s\n  %s›%s ' "$bold" "$1" "$reset" "$dim" "$reset" "$accent" "$reset" >&2
  else printf '%s (tidak ditampilkan): ' "$1" >&2; fi
  IFS= read -rs answer || die 'Input dihentikan.'
  printf '\n' >&2
  answer=${answer%$'\r'}
}
# menu BAWAAN PILIHAN...: panah atau angka, Enter memilih. $answer berisi nomor mulai 0.
menu() {
  local current=$1 count key rest index; shift
  count=$#
  if (( ! tui )); then
    for (( index=1; index<=count; index++ )); do printf '  %d) %s\n' "$index" "${!index}" >&2; done
    while true; do
      ask 'Pilih nomor' "$(( current + 1 ))"
      if [[ $answer =~ ^[1-9]$ ]] && (( answer <= count )); then answer=$(( answer - 1 )); return; fi
    done
  fi
  printf '\033[?25l' >&2
  while true; do
    index=0
    for rest in "$@"; do
      if (( index == current )); then printf '\r\033[K  %s❯ %s%s\n' "$bold$accent" "$rest" "$reset" >&2
      else printf '\r\033[K    %s\n' "$rest" >&2; fi
      index=$(( index + 1 ))
    done
    IFS= read -rsn1 key || die 'Input dihentikan.'
    case "$key" in
      '') break ;;
      $'\033')
        rest=''; IFS= read -rsn2 -t 0.2 rest || true
        case "$rest" in
          '[A'|OA) current=$(( (current + count - 1) % count )) ;;
          '[B'|OB) current=$(( (current + 1) % count )) ;;
        esac ;;
      [1-9]) if (( key <= count )); then current=$(( key - 1 )); fi ;;
    esac
    printf '\033[%dA' "$count" >&2
  done
  show_cursor
  answer=$current
}
# ask_yes PERTANYAAN y|n: $answer menjadi 1 atau 0.
ask_yes() {
  if (( tui )); then
    printf '\n  %s%s%s\n' "$bold" "$1" "$reset" >&2
    if [[ $2 == y ]]; then menu 0 Ya Tidak; else menu 1 Ya Tidak; fi
    answer=$(( 1 - answer ))
    return
  fi
  while true; do
    ask "$1 (y/n)" "$2"
    case "${answer,,}" in
      y|ya) answer=1; return ;;
      n|tidak) answer=0; return ;;
    esac
  done
}
pause() { if (( tui )); then printf '\n  %sTekan Enter untuk melanjutkan%s ' "$dim" "$reset" >&2; IFS= read -r _ || true; fi; }

# task LABEL PERINTAH...: menjalankan pekerjaan dengan penanda berputar; keluarannya masuk $task_log.
task_log=/dev/null
task() {
  local label=$1 pid start frame=0 marks='⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏' status=0; shift
  if (( ! tui )); then printf '%s…\n' "$label"; "$@"; return; fi
  printf '\n== %s\n' "$label" >> "$task_log"
  start=$SECONDS
  "$@" >> "$task_log" 2>&1 < /dev/null &
  pid=$!
  printf '\033[?25l'
  while kill -0 "$pid" 2>/dev/null; do
    printf '\r\033[K  %s%s%s %s %s%ds%s' "$accent" "${marks:frame:1}" "$reset" "$label" "$dim" "$(( SECONDS - start ))" "$reset"
    frame=$(( (frame + 1) % ${#marks} ))
    sleep 0.2
  done
  wait "$pid" || status=$?
  show_cursor
  if (( status == 0 )); then
    printf '\r\033[K'; ok_line "$label $dim$(( SECONDS - start ))s$reset"
  else
    printf '\r\033[K  %s✖ %s%s\n\n' "$bad" "$label" "$reset"
    tail -n 14 "$task_log" | while IFS= read -r line; do printf '    %s%s%s\n' "$dim" "$line" "$reset"; done
    printf '\n  Catatan lengkap: %s\n' "$task_log"
  fi
  return "$status"
}

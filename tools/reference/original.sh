#!/usr/bin/env bash
# Runs the original Stars! in Windows for Workgroups 3.11 in DOSBox-X, on a display nobody sees,
# to compare the rebuild with.
#
#   tools/reference/original.sh start <game folder> [arguments to Stars!]
#   tools/reference/original.sh shot <file.png>
#   tools/reference/original.sh stop
#
# STARS_REFERENCE is a folder with STARS.exe, STARS!.HLP and a WINDOWS folder set up for
# DOSBox-X's S3 Trio at 1024x768. None of it is in this repository. The game folder is drive S:
# and is written to, so give it a copy. Between start and stop, xdotool works on DISPLAY :77.
set -euo pipefail

: "${STARS_REFERENCE:?a folder with STARS.exe, STARS!.HLP and WINDOWS}"
display=:${STARS_REFERENCE_DISPLAY:-77}
state=${TMPDIR:-/tmp}/stars-reference${display/:/-}

start() {
  local game
  game=$(realpath "$1")
  shift
  stop
  mkdir -p "$state/c"
  cp -R "$STARS_REFERENCE/WINDOWS" "$state/c/WINDOWS"
  # Stars! is Windows' shell, so that Windows ends when Stars! does. Windows hands its own arguments on.
  sed -i "s/^shell=[^\r]*/shell=P:\\\\STARS.EXE/" "$state/c/WINDOWS/SYSTEM.INI"
  if [ -f "$STARS_REFERENCE/STARS.INI" ]; then
    cp "$STARS_REFERENCE/STARS.INI" "$state/c/WINDOWS/STARS.INI"
  fi

  cat >"$state/dosbox.conf" <<CONF
[sdl]
output=surface
showmenu=false
autolock=false
mouse_emulation=integration
clip_mouse_button=none
clip_key_modifier=none
middle_unlock=none
windowposition=0,0
[dosbox]
memsize=64
machine=svga_s3
fastbioslogo=true
quit warning=false
[cpu]
core=dynamic
cputype=pentium
cycles=max
integration device=true
[dos]
hard drive data rate limit=0
[mixer]
nosound=true
[sblaster]
sbtype=none
[autoexec]
mount c "$state/c"
mount p "$STARS_REFERENCE"
mount s "$game"
c:
set PATH=C:\WINDOWS
set TEMP=C:\WINDOWS\TEMP
device c:\windows\ifshlp.sys
s:
c:\windows\win $*
exit
CONF

  Xvnc "$display" -geometry 1024x768 -depth 24 -SecurityTypes None -localhost \
    >"$state/screen.log" 2>&1 &
  echo $! >"$state/screen.pid"
  until DISPLAY=$display xdotool getdisplaygeometry >/dev/null 2>&1; do sleep 0.2; done
  DISPLAY=$display SDL_AUDIODRIVER=dummy HOME=$state \
    dosbox-x -nopromptfolder -fastlaunch -conf "$state/dosbox.conf" >"$state/dosbox.log" 2>&1 &
  echo $! >"$state/dosbox.pid"
}

shot() {
  import -display "$display" -window root "$1"
}

stop() {
  local pid
  for pid in dosbox screen; do
    if [ -f "$state/$pid.pid" ]; then kill "$(cat "$state/$pid.pid")" 2>/dev/null || true; fi
  done
  rm -rf "$state"
}

command=${1:-}
shift || true
case $command in
  start) [ "$#" -ge 1 ] && start "$@" ;;
  shot) [ "$#" -eq 1 ] && shot "$1" ;;
  stop) stop ;;
  *)
    sed -n '2,12s/^# \{0,1\}//p' "$0" >&2
    exit 2
    ;;
esac

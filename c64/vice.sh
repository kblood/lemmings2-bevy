#!/bin/sh
# Spil en bane i VICE i et vindue: sh c64/vice.sh [bane 1-120] [flere x64sc-valg]
# Kraever banebillederne i c64/build (se LAGRING.md) og C64-ROM'er (VICE_ROMS).
# Uden Command Interface kan spillet ikke selv hente baner, saa banen vaelges her;
# det, der vaelges i spillets menu, skifter kun navnet (startapp/ saetter ogsaa navnet).
set -e
cd "$(dirname "$0")"
bane=${1:-1}
[ $# -gt 0 ] && shift
image=build/reu$((bane - 1)).reu
[ -f "$image" ] || { echo "mangler $image (se LAGRING.md)" >&2; exit 1; }
[ -f build/music.bin ] || { echo "mangler build/music.bin (se MUSIK.md)" >&2; exit 1; }
both=$(mktemp --suffix=.reu)
trap 'rm -f "$both"' EXIT
cat "$image" build/music.bin >"$both"
truncate -s 1M "$both"
[ -f build/l2c64.prg ] || sh build.sh
ROMS=${VICE_ROMS:-/mnt/gamesNTFS/Games/Emulator/C64/SDL2VICE-3.9-win64/C64}
x64sc -default \
    -kernal "$ROMS/kernal-901227-03.bin" -basic "$ROMS/basic-901226-01.bin" -chargen "$ROMS/chargen-901225-01.bin" \
    -reu -reusize 1024 -reuimage "$both" -controlport1device 3 -mouse -autostartprgmode 1 "$@" -autostart build/l2c64.prg

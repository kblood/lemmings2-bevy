#!/bin/sh
# Spil en bane i VICE i et vindue: sh c64/vice.sh [bane 1-120] [flere x64sc-valg]
# Kraever banebilleder, musik og front.bin i c64/build (se LAGRING.md) og C64-ROM'er (VICE_ROMS).
# Banens forhaandsvisning aabnes. Uden Command Interface ligger kun Classic-banerne i REU'en
# (image.py). Fremgangen gemmes i build/lemmings2.sav.
set -e
cd "$(dirname "$0")"
bane=${1:-1}
[ $# -gt 0 ] && shift
both=$(mktemp --suffix=.reu)
trap 'rm -f "$both"' EXIT
python3 image.py $((bane - 1)) "$both"
[ -f build/l2c64.prg ] || sh build.sh
ROMS=${VICE_ROMS:-/mnt/gamesNTFS/Games/Emulator/C64/SDL2VICE-3.9-win64/C64}
x64sc -default \
    -kernal "$ROMS/kernal-901227-03.bin" -basic "$ROMS/basic-901226-01.bin" -chargen "$ROMS/chargen-901225-01.bin" \
    -reu -reusize 16384 -reuimage "$both" -reuimagerw -controlport1device 3 -mouse -autostartprgmode 1 "$@" -autostart build/l2c64.prg
# fremgangen gemmes til naeste gang
python3 image.py --gem "$both"

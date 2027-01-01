#!/bin/sh
# Spil i VICE i et vindue, med datafilerne fra c64/build/l2data som drev 8:
#   sh c64/vice.sh [intro|menu|demo|bane 1-124] [flere x64sc-valg]
# Uden valg spilles introen og derefter hovedmenuen; et banenummer (121-124 er
# oevebanerne) aabner dens forhaandsvisning, og demo spiller alle baner med en loesning. Kraever en bygget c64/build (LAGRING.md) og C64-ROM'er
# (VICE_ROMS). Fremgangen gemmes i build/l2data/lemmings2.sav.
set -e
cd "$(dirname "$0")"
valg=${1:-intro}
[ $# -gt 0 ] && shift
[ -f build/l2c64.prg ] || sh build.sh
[ -d build/l2data ] || python3 pack.py
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
case $valg in
    intro) python3 image.py --start "$tmp/start.reu" --intro ;;
    menu) python3 image.py --start "$tmp/start.reu" ;;
    demo) python3 image.py --start "$tmp/start.reu" --demo ;;
    *[!0-9]*|0*) echo "ukendt valg: $valg (intro, menu, demo eller et banenummer)" >&2; exit 1 ;;
    12[5-9]|1[3-9]?|[2-9]??|????*) echo "der er ingen bane $valg (1-124)" >&2; exit 1 ;;
    *) python3 image.py --start "$tmp/start.reu" --bane $((valg - 1)) ;;
esac
# ROM'erne gennem -directory: med -kernal slaar VICE de virtuelle drev fra
ROMS=${VICE_ROMS:?set VICE_ROMS to the folder with the C64 ROMs (kernal-901227-03.bin, basic-901226-01.bin, chargen-901225-01.bin)}
mkdir "$tmp/C64"
for f in kernal-901227-03.bin basic-901226-01.bin chargen-901225-01.bin; do
    [ -f "$ROMS/$f" ] && cp "$ROMS/$f" "$tmp/C64/"
done
x64sc -default -directory "$tmp:\$\$" \
    -device8 1 -fs8 build/l2data +drive8truedrive -virtualdev8 \
    -reu -reusize 16384 -reuimage "$tmp/start.reu" \
    -controlport1device 3 -mouse -autostartprgmode 1 "$@" -autostart build/l2c64.prg

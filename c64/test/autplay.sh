#!/bin/sh
# PLAN-C64 kriterie 70: build.sh test spiller alle medfoelgende baner
# selv (indlejret handlingsplan i reu<N>.reu) og melder hvilke der
# blev vundet. Koeres af build.sh test; SKIP_AUTOPLAY=1 springer over.
# Slutkoden er 1, naar en bane ikke er vundet.
set -eu
cd "$(dirname "$0")/.." || exit 1
T=${TMPDIR:-/tmp}
fejl=0
for n in ${LEVELS:-0 1 2 3 4 5 6 7 8 9}; do
    src="build/reu$n.reu"
    [ -f "$src" ] || { echo "AUTOPLAY: mangler $src"; fejl=1; continue; }
    cp "$src" "$T/ap$n.reu"
    python3 - "$T/ap$n.reu" <<'PYTHON'
import sys
with open(sys.argv[1], "r+b") as image:
    image.seek(0x7f040)
    image.write(bytes([1]))
    image.truncate(16 << 20)     # prg'ens stykker ligger i bank $5E
PYTHON
    rm -f "$T/ap$n.png"
    VICE_EXTRA="-reuimagerw -reuimage $T/ap$n.reu" \
        VICE_ROMS="${VICE_ROMS:?set VICE_ROMS to the folder with the C64 ROMs (kernal-901227-03.bin, basic-901226-01.bin, chargen-901225-01.bin)}" \
        sh test/run.sh build/l2c64-test.prg "$T/ap$n.png" 250000000 16384 \
        > "$T/ap$n.log" 2>&1
    # sb-block ved REU 0x7e100: [0]=4 [1]=seen_exit [2]=total [3]=sit [4]=over [5]=saved
    set -- $(od -An -tu1 -j 516352 -N 6 "$T/ap$n.reu")
    seen_exit=$2; saved=$6; total=$3; sit=$4; over=$5
    if [ "$over" -ne 0 ] && [ "$saved" -ne 0 ]; then
        res="VUNDET"
    elif [ "$over" -ne 0 ]; then
        res="SLUT (0 reddet)"; fejl=1
    else
        res="IKKE SLUT (sit $sit)"; fejl=1
    fi
    echo "AUTOPLAY BANE $((n+1)): saved $saved/$total over $over seen_exit $seen_exit => $res"
done
exit $fejl

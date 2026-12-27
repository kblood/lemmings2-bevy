#!/bin/sh
# PLAN-C64 kriterie 70: build.sh test spiller alle medfoelgende baner
# selv (indlejret handlingsplan i reu<N>.reu) og melder hvilke der
# blev vundet. Koeres af build.sh test; SKIP_AUTOPLAY=1 springer over.
cd "$(dirname "$0")/.." || exit 1
for n in 0 1 2 3 4 5 6 7 8 9; do
    src="build/reu$n.reu"
    [ -f "$src" ] || { echo "AUTOPLAY: mangler $src"; continue; }
    cp "$src" "/tmp/ap$n.reu"
    rm -f "/tmp/ap$n.png"
    VICE_EXTRA="-reuimagerw -reuimage /tmp/ap$n.reu" \
        VICE_ROMS="${VICE_ROMS:-/tmp/c64roms}" \
        sh test/run.sh build/l2c64-test.prg "/tmp/ap$n.png" 90000000 512 \
        > "/tmp/ap$n.log" 2>&1
    # sb-block ved REU 0x7e100: [0]=4 [1]=saved [2]=total [3]=sit [4]=over
    set -- $(od -An -tu1 -j 516352 -N 5 "/tmp/ap$n.reu")
    saved=$2; total=$3; sit=$4; over=$5
    if [ "$over" -ne 0 ] && [ "$saved" -ne 0 ]; then
        res="VUNDET"
    elif [ "$over" -ne 0 ]; then
        res="SLUT (0 reddet)"
    else
        res="IKKE SLUT (sit $sit)"
    fi
    echo "AUTOPLAY BANE $((n+1)): saved $saved/$total over $over => $res"
done

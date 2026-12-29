#!/bin/sh
# Stammeparitet: alle 110 stammebaner, 800 trin, med tildelinger af alle
# evner. SKILLS, PASSES og BANER (fx "11 12") kan saettes. Kraever L2_DATA og
# VICE_ROMS. Slutkoden er 0, naar alle baner stemmer.
set -eu
cd "$(dirname "$0")"
# alle evner: Classics otte og hver fil i skills/
all=11,12,13,14,15,16,18,33,$(ls ../skills/*.s | sed 's,../skills/\(..\)-.*,\1,' | tr '\n' ',')
skills=${SKILLS:-${all%,}}
baner=${BANER:-$(seq 11 120)}
log=${LOG:-../build/stammer.txt}
mkdir -p ../build
rc=0
python3 paritet.py $baner --passes "${PASSES:-800}" --skills "$skills" > "$log" 2>&1 || rc=$?
[ "$rc" -lt 128 ] || exit "$rc"     # slaaet ihjel udefra: ingen dom
grep -v ': PARITET' "$log" || true
i_alt=$(echo $baner | wc -w)
stemmer=$(grep -c ': PARITET' "$log" || true)
echo "stemmer: $stemmer af $i_alt (hele udskriften: c64/build/stammer.txt)"
[ "$stemmer" -eq "$i_alt" ]

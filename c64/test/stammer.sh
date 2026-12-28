#!/bin/sh
# Stammeparitet: alle 110 stammebaner, 800 trin, med tildelinger af alle
# evner. SKILLS og PASSES kan saettes. Kraever L2_DATA og VICE_ROMS.
set -eu
cd "$(dirname "$0")"
# alle evner: Classics otte og hver fil i skills/
all=11,12,13,14,15,16,18,33,$(ls ../skills/*.s | sed 's,../skills/\(..\)-.*,\1,' | tr '\n' ',')
skills=${SKILLS:-${all%,}}
log=${LOG:-../build/stammer.txt}
mkdir -p ../build
python3 paritet.py $(seq 11 120) --passes "${PASSES:-800}" --skills "$skills" > "$log" 2>&1 || true
grep -v ': PARITET' "$log" || true
echo "stemmer: $(grep -c ': PARITET' "$log") af 110 (hele udskriften: c64/build/stammer.txt)"

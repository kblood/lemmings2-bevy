#!/bin/sh
# Stammeparitet: alle 110 stammebaner, 800 trin, med tildelinger af de flyttede
# evner. SKILLS og PASSES kan saettes. Kraever L2_DATA og VICE_ROMS.
set -eu
cd "$(dirname "$0")"
skills=${SKILLS:-11,12,13,14,15,16,18,33,08,0f,1c,1d,01,0a,04,2b,28,32,31,0e,2d,1a,05,21,1b,10}
log=${LOG:-../build/stammer.txt}
mkdir -p ../build
python3 paritet.py $(seq 11 120) --passes "${PASSES:-800}" --skills "$skills" > "$log" 2>&1 || true
grep -v ': PARITET' "$log" || true
echo "stemmer: $(grep -c ': PARITET' "$log") af 110 (hele udskriften: c64/build/stammer.txt)"

#!/bin/sh
# Paritet med tilfaeldige tildelinger og mus (--seed) paa baner og tal, hvor det
# er set, at de sjaeldne regler kommer i brug: viften paa gynger (14, 55, 95,
# 108, 117), pile og superlem, der prikker ballonen (20, 69), flere skud paa en
# gang (14, 96), krater i staal (18, 58, 89, 108), viften i Classic (1, 5, 7).
# PASSES kan saettes. Kraever L2_DATA og VICE_ROMS.
set -u
cd "$(dirname "$0")"
n=${PASSES:-2500}
bad=0
python3 paritet.py 1 14 18 58 69 89 108 --passes "$n" --seed 1 || bad=1
python3 paritet.py 5 20 55 95 117 --passes "$n" --seed 2 || bad=1
python3 paritet.py 7 14 20 25 69 96 --passes "$n" --seed 3 || bad=1
python3 paritet.py 1 5 47 116 --passes "$n" --mus || bad=1
exit $bad

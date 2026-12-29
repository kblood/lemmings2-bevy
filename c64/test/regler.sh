#!/bin/sh
# Paritet med tilfaeldige tildelinger og mus (--seed) paa baner og tal, hvor det
# er set, at de sjaeldne regler kommer i brug: viften paa gynger (14, 55, 95,
# 108, 117), pile og superlem, der prikker ballonen (20, 69), flere skud paa en
# gang (14, 96), krater i staal (18, 58, 89, 108), viften i Classic (1, 5, 7).
# Linjerne med tal 5-11 er afvigelser, som jagten med nye tal har fundet: stempler
# i samme trin som et plantet billede (93), stangspringerens jordpeger (120), musik
# og vektorer paa $xxFF (56), rebet mod en mus langt oppe (89, 109), katapultens
# skub i eksplosionen (63), spydkasterens snurretop (104), og Classic: vand i
# udgangens raekke (5), gravere ved en blokering (6), eksplosion i vandet (9). 45, 103 og
# 36: klatrernes gamle jordpeger; 83: rebet mod en mus over 511 punkter nede.
# PASSES kan saettes. Kraever L2_DATA og VICE_ROMS.
set -u
cd "$(dirname "$0")"
n=${PASSES:-3000}
bad=0
python3 paritet.py 1 14 18 58 69 89 108 --passes "$n" --seed 1 || bad=1
python3 paritet.py 5 20 55 95 117 --passes "$n" --seed 2 || bad=1
python3 paritet.py 7 14 20 25 69 96 --passes "$n" --seed 3 || bad=1
python3 paritet.py 56 93 120 --passes "$n" --seed 5 || bad=1
python3 paritet.py 89 --passes "$n" --seed 7 || bad=1
python3 paritet.py 63 104 109 --passes "$n" --seed 8 || bad=1
python3 paritet.py 5 6 9 --passes "$n" --seed 9 || bad=1
python3 paritet.py 45 103 --passes "$n" --seed 10 || bad=1
python3 paritet.py 36 83 --passes "$n" --seed 11 || bad=1
python3 paritet.py 1 5 47 116 --passes "$n" --mus || bad=1
exit $bad

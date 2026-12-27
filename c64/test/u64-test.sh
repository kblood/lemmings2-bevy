#!/bin/sh
# PLAN-C64 kriterie 62/63/66: fysisk testsekvens paa C64 Ultimate.
# Kraever c64u-CLI og naabar maskine: set C64U_HOST (network service).
# Koeres naar maskinen kan naas (se c64/ultimate-test.md):
#   C64U_HOST=<host> sh c64/test/u64-test.sh
set -u
HOST="${C64U_HOST:-}"
if [ -z "$HOST" ]; then
    echo "u64-test: set C64U_HOST til maskinens adresse" >&2
    exit 2
fi
C64U="c64u --host $HOST"

echo "== 1. paritet (kriterie 62): koer m1.prg og laes REU 0xB000 =="
cd "$(dirname "$0")/../.." || exit 1
"$HOME/tools/llvm-mos/bin/mos-c64-clang" -Oz -Ic64/asm c64/test/m1.c c64/asm/*.s -o c64/build/m1.prg
$C64U runners run-prg c64/build/m1.prg
sleep 5
$C64U machine read-mem --reu 0xb000 7000 > /tmp/u64-m1.reu
python3 - <<'PY'
from pathlib import Path
d = Path('/tmp/u64-m1.reu').read_bytes()
print('m1-reu modtaget:', len(d), 'byte')
PY

echo "== 2. gameplay + input (kriterie 66) =="
$C64U runners run-prg c64/build/l2c64-test.prg
sleep 3
$C64U machine input tap:joy2:fire
sleep 2
$C64U machine input tap:joy2:right
sleep 1
$C64U machine input tap:joy2:up
sleep 1
$C64U machine input release-all
echo "== 3. lyd (kriterie 68): c64u streams optages manuelt ift. ultimate-test.md =="
echo "u64-test: sekvens sendt; laes skaermtekst/REU hos brugeren eller via read-mem"

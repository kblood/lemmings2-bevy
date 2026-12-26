#!/bin/sh
# Classic 0 paritet for én evne. Kræver L2_DATA, llvm-mos og VICE_ROMS.
set -eu
# Kør med et hex-id uden 0x eller med all for alle otte evner.
skill=${1:-11}
if [ "$skill" = all ]; then
    for id in 11 12 13 14 15 16 18 33; do
        sh "$0" "$id"
    done
    exit 0
fi
passes=1001
case "$skill" in
    11) passes=1000 ;;
    12|13|14|15|16|18|33) ;;
    *) exit 2 ;;
esac
cd "$(dirname "$0")/../.."
mkdir -p c64/build
cargo run -q -p l2-sim --example m1reu -- m3
cd c64
"${MOS:-$HOME/tools/llvm-mos}/bin/mos-c64-clang" -DONLY_SKILL=0x"$skill" -DPASSES="$passes" -Oz -Iasm test/m3.c asm/*.s -o build/m3.prg
test "$(stat -c %s build/m3.prg)" -le 57344
VICE_EXTRA="-reuimage build/m3.reu -reuimagerw" test/run.sh build/m3.prg build/m3.png 200000000
python3 - "$skill" "$passes" <<'PY' > build/m3.txt
import sys
from pathlib import Path
from struct import unpack_from

data = Path('build/m3.reu').read_bytes()
n = int(sys.argv[2])
print(f'level 0 skill 0x{sys.argv[1]}, {n} pass:')
for i in range(n):
    h, active, saved, over = unpack_from('<IBBB', data, 0x7b000 + i * 7)
    print(f'{i:4} {h:08x} {active:2} {saved:2} {("false", "true")[over]}')
PY
diff -u ../crates/l2-sim/golden/passhash-level0-skill${skill}.txt build/m3.txt
echo "M3: 0x$skill $passes/$passes pass"

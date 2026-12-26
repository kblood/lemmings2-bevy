#!/bin/sh
# Classic 0 walk-only parity. Requires L2_DATA, llvm-mos and VICE_ROMS.
set -eu
cd "$(dirname "$0")/../.."
mkdir -p c64/build
cargo run -q -p l2-sim --example m1reu
cd c64
"${MOS:-$HOME/tools/llvm-mos}/bin/mos-c64-clang" -Oz -Iasm test/m1.c asm/*.s -o build/m1.prg
test "$(stat -c %s build/m1.prg)" -le 57344
VICE_EXTRA="-reuimage build/m1.reu -reuimagerw" test/run.sh build/m1.prg build/m1.png 85000000
python3 - <<'PY' > build/m1.txt
from pathlib import Path
from struct import unpack_from

data = Path('build/m1.reu').read_bytes()
print('level 0 walk-only, 1000 pass:')
for i in range(1000):
    h, active, saved, over = unpack_from('<IBBB', data, 0x7b000 + i * 7)
    print(f'{i:4} {h:08x} {active:2} {saved:2} {("false", "true")[over]}')
PY
diff -u ../crates/l2-sim/golden/passhash-level0.txt build/m1.txt
echo "M1: 1000/1000 pass"

#!/bin/sh
# Classic 0 skill 0x11 parity. Requires L2_DATA, llvm-mos and VICE_ROMS.
set -eu
cd "$(dirname "$0")/../.."
mkdir -p c64/build
cargo run -q -p l2-sim --example m1reu -- m3
cd c64
"${MOS:-$HOME/tools/llvm-mos}/bin/mos-c64-clang" -Oz -Iasm test/m3.c asm/*.s -o build/m3.prg
test "$(stat -c %s build/m3.prg)" -le 57344
VICE_EXTRA="-reuimage build/m3.reu -reuimagerw" test/run.sh build/m3.prg build/m3.png 130000000
python3 - <<'PY' > build/m3.txt
from pathlib import Path
from struct import unpack_from

data = Path('build/m3.reu').read_bytes()
print('level 0 skill 0x11, 1000 pass:')
for i in range(1000):
    h, active, saved, over = unpack_from('<IBBB', data, 0x7b000 + i * 7)
    print(f'{i:4} {h:08x} {active:2} {saved:2} {("false", "true")[over]}')
PY
diff -u ../crates/l2-sim/golden/passhash-level0-skill11.txt build/m3.txt
echo "M3: 1000/1000 pass"

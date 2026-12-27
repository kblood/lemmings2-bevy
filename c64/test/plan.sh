#!/bin/sh
set -u
cd "$(dirname "$0")/../.."
mkdir -p c64/build
for n in 0 1 2 3 4 5 6 7 8 9; do
    if [ ! -f "c64/build/plan$n.bin" ]; then
        cargo run -q -p l2-sim --example solve -- "$n" 0
    fi
done
for n in 0 1 2 3 4 5 6 7 8 9; do
    if [ ! -f "crates/l2-sim/golden/passhash-level$n-plan.txt" ]; then
        cargo run -q -p l2-sim --example planhash -- "$n" > "crates/l2-sim/golden/passhash-level$n-plan.txt"
    fi
done
cargo run -q -p l2-sim --example c64-reu
cd c64
"${MOS:-$HOME/tools/llvm-mos}/bin/mos-c64-clang" -DPLAN -DPASSES=1000 -Oz -Iasm test/m3.c asm/*.s -o build/plan.prg
for n in 0 1 2 3 4 5 6 7 8 9; do
    cp "build/reu$n.reu" build/trace.reu
    VICE_EXTRA="-reuimage build/trace.reu -reuimagerw" test/run.sh build/plan.prg build/plan.png 200000000
    python3 - <<'PY' > build/trace.txt
from pathlib import Path
from struct import unpack_from
data = Path('build/trace.reu').read_bytes()
for i in range(1000):
    h, active, saved, over = unpack_from('<IBBB', data, 0x7b000 + i * 7)
    print(f'{i:4} {h:08x} {active:2} {saved:2} {("false", "true")[over]}')
PY
    if diff -u "../crates/l2-sim/golden/passhash-level$n-plan.txt" build/trace.txt > /dev/null; then
        echo "Plan $n 1000/1000 pass"
    else
        echo "Plan $n DIVERGER: se diff herunder"
        diff -u "../crates/l2-sim/golden/passhash-level$n-plan.txt" build/trace.txt | head -8
    fi
done

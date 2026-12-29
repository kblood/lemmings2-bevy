#!/bin/sh
set -eu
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
"${MOS:-$HOME/tools/llvm-mos}/bin/mos-c64-clang" -DPLAN -DPASSES=2400 -Oz -mlto-zp=90 -Iasm test/m3.c asm/*.s -o build/plans.prg
check_plan() {
    n=$1
    cp "build/reu$n.reu" build/trace$n.reu
    VICE_EXTRA="-reuimage build/trace$n.reu -reuimagerw" test/run.sh build/plans.prg "build/plan$n.png" 500000000
    python3 - "build/trace$n.reu" <<'PY' > "build/trace$n.txt"
from pathlib import Path
from struct import unpack_from
import sys
data = Path(sys.argv[1]).read_bytes()
for i in range(2400):
    h, active, saved, over = unpack_from('<IBBB', data, 0x50000 + i * 7)
    print(f'{i:4} {h:08x} {active:2} {saved:2} {("false", "true")[over]}')
PY
    if diff -u "../crates/l2-sim/golden/passhash-level$n-plan.txt" "build/trace$n.txt" > /dev/null; then
        echo "Plan $n 2400/2400 pass"
    else
        echo "Plan $n DIVERGER: se diff herunder"
        diff -u "../crates/l2-sim/golden/passhash-level$n-plan.txt" "build/trace$n.txt" | head -8
        return 1
    fi
}
pids=
for n in 0 1 2 3 4 5 6 7 8 9; do
    check_plan "$n" &
    pids="$pids $!"
done
failed=0
for pid in $pids; do
    wait "$pid" || failed=1
done
exit "$failed"

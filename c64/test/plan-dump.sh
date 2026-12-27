#!/bin/sh
# Sammenlign aktive figurer efter hvert pass. FAST=1 tester autoplay.
set -eu
cd "$(dirname "$0")/../.."
n=${1:-8}
mkdir -p c64/build
if [ ! -f "c64/build/plan$n.bin" ]; then
    cargo run -q -p l2-sim --example solve -- "$n" 0
fi
cargo run -q -p l2-sim --example planhash -- "$n" --dump > c64/build/rust-lems.txt
cargo run -q -p l2-sim --example c64-reu
cd c64
flags=
if [ "${FAST:-0}" = 1 ]; then flags=-DFAST; fi
"${MOS:-$HOME/tools/llvm-mos}/bin/mos-c64-clang" -DPLAN -DDUMP $flags -DPASSES=2400 -Oz -Iasm test/m3.c asm/*.s -o build/dump.prg
cp "build/reu$n.reu" build/dump.reu
truncate -s 4M build/dump.reu
# VICE skal kende størrelsen før indlæsning af billedet.
VICE_EXTRA="-reusize 4096 -reuimage build/dump.reu -reuimagerw" test/run.sh build/dump.prg build/dump.png 500000000 4096
python3 - <<'PY' > build/c64-lems.txt
from pathlib import Path
from struct import unpack_from
data = Path('build/dump.reu').read_bytes()
for i in range(2400):
    for k in range(data[0x50000 + i * 7]):
        addr = 0x80000 + i * 1024 + k * 16
        if not data[addr + 13]:
            print(i, k, *unpack_from('<hh2xhh', data, addr))
PY
diff -u build/rust-lems.txt build/c64-lems.txt

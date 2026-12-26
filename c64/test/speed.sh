#!/bin/sh
# Hastighedsprobe (kriterie 69): 2000 core_pass i taet loekke paa bane 0.
# Loet = 2000 * 78820 cyklusser = 12,5 trin/s pa PAL. Spejl ved 0x7d000:
# [0]=0xBB, [1..2]=pcount, [3]=stoerste active, [4]=saved, [5]=over.
set -eu
cd "$(dirname "$0")/../.."
mkdir -p c64/build
"${MOS:-$HOME/tools/llvm-mos}/bin/mos-c64-clang" -Oz -Ic64/asm c64/test/speed.c c64/asm/*.s -o c64/build/speed.prg
test "$(stat -c %s c64/build/speed.prg)" -le 57344
VICE_EXTRA="-reuimage c64/build/reu0.reu -reuimagerw" sh c64/test/run.sh c64/build/speed.prg c64/build/speed.png 157640000 512
python3 - <<'PY'
from pathlib import Path
d = Path('c64/build/reu0.reu').read_bytes()[0x7d000:0x7d008]
pcount = d[1] | (d[2] << 8)
rate = pcount * 985248 / 157640000
print(f"pcount={pcount} maxact={d[3]} saved={d[4]} over={d[5]}")
print(f"rate={rate:.2f} trin/s (krav: >=12,5)")
if d[0] != 0xBB:
    raise SystemExit("spejl mangler: proeen naede ikke slutten")
if pcount < 2000:
    raise SystemExit("for langsom: pcount < 2000")
if d[3] < 20:
    raise SystemExit("for faa figurer: maxact < 20")
print("SPEED: kriterie 69 hastighed bevis for bane 0")
PY
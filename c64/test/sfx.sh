#!/bin/sh
# Lydtest (kriterie 68): bygger test/sfx.c, optager SID til WAV med
# VICE -soundrecdev wav og kræver fire toppe over 500 i optagelsen.
set -eu
cd "$(dirname "$0")/../.."
mkdir -p c64/build
"${MOS:-$HOME/tools/llvm-mos}/bin/mos-c64-clang" -Oz -mlto-zp=96 -T c64/link.ld \
  -Ic64/asm -Wa,-I"../bevy-retro/c64/run" c64/test/sfx.c c64/sound.s -o c64/build/sfx.prg
rm -f /tmp/sidtest.wav
VICE_EXTRA="-sound -soundrecdev wav -soundrecarg /tmp/sidtest.wav" \
  VICE_ROMS="${VICE_ROMS:-/tmp/c64roms}" sh c64/test/run-snd.sh c64/build/sfx.prg /tmp/sfx.png 20000000 0
python3 - <<'PY'
import wave, array
w = wave.open('/tmp/sidtest.wav', 'rb')
n = w.getnframes(); sr = w.getframerate()
a = array.array('h'); a.frombytes(w.readframes(n))
step = sr // 20
peaks = [round(i / sr, 2) for i in range(0, min(len(a), step * 60), step)
         if max(abs(v) for v in a[i:i + step]) > 500]
# grupper til toppe (50 ms-vinduer)
groups = 0
last = -1.0
for t in peaks:
    if t - last > 0.04:
        groups += 1
    last = t
print(f"SFX: {groups} toppe i optagelsen: {peaks[:12]}")
print('PASS' if groups >= 4 else 'FAIL')
PY

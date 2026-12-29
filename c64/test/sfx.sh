#!/bin/sh
# Lydprøve: irq.s' lydeffekter og musik i VICE, uden at noget kan høres. Hver
# skrivning til SID'en (-sounddev dump) skal passe med tabellerne i irq.s, og en
# optagelse til en fil (-sounddev wav) skal have lyd netop der, hvor der er noget.
set -eu
cd "$(dirname "$0")/.."
mkdir -p build
"${MOS:-$HOME/tools/llvm-mos}/bin/mos-c64-clang" -Oz test/sfx.c irq.s -o build/sfx.prg
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
VICE_EXTRA="-sound -sounddev dump -soundarg $T/sid.txt" sh test/run.sh build/sfx.prg "$T/a.png" 20000000 0
VICE_EXTRA="-sound -sounddev wav -soundarg $T/lyd.wav +warp" sh test/run.sh build/sfx.prg "$T/b.png" 20000000 0
cp "$T/lyd.wav" build/sfx.wav
python3 test/sfx.py "$T/sid.txt" "$T/lyd.wav" irq.s

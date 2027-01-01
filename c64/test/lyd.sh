#!/bin/sh
# Lydeffekterne gennem spillets egen afspiller (irq.s) i VICE, uden vindue og lyd: test/lyd.c
# spiller dem efter hinanden, VICE optager SID'en, og optagelsen sammenlignes med spillets
# egne samples (tone, styrkens forloeb, laengde). Fire VICE ad gangen i almindelig fart (et
# minut): med -warp optager den intet. Kraever L2_DATA, VICE_ROMS, build/music.bin.
#   test/lyd.sh [ekstra VICE-valg]
set -eu
cd "$(dirname "$0")/.."
VICE_ROMS=${VICE_ROMS:?set VICE_ROMS to the folder with the C64 ROMs (kernal-901227-03.bin, basic-901226-01.bin, chargen-901225-01.bin)}
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
python3 - "$tmp/reu" <<'P'
import sys
d = bytearray(0x100000); m = open("build/music.bin", "rb").read(); d[0x80000:0x80000 + len(m)] = m
open(sys.argv[1], "wb").write(d)
P
unset WAYLAND_DISPLAY
for first in 1 17 33 49; do
    "${MOS:-$HOME/tools/llvm-mos}/bin/mos-c64-clang" -Oz -Iasm -DFIRST=$first -T link.ld test/lyd.c irq.s asm/*.s -o "$tmp/$first.prg"
    GDK_BACKEND=x11 timeout 300 xvfb-run -a x64sc -default -sound -sounddev fs -soundarg "$tmp/$first.raw" \
        -sidenginemodel 257 -soundrate 44100 -soundoutput 1 "$@" \
        -kernal "$VICE_ROMS/kernal-901227-03.bin" -basic "$VICE_ROMS/basic-901226-01.bin" \
        -chargen "$VICE_ROMS/chargen-901225-01.bin" -reu -reusize 1024 -reuimage "$tmp/reu" \
        -autostartprgmode 1 -limitcycles 45000000 -autostart "$tmp/$first.prg" >"$tmp/$first.log" 2>&1 &
done
wait
if [ -n "${GEM:-}" ]; then mkdir -p "$GEM"; cp "$tmp"/*.raw "$GEM"; fi
cd musik
cargo run --release -q -- optaget "$tmp"/1.raw "$tmp"/17.raw "$tmp"/33.raw "$tmp"/49.raw

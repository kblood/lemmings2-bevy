#!/bin/sh
# Bygger Lemmings 2 til C64: build/l2c64.prg. ./build.sh test bygger udgaven, der selv spiller alle baner.
# Kræver llvm-mos (MOS=mappen).
set -e
cd "$(dirname "$0")"
MOS=${MOS:-$HOME/tools/llvm-mos}
mkdir -p build
out=build/l2c64.prg
flags=""
if [ "$1" = test ]; then out=build/l2c64-test.prg; flags="-DAUTOTEST"; fi
# "script": joysticket laeses fra en tabel i REU $7F800 (test/play.py)
extra=""
if [ "$1" = script ]; then out=build/l2c64-script.prg; flags="-DSCRIPT"; extra="-Wl,--defsym=__stack_min=0x60"; fi

# M1-skel (PLAN-C64 runde 66): den haandskrevne 6502 walk-core i c64/asm
# kompileres ind; stubs gc'es væk indtil main.c bruger core_init/core_pass.
mkdir -p build/asm
for f in asm/core.s asm/walk.s asm/terrain.s asm/tribe.s asm/flight.s asm/reu.s asm/bob.s; do
    "$MOS/bin/mos-c64-clang" -c "$f" -Iasm -o "build/asm/$(basename "$f" .s).o"
done

# menuerne oversaettes for sig uden LTO, saa link.ld kan lægge dem oven i kernen
"$MOS/bin/mos-c64-clang" -Oz -fno-lto -ffunction-sections -Wall -Wno-char-subscripts $flags -Ibuild -Iasm -c front.c -o build/asm/front.o
# effekterne ligger i deres eget stykke (link.ld: .fxov)
"$MOS/bin/mos-c64-clang" -Oz -fno-lto -fnonreentrant -ffunction-sections -Wall -Wno-char-subscripts $flags -Iasm -c fx.c -o build/asm/fx.o
# indlaeseren har sit eget omraade (link.ld: .loadov)
for f in load; do
    "$MOS/bin/mos-c64-clang" -Oz -fno-lto -ffunction-sections -Wall -Iasm -c $f.c -o build/asm/$f.o
done
for f in unpack kio; do
    "$MOS/bin/mos-c64-clang" -c $f.s -I. -o build/asm/$f.o
done
# udpakkeren til det samlede REU-billede (samlet/): ligger i billedet, ikke i prg'en
"$MOS/bin/mos-c64-clang" -c expand.s -I. -o build/asm/expand.o
"$MOS/bin/ld.lld" --image-base=0x8000 -Ttext=0x8200 -e start --oformat binary -o build/expand.bin build/asm/expand.o
# front_total kaldes ved banestart og skal blive i programmet (link.ld)
"$MOS/bin/llvm-objcopy" --rename-section .text.front_total=LOWCODE --rename-section .text.total_of=LOWCODE build/asm/front.o
"$MOS/bin/mos-c64-clang" $flags -c swap.S -Iasm -o build/asm/swap.o

# (--no-check-sections: indlaeseren og overlayene deler adresser)
# stammernes overlays (build/ovl)
MOS="$MOS" sh ovl.sh

"$MOS/bin/mos-c64-clang" -Oz -mlto-zp=94 -Wall -Wno-char-subscripts $flags -Ibuild -Iasm -Wl,-T,build/ovl/ovl.ld -T link.ld -Wl,--no-check-sections $extra -Wl,-Map="${out%.prg}.map" \
    -o "$out" main.c irq.s kernal.s view.c intro/load.c build/asm/core.o build/asm/walk.o build/asm/terrain.o build/asm/tribe.o build/asm/flight.o build/asm/reu.o build/asm/bob.o $(cat build/ovl/objs) uci.c build/asm/front.o build/asm/fx.o build/asm/load.o build/asm/unpack.o build/asm/kio.o build/asm/swap.o
# overlayene skal passe til netop den prg: i spillet laegges de i banebillederne
# (koer pack.py bagefter), proeveudgaverne faar kun bygningsnummeret
if [ -z "$1" ]; then
    MOS="$MOS" python3 ovl.py "$out" $(ls build/reu[0-9]*.reu 2>/dev/null)
else
    MOS="$MOS" python3 ovl.py "$out"
fi
sz=$(stat -c %s "$out")
echo "$out: $sz byte"
# Budget: PRG kan loedes paa $1001 og holde sig under $F800: 57344 byte
# (PLAN-C64 kriterie 1 og runde 37). Overskrides budgettet, goer bygget fejl.
if [ "$sz" -gt 57344 ]; then
    echo "PRG paa $sz byte overskrider budgettet paa 57344 byte" >&2
    exit 1
fi

# Kriterie 70: test-udgaven spiller alle baner selv og melder sejrene.
if [ "$1" = test ] && [ -z "$SKIP_AUTOPLAY" ]; then
    sh test/autplay.sh
fi
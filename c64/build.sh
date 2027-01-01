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
if [ "$1" = script ]; then out=build/l2c64-script.prg; flags="-DSCRIPT"; fi
# "uci": spillet selv, men med et falsk Command Interface (test/uci-falsk.c, test/robust.py)
# UCI=test/uci-pak.c: pakken og palet-kommandoen efterlignet i VICE (test/egne.py)
uci=${UCI:-uci.c}
load=
if [ "$1" = uci ]; then out=build/l2c64-uci.prg; uci=test/uci-falsk.c; load=-DUDEN_SAMLET; fi

# "tegn": spiller en liste af tildelinger, maaler tegningen og gemmer billederne (test/tegn.py)
if [ "$1" = tegn ]; then out=build/l2c64-tegn.prg; flags="-DTEGN"; fi

# M1-skel (PLAN-C64 runde 66): den haandskrevne 6502 walk-core i c64/asm
# kompileres ind; stubs gc'es væk indtil main.c bruger core_init/core_pass.
mkdir -p build/asm
for f in asm/core.s asm/walk.s asm/terrain.s asm/tribe.s asm/flight.s asm/reu.s asm/bob.s asm/anim.s; do
    "$MOS/bin/mos-c64-clang" -c "$f" -Iasm -o "build/asm/$(basename "$f" .s).o"
done

# banerne med en plan til demoen
python3 demoplan.py

# Uden LTO, saa link.ld kan laegge dem i stykkerne, der skiftes ind (STAMMER.md, "RAM"):
# menuerne (.frontov)
for f in front menu; do
    "$MOS/bin/mos-c64-clang" -Oz -fno-lto -fnonreentrant -ffunction-sections -Wall -Wno-char-subscripts $flags -Ibuild -Iasm -c $f.c -o build/asm/$f.o
done
# stammekortets tegning ligger hos menuerne: link.ld tager *front.o
"$MOS/bin/mos-c64-clang" -c mapfront.s -o build/asm/mapfront.o
# effekterne (.fxov)
"$MOS/bin/mos-c64-clang" -Oz -fno-lto -fnonreentrant -ffunction-sections -Wall -Wno-char-subscripts $flags -Iasm -c fx.c -o build/asm/fx.o
# program- og banestart (.startov)
"$MOS/bin/mos-c64-clang" -Oz -fno-lto -fnonreentrant -ffunction-sections -Wall -Wno-char-subscripts $flags -Iasm -c start.c -o build/asm/start.o
"$MOS/bin/mos-c64-clang" -Oz -fno-lto -fnonreentrant -ffunction-sections -Wall -c intro/load.c -o build/asm/start_intro.o
# beskeden, naar noget er galt (.msgov)
"$MOS/bin/mos-c64-clang" -Oz -fno-lto -fnonreentrant -ffunction-sections -Wall -Iasm -c besked.c -o build/asm/besked.o
# indlaeseren (.loadov, .highov)
for f in load.c $uci; do
    "$MOS/bin/mos-c64-clang" -Oz -fno-lto -fnonreentrant -ffunction-sections -Wall -Iasm $load -c $f -o build/asm/$([ $f = load.c ] && echo load || echo uci).o
done
for f in unpack kio; do
    "$MOS/bin/mos-c64-clang" -c $f.s -I. -o build/asm/$f.o
done
# udpakkeren til det samlede REU-billede (samlet/): ligger i billedet, ikke i prg'en
"$MOS/bin/mos-c64-clang" -c expand.s -I. -o build/asm/expand.o
"$MOS/bin/ld.lld" --image-base=0x8000 -Ttext=0x8200 -e start --oformat binary -o build/expand.bin build/asm/expand.o
# den samme udpakker til prg'ens egne stykker (swap.S, prg.py)
"$MOS/bin/mos-c64-clang" -c unpack.s -I. -Wa,--defsym,BOOTCOPY=1 -o build/asm/unpack_boot.o
"$MOS/bin/llvm-objcopy" --redefine-sym=unpack=boot_unpack --redefine-sym=upk_dst=boot_upk_dst build/asm/unpack_boot.o
"$MOS/bin/mos-c64-clang" $flags -c swap.S -Iasm -o build/asm/swap.o

# (--no-check-sections: indlaeseren og overlayene deler adresser)
# stammernes overlays (build/ovl)
MOS="$MOS" sh ovl.sh

"$MOS/bin/mos-c64-clang" -Oz -mlto-zp=94 -Wall -Wno-char-subscripts $flags -Ibuild -Iasm -Wl,-T,build/ovl/ovl.ld -T link.ld -Wl,--no-check-sections -Wl,-Map="${out%.prg}.map" \
    -o "$out" main.c irq.s view.c pick.c build/asm/core.o build/asm/walk.o build/asm/terrain.o build/asm/tribe.o build/asm/flight.o build/asm/reu.o build/asm/bob.o build/asm/anim.o $(cat build/ovl/objs) build/asm/front.o build/asm/mapfront.o build/asm/menu.o build/asm/fx.o build/asm/start.o build/asm/start_intro.o build/asm/besked.o build/asm/load.o build/asm/uci.o build/asm/unpack.o build/asm/kio.o build/asm/swap.o build/asm/unpack_boot.o
# stykkerne pakkes ind efter programmet
MOS="$MOS" python3 prg.py "$out"
# overlayene skal passe til netop den prg: i spillet laegges de i banebillederne
# (koer pack.py bagefter), proeveudgaverne faar kun bygningsnummeret
if [ -z "$1" ]; then
    MOS="$MOS" python3 ovl.py "$out" $(ls build/reu[0-9]*.reu 2>/dev/null)
else
    MOS="$MOS" python3 ovl.py "$out"
fi
sz=$(stat -c %s "$out")
echo "$out: $sz byte"

# Kriterie 70: test-udgaven spiller alle baner selv og melder sejrene.
if [ "$1" = test ] && [ -z "$SKIP_AUTOPLAY" ]; then
    sh test/autplay.sh
fi
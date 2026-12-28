#!/bin/sh
# Bygger Lemmings 2 til C64: build/l2c64.prg. ./build.sh test bygger udgaven, der selv spiller alle baner.
# Kræver llvm-mos (MOS=mappen), docker med rust-mos og bevy-retro ved siden af dette repo (mus og joystick).
set -e
cd "$(dirname "$0")"
MOS=${MOS:-$HOME/tools/llvm-mos}
RETRO=${BEVY_RETRO:-../../bevy-retro}
IMG=mrkits/rust-mos:13f2838f9-334fc98-8f3a80f8
mkdir -p build
out=build/l2c64.prg
flags=""
if [ "$1" = test ]; then out=build/l2c64-test.prg; flags="-DAUTOTEST"; fi
# "script": joysticket laeses fra en tabel i REU $7F800 (test/play.py)
if [ "$1" = script ]; then out=build/l2c64-script.prg; flags="-DSCRIPT"; fi

# reglerne: Rust til 6502. Kernebibliotekets kilder er hentet af trial/rust6502/run.sh.
if [ ! -f trial/rust6502/build/cargo/fetched ]; then echo "kør først trial/rust6502/run.sh" >&2; exit 1; fi
docker run --rm --network none -u "$(id -u):$(id -g)" -v "$PWD/..:/w" -w /w/c64/rs -e HOME=/tmp \
    -e CARGO_HOME=/w/c64/trial/rust6502/build/cargo -e CARGO_NET_OFFLINE=true "$IMG" sh -ec '
    export PATH=/usr/local/rust-mos/bin:$PATH
    cargo build -q --release --ignore-rust-version --target mos-c64-none -Z build-std=core,alloc -Z build-std-features=panic_immediate_abort \
        --target-dir ../trial/rust6502/build/rust'

# M1-skel (PLAN-C64 runde 66): den haandskrevne 6502 walk-core i c64/asm
# kompileres ind; stubs gc'es væk indtil main.c bruger core_init/core_pass.
mkdir -p build/asm
for f in asm/core.s asm/walk.s asm/terrain.s asm/tribe.s asm/reu.s asm/bob.s; do
    "$MOS/bin/mos-c64-clang" -c "$f" -Iasm -o "build/asm/$(basename "$f" .s).o"
done

# menuerne oversaettes for sig uden LTO, saa link.ld kan lægge dem oven i kernen
"$MOS/bin/mos-c64-clang" -Oz -fno-lto -ffunction-sections -Wall -Wno-char-subscripts $flags -Ibuild -Iasm -c front.c -o build/asm/front.o
# front_total kaldes ved banestart og skal blive i programmet (link.ld)
"$MOS/bin/llvm-objcopy" --rename-section .text.front_total=LOWCODE --rename-section .text.total_of=LOWCODE build/asm/front.o
"$MOS/bin/mos-c64-clang" $flags -c swap.S -Iasm -o build/asm/swap.o

# stammernes overlays (build/ovl)
MOS="$MOS" sh ovl.sh

"$MOS/bin/mos-c64-clang" -Oz -mlto-zp=94 -Wall -Wno-char-subscripts $flags -Ibuild -Iasm -Wl,-T,build/ovl/ovl.ld -T link.ld -Wl,-Map="${out%.prg}.map" \
    -o "$out" main.c irq.s kernal.s view.c build/asm/core.o build/asm/walk.o build/asm/terrain.o build/asm/tribe.o build/asm/reu.o build/asm/bob.o $(cat build/ovl/objs) uci.c build/asm/front.o build/asm/swap.o
# overlayene skal passe til netop den prg: i spillet laegges de i banebillederne
# (koer pack.py bagefter), proeveudgaverne faar kun bygningsnummeret
if [ -z "$1" ]; then
    MOS="$MOS" python3 ovl.py "$out" $(ls build/reu[0-9]*.reu 2>/dev/null) --bin build/l2ovl.bin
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
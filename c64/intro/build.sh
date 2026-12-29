#!/bin/sh
# Bygger introen, slutningen og talismanen: afspillerne ../build/intro-player.bin og award-player.bin
# og (naar L2_DATA er sat) ../build/intro.bin, slut.bin og award.bin samt proevebilleder i
# ../build/intro. Koer den foer pack.py. PRG'en bygges som hidtil med ../build.sh.
#   sh intro/build.sh [intro slut award]    kun dem (standard: alle tre)
set -e
cd "$(dirname "$0")"
MOS=${MOS:-$HOME/tools/llvm-mos}
mkdir -p ../build/intro
for f in player.c award.c ../uci.c; do
    more=
    [ $f = award.c ] && more=-fnonreentrant     # mindre kode; player.c's variabler fylder allerede
    "$MOS/bin/mos-c64-clang" -Oz -fno-lto $more -ffunction-sections -fdata-sections -Wall -c "$f" \
        -o "../build/intro/$(basename "$f" .c).o"
done
for f in player award; do
    "$MOS/bin/mos-c64-clang" -Oz -fno-lto -nostartfiles -Wl,--gc-sections -L "$MOS/mos-platform/common/lib" \
        -L "$MOS/mos-platform/commodore/lib" -T $f.ld -o ../build/intro/$f.elf \
        ../build/intro/$f.o ../build/intro/uci.o
    # de to stykker: de foerste 4096 byte til $9000 (fyldt op), resten til $C800
    "$MOS/bin/llvm-objcopy" -O binary -j .text ../build/intro/$f.elf ../build/intro/low.bin
    "$MOS/bin/llvm-objcopy" -O binary -j .high ../build/intro/$f.elf ../build/intro/high.bin
    truncate -s 4096 ../build/intro/low.bin
    [ $f = player ] && to=intro-player || to=$f-player
    cat ../build/intro/low.bin ../build/intro/high.bin >../build/$to.bin
    "$MOS/bin/llvm-size" -A ../build/intro/$f.elf | grep -E '^\.(text|high|bss)'
done
[ -n "$L2_DATA" ] || exit 0
cargo build --release -q
tool=${CARGO_TARGET_DIR:-target}/release/l2-c64-intro
for f in ${@:-intro slut award}; do
    case $f in
    intro) $tool ../build/intro ../build/intro-player.bin ../build/intro.bin ;;
    slut) $tool slut ../build/intro ../build/intro-player.bin ../build/slut.bin ;;
    award) $tool award ../build/intro ../build/award-player.bin ../build/award.bin ;;
    esac
done

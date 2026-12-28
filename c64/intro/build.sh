#!/bin/sh
# Bygger introen: ../build/intro-player.bin og (naar L2_DATA er sat) ../build/intro.bin samt
# proevebilleder i ../build/intro. Koer den foer pack.py. PRG'en bygges som hidtil med ../build.sh.
set -e
cd "$(dirname "$0")"
MOS=${MOS:-$HOME/tools/llvm-mos}
mkdir -p ../build/intro
for f in player.c ../uci.c; do
    "$MOS/bin/mos-c64-clang" -Oz -fno-lto -ffunction-sections -fdata-sections -Wall -c "$f" \
        -o "../build/intro/$(basename "$f" .c).o"
done
"$MOS/bin/mos-c64-clang" -Oz -fno-lto -nostartfiles -Wl,--gc-sections -L "$MOS/mos-platform/common/lib" \
    -L "$MOS/mos-platform/commodore/lib" -T player.ld -o ../build/intro/player.elf \
    ../build/intro/player.o ../build/intro/uci.o
# de to stykker: de foerste 4096 byte til $9000 (fyldt op), resten til $C800
"$MOS/bin/llvm-objcopy" -O binary -j .text ../build/intro/player.elf ../build/intro/low.bin
"$MOS/bin/llvm-objcopy" -O binary -j .high ../build/intro/player.elf ../build/intro/high.bin
truncate -s 4096 ../build/intro/low.bin
cat ../build/intro/low.bin ../build/intro/high.bin >../build/intro-player.bin
"$MOS/bin/llvm-size" ../build/intro/player.elf
if [ -n "$L2_DATA" ]; then
    cargo run --release -q -- ../build/intro ../build/intro-player.bin ../build/intro.bin
fi

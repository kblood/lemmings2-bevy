#!/bin/sh
# Koerer introen i VICE uden vindue og uden lyd og gemmer skaermbilleder i build/intro/vice.
#   sh intro/test.sh [sekunder ...]     (tid efter start, cirka; standard: hele forloebet)
# Kraever build/l2c64.prg, banebilleder, musik, front.bin og intro.bin. VICE har ikke Command
# Interface, saa kun de faste farver proeves her.
set -e
cd "$(dirname "$0")/.."
ROMS=${VICE_ROMS:?set VICE_ROMS to the folder with the C64 ROMs (kernal-901227-03.bin, basic-901226-01.bin, chargen-901225-01.bin)}
dir=build/intro/vice
mkdir -p $dir
python3 image.py 0 $dir/intro.reu --intro
[ $# -gt 0 ] || set -- 8 15 30 50 70 90 110 130 150 170 190 210
unset WAYLAND_DISPLAY
for s in "$@"; do
    name=$(printf 't%03d' "$s")
    cp $dir/intro.reu $dir/$name.reu
    GDK_BACKEND=x11 timeout 300 xvfb-run -a x64sc -default -warp +sound $VICE_EXTRA \
        -kernal "$ROMS/kernal-901227-03.bin" -basic "$ROMS/basic-901226-01.bin" \
        -chargen "$ROMS/chargen-901225-01.bin" -reu -reusize 16384 -reuimage $dir/$name.reu \
        -autostartprgmode 1 +autostart-delay-random -limitcycles $((s * 985248)) -exitscreenshot $dir/$name.png \
        -autostart build/l2c64.prg >$dir/$name.log 2>&1 &
    while [ "$(jobs -r 2>/dev/null | wc -l)" -ge 6 ]; do sleep 1; done
done
wait
rm -f $dir/*.reu
ls $dir/*.png

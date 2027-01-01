#!/bin/sh
# Kører et .prg i VICE uden vindue og gemmer et skærmbillede.
# VICE_EXTRA=-ntsc giver NTSC. VICE_TIMEOUT=sekunder (900).
#   test/run.sh build/mosefolket-test.prg build/shot.png [cyklusser] [reu-KB|0]
# VICE slutter, når programmet når en tom uendelig løkke (jmp til sig selv, som
# "for (;;) ;" sidst i prøverne), ellers efter det givne antal cyklusser.
# VICE_LOEB_UD=1 kører altid alle cyklusserne.
VICE_ROMS=${VICE_ROMS:?set VICE_ROMS to the folder with the C64 ROMs (kernal-901227-03.bin, basic-901226-01.bin, chargen-901225-01.bin)}
prg=$1; shot=$2; cycles=${3:-30000000}; reu=${4:-512}; drive=${5:-}
if [ -n "$drive" ]; then dr="-8 $drive"; else dr=""; fi
if [ "$reu" = 0 ]; then reuopt="+reu"; else reuopt="-reu -reusize $reu"; fi
rm -f "$shot"
tmp=$(mktemp -d) || exit 1
xpid=
slut() { [ -z "$xpid" ] || kill "$xpid" 2>/dev/null; rm -rf "$tmp"; }
trap slut EXIT
trap 'exit 1' HUP INT TERM
stop=
if [ -z "$VICE_LOEB_UD" ]; then
    python3 - "$prg" > "$tmp/stop" <<'PY'
import sys
d = open(sys.argv[1], "rb").read()
load = d[0] | d[1] << 8
ends = [load + i - 2 for i in range(2, len(d) - 2) if d[i] == 0x4C and d[i + 1] | d[i + 2] << 8 == load + i - 2]
for n, at in enumerate(ends, 1):
    print(f"break exec ${at:04x}\ncommand {n} \"quit\"")
PY
    [ ! -s "$tmp/stop" ] || stop="-moncommands $tmp/stop"
fi
# Xvfb finder selv et ledigt nummer: xvfb-run -a kan ramme det samme to gange,
# naar mange starter paa en gang
Xvfb -displayfd 3 -screen 0 1280x1024x24 -nolisten tcp 3>"$tmp/nr" >/dev/null 2>&1 &
xpid=$!
i=0
while [ ! -s "$tmp/nr" ] && [ $i -lt 300 ] && kill -0 $xpid 2>/dev/null; do sleep 0.1; i=$((i + 1)); done
unset WAYLAND_DISPLAY XAUTHORITY
DISPLAY=:$(cat "$tmp/nr") GDK_BACKEND=x11 timeout "${VICE_TIMEOUT:-900}" x64sc -default -warp +sound \
  $dr -kernal "$VICE_ROMS/kernal-901227-03.bin" -basic "$VICE_ROMS/basic-901226-01.bin" \
  -chargen "$VICE_ROMS/chargen-901225-01.bin" $reuopt $VICE_EXTRA $stop \
  -autostartprgmode 1 -limitcycles "$cycles" -exitscreenshot "$shot" \
  -autostart "$prg" >"${shot%.png}.log" 2>&1
test -f "$shot"

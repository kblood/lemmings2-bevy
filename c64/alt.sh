#!/bin/sh
# Bygger alt til C64 forfra fra spillets egne filer. Kraever Rust, python3, llvm-mos og:
#   L2_DATA=<mappen med spillet> sh c64/alt.sh [mister]
# Resultatet, i c64/build:
#   l2c64.prg      programmet
#   l2levels.pak   alle data i een fil (C64 Ultimate, Ultimate 64, Ultimate-II+)
#   l2data/        de samme data som mange smaa filer (VICE, drev)
#   mister/        kun med "mister": alt i eet REU-billede (MiSTer)
# MOS=mappen med llvm-mos (~/tools/llvm-mos). JOBS=trin paa een gang (4).
#
# Raekkefoelgen (det, der staar paa samme linje, er uafhaengigt af hinanden):
#   1. c64-reu (banerne)     musik     c64-front (menuerne)     intro, slutning og talismaner
#   2. c64-gfx (banernes billeder, i c64-reus filer)
#   3. build.sh (programmet; laegger stammernes kode i banernes filer)
#   4. pack.py               5. samlet (mister)
# Er kun programmet aendret, er 3 og 4 (og 5) nok.
set -e
cd "$(dirname "$0")/.."
[ -n "$L2_DATA" ] && [ -d "$L2_DATA" ] || { echo "saet L2_DATA til mappen med Lemmings 2" >&2; exit 1; }
MOS=${MOS:-$HOME/tools/llvm-mos}
[ -x "$MOS/bin/mos-c64-clang" ] || { echo "llvm-mos mangler: saet MOS til mappen" >&2; exit 1; }
JOBS=${JOBS:-4}
export MOS L2_DATA
log=c64/build/alt
mkdir -p "$log"
rm -f "$log"/*.log
start=$(date +%s)

# trin NAVN KOMMANDO...: skriver til sin egen log, som vises, hvis det gaar galt
trin() {
    navn=$1
    shift
    "$@" >"$log/$navn.log" 2>&1 || { tail -n 30 "$log/$navn.log" >&2; echo "$navn fejlede ($log/$navn.log)" >&2; return 1; }
    echo "$navn faerdig efter $(($(date +%s) - start)) s"
}
vent() { for p in "$@"; do wait "$p" || fejl=1; done; [ -z "$fejl" ] || exit 1; }
fejl=

trin cargo cargo build --release -p l2-sim --examples
trin cargo-front cargo build --release -p l2-app --no-default-features --example c64-front
bin=${CARGO_TARGET_DIR:-target}/release/examples

grafik() {
    trin baner "$bin/c64-reu" 120
    # oevebanerne (120-123) deler oeve.bin og skal laves af den samme
    pids=
    for j in $(seq 0 $((JOBS - 1))); do
        trin "billeder$j" "$bin/c64-gfx" $(seq "$j" "$JOBS" 119) $([ "$j" != 0 ] || seq 120 123) &
        pids="$pids $!"
    done
    for p in $pids; do wait "$p" || return 1; done
}
musik() { cd c64/musik && cargo run --release -- reu; }
intro() { cd c64 && sh intro/build.sh; }
grafik & a=$!
trin musik musik & b=$!
trin menuer "$bin/c64-front" & c=$!
trin intro intro & d=$!
vent $a $b $c $d

trin program sh c64/build.sh
tail -n 2 "$log/program.log"
trin pakke python3 c64/pack.py
if [ "$1" = mister ]; then
    mister() { cd c64/samlet && cargo run --release; }
    trin mister mister
fi

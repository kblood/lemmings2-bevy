#!/bin/sh
# Bygger l2c64.d71 med alle RLE chunk-filer (gen-rle.py) + spil-PRG.
# Bruges med VICE: -attach l2c64.d71,8 (PRG autostart via test/run.sh).
set -eu
cd "$(dirname "$0")/.."
python3 c64/gen-rle.py 0 10
img=c64/build/l2c64.d71
rm -f "$img"
c1541 -format l2c64,00 d71 "$img" > /dev/null
for f in c64/build/rle/R*.prg; do
  n=$(basename "$f" .prg)
  c1541 -attach "$img" -write "$f" "$n" > /dev/null || { echo "fejl: $n"; exit 1; }
done
c1541 -attach "$img" -write c64/build/l2c64-test.prg L2C64 > /dev/null
echo "bygget $img ($(stat -c %s "$img") byte)"

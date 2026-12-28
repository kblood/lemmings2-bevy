#!/usr/bin/env python3
"""Passer et billede til C64'ens multicolour? Brug: tjek-kunst.py billede.png palette.txt
Billedet er 320x200 med punkterne to og to ens (160x200 brede punkter). palette.txt er
16 farver RRGGBB. Skriver hver celle, der bryder reglerne; slutter med 1, hvis der er fejl."""
import collections, sys
from PIL import Image

img = Image.open(sys.argv[1]).convert("RGB")
palette = [tuple(bytes.fromhex(c)) for c in open(sys.argv[2]).read().split()]
if img.size != (320, 200) or len(palette) != 16:
    sys.exit(f"billedet skal vaere 320x200 (er {img.size}) og paletten 16 farver (er {len(palette)})")
px = img.load()
wrong = []
for y in range(200):
    for x in range(0, 320, 2):
        if px[x, y] != px[x + 1, y]:
            wrong.append(f"punkt {x},{y}: de to halvdele af det brede punkt er ikke ens")
        for p in (px[x, y], px[x + 1, y]):
            if p not in palette:
                wrong.append(f"punkt {x},{y}: farven {bytes(p).hex()} er ikke i paletten")
cells = [{px[cx * 8 + i, cy * 8 + j] for i in range(8) for j in range(8)} for cy in range(25) for cx in range(40)]
# baggrunden er faelles for hele billedet: den, der giver faerrest celler med for mange farver
bg = min(palette, key=lambda b: sum(len(c - {b}) > 3 for c in cells))
for n, c in enumerate(cells):
    if len(c - {bg}) > 3:
        wrong.append(f"celle {n % 40},{n // 40}: {len(c - {bg})} farver foruden baggrunden (hoejst 3)")
print(f"baggrund {bytes(bg).hex()}; {len(wrong)} fejl")
print("\n".join(wrong[:60]))
sys.exit(1 if wrong else 0)

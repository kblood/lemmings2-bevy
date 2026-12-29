#!/usr/bin/env python3
"""Sammenligner rammerne fra ramme.py med de billeder, der ligger i introens data.

  L2_INTRO_DUMP=1 sh intro/build.sh; ...ramme.py...; tjek.py RAMMER build/intro/fast.dump
  slutningen: scene.py UD --guld --kun slut; tjek.py UD build/intro/slut-fast.dump 'slut-*'

En ramme skal vaere magen til eet billede i data. Ellers skrives rammen, hvor mange punkter og
hvilke linjer og tegnkolonner der afviger fra det naermeste."""
import pathlib
import struct
import sys

from PIL import Image

frames, dump = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]).read_bytes()
SIZE = 4 + 48 + 64000
pictures = [dump[i + 52:i + SIZE] for i in range(0, len(dump), SIZE)]
files = sorted(frames.glob((sys.argv[3] if len(sys.argv) > 3 else "*") + ".png"))
# skaermens sted i skaermbilledet (384 x 272 for PAL, 384 x 247 for NTSC)
X, Y = 32, 35 if files and Image.open(files[0]).height == 272 else 23


def load(path):
    return Image.open(path).convert("RGB").crop((X, Y, X + 320, Y + 200)).tobytes()


# VICE's RGB til farvenummer: laeres af de rammer, der svarer til et billede i forvejen
table = {}


def learn(raw, pic):
    pairs = set(zip((raw[i:i + 3] for i in range(0, len(raw), 3)), pic))
    colours = [c for c, _ in pairs]
    if len(set(colours)) == len(colours):   # entydig: hver RGB hoerer til eet nummer
        if all(table.get(c, n) == n for c, n in pairs):
            new = {n for _, n in pairs}
            if len(new) == len(pairs):
                table.update(pairs)
                return True
    return False


raws = [load(f) for f in files]
step = max(1, len(raws) // 200)
# kun billeder med lige saa mange punkter af hver farve kan vaere det samme
like = {}
for pic in pictures:
    like.setdefault(tuple(sorted(filter(None, map(pic.count, range(16))))), []).append(pic)
for raw in raws[::step]:
    counts = tuple(sorted(n for n, _ in Image.frombytes("RGB", (320, 200), raw).getcolors(256)))
    if len(counts) < 3:
        continue
    for pic in like.get(counts, []):
        if learn(raw, pic):
            break
    if len(table) == 16:
        break
exact = {}
for k, p in enumerate(pictures):
    exact.setdefault(p, []).append(k)


def diff(k, got):
    """Antal punkter, der afviger (regnet paa hele tallet: hurtigt uden numpy)."""
    x = int.from_bytes(pictures[k], "big") ^ int.from_bytes(got, "big")
    x = x.to_bytes(64000, "big")
    return 64000 - x.count(0)


def numbers(raw):
    return bytes(table.get(raw[i:i + 3], 255) for i in range(0, len(raw), 3))


def rare(raw, got):
    """En farve, der ikke var med i de foerste proever: laeres, naar den staar, hvor eet nummer skal."""
    best = min(range(len(pictures)), key=lambda k: diff(k, got))
    for c in {raw[3 * i:3 * i + 3] for i in range(64000) if got[i] == 255}:
        n = {pictures[best][i] for i in range(64000) if got[i] == 255 and raw[3 * i:3 * i + 3] == c}
        if len(n) == 1 and not n & set(table.values()):
            table[c] = n.pop()
    return numbers(raw)


bad, at, worst = 0, 0, {"1-8": 0, "9-320": 0, "over 320": 0}
started, skipped = False, 0
for f, raw in zip(files, raws):
    got = numbers(raw)
    if 255 in got:
        got = rare(raw, got)
    # brudpunktets adresse rammes ogsaa, foer introen er hentet: dét taeller ikke
    started = started or got in exact and len(set(got)) > 2
    if not started:
        skipped += 1
        continue
    if got in exact:
        at = min(exact[got], key=lambda k: abs(k - at))
        continue
    # det naermeste billede: omkring det seneste, og ellers i hele filen
    near = range(max(0, at - 4), min(len(pictures), at + 12))
    best = min(near, key=lambda k: diff(k, got))
    if diff(best, got) > 2000:
        best = min(range(len(pictures)), key=lambda k: diff(k, got))
    at = best
    where = [i for i, (a, b) in enumerate(zip(pictures[best], got)) if a != b]
    lines = sorted({i // 320 for i in where})
    cols = sorted({i % 320 // 8 for i in where})
    bad += 1
    worst["1-8" if len(where) <= 8 else "9-320" if len(where) <= 320 else "over 320"] += 1
    print(f"{f.stem}: {len(where)} punkter fra billede {best}; linjer {lines[0]}-{lines[-1]} ({len(lines)}), "
          f"kolonner {cols[0]}-{cols[-1]}")
print(f"{len(files)} rammer ({skipped} foer introen): {len(files) - skipped - bad} rigtige, {bad} afvigende {worst} (farver kendt: {len(table)})")

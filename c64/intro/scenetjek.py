#!/usr/bin/env python3
"""Kontrollerer talismanens rammer fra scene.py mod dataene: build/award.bin saettes sammen her, som
src/award.rs beskriver det, og hver ramme skal vaere magen til et af de billeder, scenen bestaar af,
og de skal komme i raekkefoelge.

  scenetjek.py RAMMER [--stamme N] [--guld | --metal N] [--stammer N,N..] [--besked] [--ntsc]"""
import argparse
import pathlib
import sys

from PIL import Image

ap = argparse.ArgumentParser()
ap.add_argument("rammer")
ap.add_argument("--stamme", type=int, default=11)
ap.add_argument("--guld", action="store_true")
ap.add_argument("--metal", type=int)
ap.add_argument("--stammer")
ap.add_argument("--besked", action="store_true")
ap.add_argument("--ntsc", action="store_true")
args = ap.parse_args()
build = pathlib.Path(__file__).resolve().parent.parent / "build"
data = (build / "award.bin").read_bytes()[0x10000:]


def u24(at):
    return int.from_bytes(data[at:at + 3], "little")


def numbers(screen, high=False):
    """10000 byte (bitmap, skaerm, farve) -> et farvenummer pr. punkt."""
    out = bytearray(64000)
    for cell in range(1000):
        at = cell // 40 * 2560 + cell % 40 * 8
        two, col = screen[8000 + cell], screen[9000 + cell] & 15
        for y in range(8):
            b = screen[cell * 8 + y]
            if high:
                row = bytes((two >> 4 if b >> 7 - x & 1 else two & 15) for x in range(8))
            else:
                four = (0, two >> 4, two & 15, col)
                row = bytes(four[b >> 6 - (x & 6) & 3] for x in range(8))
            out[at + y * 320:at + y * 320 + 8] = row
    return out


base = data[u24(48):u24(48) + 10000]
want = []       # (navn, punkter)
if args.besked:
    want.append(("beskeden", bytes(numbers(data[u24(51):u24(51) + 10000], True))))
else:
    tribes = [int(t) for t in args.stammer.split(",")] if args.stammer else range(12)
    medal = {t: 3 if args.guld else args.metal or t % 3 + 1 for t in tribes}
    screen, state = bytearray(base), [0] * 12
    want.append(("grunden", bytes(numbers(screen))))

    def put(j, s):
        p = 64 + j * 16
        for c in range(u24(p + 2), u24(p + 2) + data[p + 1] * 8, 8):
            cell = data[c] | data[c + 1] << 8
            mix = sum(state[data[c + 6 + k]] << 2 * k for k in range(data[c + 5]))
            t = u24(c + 2) + (mix * 16 + s) * 10
            screen[cell * 8:cell * 8 + 8] = data[t:t + 8]
            screen[8000 + cell], screen[9000 + cell] = data[t + 8], data[t + 9]

    last = None
    for j in range(12):
        t = data[64 + j * 16]
        if t == args.stamme:
            last = j
        elif t in medal:
            m = medal[t]
            for f in range(4):
                put(j, 4 + (m - 1) * 4 + f)
                want.append((f"stykke {j} toning {f}", bytes(numbers(screen))))
            put(j, m)
            state[j] = m
            want.append((f"stykke {j}", bytes(numbers(screen))))
    p, m = 64 + last * 16, medal[args.stamme]
    under, sprites, path = numbers(screen), u24(p + 5) + (m - 1) * 1024, u24(p + 8)
    count = data[sprites]
    for d in range(81):
        pic = bytearray(under)
        # sprite 0 ligger oeverst; to om samme maskinsprite rammer aldrig samme linje
        for k in sorted(range(count), key=lambda k: -(k & 7)):
            y, x, high = data[path + (d * count + k) * 3:][:3]
            if not y:
                continue
            for i in range(252):
                bits = data[sprites + 64 + k * 64 + i // 12 * 3 + i % 12 // 4] >> 6 - i % 4 * 2 & 3
                px, py = (x | high << 8) - 24 + i % 12 * 2, y - 50 + i // 12
                if bits and 0 <= py < 200:
                    for q in (px, px + 1):
                        if 0 <= q < 320:
                            pic[py * 320 + q] = data[sprites + bits]
        want.append((f"flyver {d}", bytes(pic)))
    put(last, m)
    want.append(("faerdig", bytes(numbers(screen))))

files = sorted(pathlib.Path(args.rammer).glob(("besked" if args.besked else "award") + "-*.png"))
raws = []
for f in files:
    im = Image.open(f).convert("RGB")
    # skaermens sted i skaermbilledet: PAL 384 x 272, NTSC 384 x 247
    x, y = (32, 35) if im.height == 272 else (32, 23)
    im = im.crop((x, y, x + 320, y + 200))
    raws.append((im.tobytes(), f.stem, im))
# farverne laeres af det sidste billede og siden af alt, der kun kan vaere eet nummer
table = {}


def learn(raw, pic):
    new = {}
    for i in range(0, 64000):
        c = raw[3 * i:3 * i + 3]
        if new.setdefault(c, pic[i]) != pic[i] or table.get(c, pic[i]) != pic[i]:
            return False
    table.update(new)
    return True


at, bad, seen, black = 0, 0, set(), 0
if not learn(raws[-1][0], want[-1][1]):
    sys.exit("det sidste billede er ikke det faerdige")
for raw, name, im in raws:
    colours = im.getcolors(256)
    if len(colours) == 1 and not at:
        black += 1
        continue
    # det naeste i raekken (eller det samme) skal passe
    for k in range(at, len(want)):
        if learn(raw, want[k][1]):
            seen.add(k)
            at = k
            break
    else:
        bad += 1
        got = [table.get(raw[3 * i:3 * i + 3], 255) for i in range(64000)]
        k = min(range(max(0, at - 1), min(len(want), at + 3)), key=lambda k: sum(a != b for a, b in zip(got, want[k][1])))
        where = [i for i in range(64000) if got[i] != want[k][1][i]]
        print(f"{name}: {len(where)} punkter fra {want[k][0]}; linjer {where[0] // 320}-{where[-1] // 320}")
print(f"{len(raws)} rammer ({black} sorte foerst): {len(raws) - black - bad} rigtige, {bad} afvigende; "
      f"{len(seen)} af {len(want)} billeder set")
sys.exit(bad > 0)

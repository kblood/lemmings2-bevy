#!/usr/bin/env python3
"""Laver C64-tegninger af Lemmings-figurene: `python3 gen.py ART.TXT build/assets.h`,
hvor ART.TXT er output fra `cargo run -p l2-data --example c64-art`. Hver pixel er et
farvenummer (Amiga) eller 255 (gennemsigtigt); fire pixeler pr. byte, to bit pr. pixel,
som mosefolket's assets.h. Rækker fyldes op til et heltal bytes med 0-bit til højre.

Farverne reduceres til C64's multicolour-tilstand: pr. skærm er der fire farver —
$D021 (baggrund, sort) plus tre: værdi 01 og 10 henter farven i hhv. øvre og nedre
nibble i screen-RAM-byte'en (C64_SCREEN), værdi 11 i farve-RAM'en (C64_THIRD). De tre
velges her med OKLab (bevy-retro/c64/picture/src/colours.rs) så det vejede antal pixel
bliver mindst muligt væk fra figurens egne farver."""
import itertools
import math
import pathlib
import sys

# C64's 16 farver: Colodore (timmermann, målt fra chippen) og VICE, i gennemsnit i OKLab —
# de to lister og blandingen er fra bevy-retro/c64/picture/src/colours.rs.
COLOURS = [0x000000, 0xFFFFFF, 0x813338, 0x75CEC8, 0x8E3C97, 0x56AC4D, 0x2E2C9B,
           0xEDF171, 0x8E5029, 0x553800, 0xC46C71, 0x4A4A4A, 0x7B7B7B, 0xA9FF9F,
           0x706DEB, 0xB2B2B2]
VICE = [0x000000, 0xFFFFFF, 0xAF3C58, 0x7EF3D6, 0xAA40F5, 0x62D532, 0x2C3DEC,
        0xFFFF46, 0xB7631E, 0x775300, 0xEE7B95, 0x626262, 0x949494, 0xB7FF86,
        0x7385FF, 0xCDCDCD]
NAMES = ["sort", "hvid", "rød", "cyan", "lilla", "grøn", "blå", "gul", "orange",
         "brun", "lyserød", "mørkegrå", "grå", "lysegrøn", "lyseblå", "lysegrå"]


def lab(rgb):
    """OKLab af (r, g, b) 0-255, som bevy-retro's lab()."""
    def lin(c):
        c /= 255.0
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4
    r, g, b = (lin(c) for c in rgb)
    l = 0.41222146 * r + 0.53633255 * g + 0.051445995 * b
    m = 0.2119035 * r + 0.6806995 * g + 0.10739696 * b
    s = 0.08830246 * r + 0.28171885 * g + 0.6299787 * b
    l, m, s = (math.copysign(abs(v) ** (1 / 3), v) for v in (l, m, s))
    return (0.21045426 * l + 0.7936178 * m - 0.004072047 * s,
            1.9779985 * l - 2.4285922 * m + 0.4505937 * s,
            0.025904037 * l + 0.78277177 * m - 0.80867577 * s)


def far(a, b):
    return sum((x - y) ** 2 for x, y in zip(a, b))


def parts(rgb):
    return [(rgb >> 16) & 255, (rgb >> 8) & 255, rgb & 255]


# De 16 i Lab: gennemsnit af Colodore og VICE, som bevy-retro's palette().
C64 = [tuple((x + y) / 2 for x, y in zip(lab(parts(c)), lab(parts(v))))
       for c, v in zip(COLOURS, VICE)]


def read_art(path):
    """(pal, [(anim_id, [(w, h, [[v, ...], ...]), ...]), ...]): pal er #PAL-linjerne."""
    pal, anims = [], []
    cur = None
    frame = None
    for line in pathlib.Path(path).read_text().splitlines():
        if line.startswith("#PAL"):
            pal.append(tuple(int(v) for v in line.split()[1:4]))
        elif line.startswith("# "):
            _, aid, idx, wh = line.split()
            w, h = (int(v) for v in wh.split("x"))
            if cur is None or cur[0] != int(aid):
                cur = (int(aid), [])
                anims.append(cur)
            frame = (int(idx), w, h, [])
            cur[1].append(frame)
        elif frame is not None:
            vals = [int(v, 16) for v in line.split()]
            assert len(vals) == frame[1], (frame[0], len(vals), frame[1])
            frame[3].append(vals)
    assert len(pal) == 16, len(pal)
    return pal, anims


def reduce3(pal, anims):
    """Tre af C64's 16 farver (uden sort, som er $D021) der bedst dækker figurens
    farver, vejet med hvor mange pixel hver farve har; OKLab-kvadratafstand.
    Returnerer (palet, screen, third), hvor palet[amiga] er 1/2/3 = værdi 01/10/11."""
    count = {}
    for _, frames in anims:
        for _, _, _, px in frames:
            for row in px:
                for v in row:
                    if v != 255:
                        count[v] = count.get(v, 0) + 1
    alab = {v: lab(pal[v]) for v in count}
    best, cost_best = None, None
    for combo in itertools.combinations(range(1, 16), 3):
        cost = sum(n * min(far(l, C64[c]) for c in combo) for v, n in count.items()
                   for l in (alab[v],))
        if cost_best is None or cost < cost_best:
            best, cost_best = combo, cost
    slots = best                       # C64-numre for værdi 1, 2 og 3
    palet = [0] * 8
    for v in range(1, 8):
        l = lab(pal[v])
        palet[v] = 1 + min(range(3), key=lambda t: far(l, C64[slots[t]]))
    screen = (slots[0] << 4) | slots[1]
    third = slots[2]
    return palet, screen, third, count, best


def pack(frames, palet):
    """Hver tegning som rækker af bytes: fire pixel pr. byte, skiftende 2 bit."""
    out = []
    for _, w, h, px in frames:
        rows = []
        for y in range(h):
            row = bytearray((w + 3) // 4)
            for x in range(w):
                v = px[y][x]
                v = 0 if v == 255 else palet[v]   # gennemsigtigt bliver farve 0 (baggrunden)
                row[x // 4] = (row[x // 4] << 2) | v
            rows.append(bytes(row))
        out.append((w, h, rows))
    return out


def main():
    src, dst = sys.argv[1], sys.argv[2]
    pal, anims = read_art(src)
    palet, screen, third, count, slots = reduce3(pal, anims)
    print("valgt:", " / ".join(f"{slots[i]}:{NAMES[slots[i]]}" for i in range(3)),
          f"-> screen 0x{screen:02X}, third 0x{third:02X}")
    for v in sorted(count):
        print(f"  amiga {v} {pal[v]} ({count[v]} pixel) -> værdi {palet[v]}")
    out = [f"/* Lavet af c64/gen.py. Fire pixel pr. byte, to bit pr. pixel; 255 er 0. */",
           f"/* Multicolour: 01 = øvre nibble i screen, 10 = nedre, 11 = farve-RAM. */",
           f"#define C64_SCREEN 0x{screen:02X}",
           f"#define C64_THIRD 0x{third:02X}"]
    names = [(a, len(f)) for a, f in anims]
    out.append("typedef struct { unsigned char w, h; const unsigned char *rows; } Picture;")
    out.append("typedef struct { unsigned char n; const Picture *const *frames; } Anim;")
    decls, pics, tables, structs = [], [], [], []
    for aid, frames in anims:
        packed = pack(frames, palet)
        for i, (w, h, rows) in enumerate(packed):
            data = b"".join(rows)
            var = f"art_{aid}_{i}"
            decls.append(f"static const unsigned char {var}[] = {{{','.join(str(b) for b in data)}}};")
            pics.append(f"static const Picture P_{aid}_{i} = {{ {w}, {h}, {var} }};")
        ptrs = ", ".join(f"&P_{aid}_{i}" for i in range(len(packed)))
        tables.append(f"static const Picture *const F_{aid}[] = {{ {ptrs} }};")
        structs.append(f"static const Anim A_{aid} = {{ {len(packed)}, F_{aid} }};")
    out = decls + out + pics + tables + structs
    out.append(f"#define ANIM_IDS {{ {', '.join(str(a) for a, _ in anims)} }}")
    pathlib.Path(dst).write_text("\n".join(out) + "\n")
    print(f"{dst}: {len(names)} animationer, {sum(n for _, n in names)} tegninger")


if __name__ == "__main__":
    main()
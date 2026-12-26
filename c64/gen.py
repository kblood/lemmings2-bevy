#!/usr/bin/env python3
"""Laver C64-tegninger af Lemmings-figurene: `python3 gen.py ART.TXT build/assets.h`,
hvor ART.TXT er output fra `cargo run -p l2-data --example c64-art`. Hver pixel er et
farvenummer 0-7 (Amiga) eller 255 (gennemsigtigt); fire pixeler pr. byte, to bit pr. pixel,
som mosefolket's assets.h. Rækker fyldes op til et heltal bytes med 0-bit til højre."""
import pathlib
import sys


def read_art(path):
    """[(anim_id, [(w, h, [[v, ...], ...]), ...]), ...]"""
    anims = []
    cur = None
    frame = None
    for line in pathlib.Path(path).read_text().splitlines():
        if line.startswith("# "):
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
    return anims


# Amiga 1-7 -> 2 bit pr. pixel (0 er gennemsigtig/baggrund). Skiftes naar den
# 16-farvers reduction med bevy-retro/c64/picture er paaplads.
PALET = [0, 1, 2, 3, 1, 2, 3, 3]


def pack(frames):
    """Hver tegning som rækker af bytes: fire pixel pr. byte, skiftende 2 bit."""
    out = []
    for _, w, h, px in frames:
        rows = []
        for y in range(h):
            row = bytearray((w + 3) // 4)
            for x in range(w):
                v = px[y][x]
                v = 0 if v == 255 else PALET[v]   # gennemsigtigt bliver farve 0 (baggrunden)
                row[x // 4] = (row[x // 4] << 2) | v
            rows.append(bytes(row))
        out.append((w, h, rows))
    return out


def main():
    src, dst = sys.argv[1], sys.argv[2]
    anims = read_art(src)
    out = ["/* Lavet af c64/gen.py. Fire pixel pr. byte, to bit pr. pixel; 255 er 0. */"]
    out.append("typedef struct { unsigned char w, h; const unsigned char *rows; } Picture;")
    names = [(a, len(f)) for a, f in anims]
    out.append("typedef struct { unsigned char n; const Picture *const *frames; } Anim;")
    decls, pics, tables, structs = [], [], [], []
    for aid, frames in anims:
        packed = pack(frames)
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
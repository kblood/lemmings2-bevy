#!/usr/bin/env python3
"""Demoens planer (../demo/<1-120>.plan, formatet staar i ../demo/README.md) i den form,
main.c laeser fra banens billede i REU'en:

    $7F100  u16 trinnet, demoen slutter i; u16 antal
    $7F104  raekker a 4 byte: u16 trin, u8 lemming, u8 evnens plads blandt banens otte
            (hoejst 60), og til sidst een med trin $FFFF og den sidste lemming og plads

    python3 demoplan.py      skriver build/demo.h: et bit for hver bane, der har en plan (front.c)

pack.py laegger planen i banens fil med bytes_of."""
import pathlib
import sys

here = pathlib.Path(__file__).resolve().parent
PLANS = here.parent / "demo"
AT, SIZE, ROWS = 0x7F100, 256, 60
SKILLS = 0x7F006                # banens otte evner (c64-reu.rs)
COUNTS = 0x30014                # og antallene i panelets hoved (view.h: view_head)


def read(level):
    """(sluttrin, [(trin, evne, lemming)]) for bane 0-119; None uden plan."""
    path = PLANS / f"{level + 1}.plan"
    if level >= 120 or not path.exists():
        return None
    end, rows = None, []
    for line in path.read_text().splitlines():
        w = line.split()
        if w[:1] == ["#slut"]:
            end = int(w[1])
        elif w and not w[0].startswith("#"):
            rows.append((int(w[0]), int(w[1], 16), int(w[2])))
    # to i samme trin: c64'en og pc'en giver een pr. trin
    if not end or not rows or len(rows) > ROWS or any(a[0] >= b[0] for a, b in zip(rows, rows[1:])) \
            or rows[-1][0] >= end or end >= 0xFFFF or any(r[2] >= 60 for r in rows):
        sys.exit(f"{path}: skal have #slut og 1-{ROWS} linjer i stigende trin foer det, lemming 0-59")
    return end, rows


def bytes_of(level, image):
    """Planen til banens billede; nuller uden plan."""
    plan = read(level)
    if not plan:
        return bytes(SIZE)
    skills = image[SKILLS:SKILLS + 8]
    used = [0] * 8
    out = plan[0].to_bytes(2, "little") + len(plan[1]).to_bytes(2, "little")
    for at, skill, lemming in plan[1]:
        if skill not in skills:
            sys.exit(f"demo/{level + 1}.plan: banen har ikke evnen {skill:02x}")
        used[skills.index(skill)] += 1
        out += at.to_bytes(2, "little") + bytes([lemming, skills.index(skill)])
    if any(u > n for u, n in zip(used, image[COUNTS:COUNTS + 8])):
        sys.exit(f"demo/{level + 1}.plan: bruger flere af en evne, end banen har")
    return (out + b"\xff\xff" + out[-2:]).ljust(SIZE, b"\0")


if __name__ == "__main__":
    bits = [sum(bool(read(i * 8 + k)) << k for k in range(8)) for i in range(15)]
    (here / "build/demo.h").write_text("/* demoplan.py: baner med en plan i demo/ */\n"
                                       f"static const unsigned char has_demo[15] = {{ {', '.join(map(str, bits))} }};\n")

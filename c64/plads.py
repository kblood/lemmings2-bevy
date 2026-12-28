#!/usr/bin/env python3
"""Plads i hver banes overlay: det byggede nu plus anslag (anslag.txt) for de
evner, der ikke er flyttet. Koer ovl.sh foerst. "python3 plads.py" viser alle
stammebaner, "--kort" kun de ti strammeste og tallet pr. stamme."""
import sys

import ovl

# de tre omraader, hver med 1 byte fyld
TOTAL = sum(size - 1 for _, _, size in ovl.REGIONS)


def main():
    libs, skills, reserve = {}, {}, []
    for line in (ovl.C64 / "anslag.txt").read_text().splitlines():
        w = line.split("#")[0].split()
        if not w:
            continue
        if w[0] == "lib":
            libs[w[1]] = int(w[2])
        elif w[0] == "reserve":
            reserve.append((int(w[1]), {int(a) for a in w[2].split(",")}))
        else:
            skills[int(w[0], 16)] = (w[1], int(w[2]), w[3:])
    used, built = {}, {}
    for line in (ovl.OVL / "map").read_text().splitlines():
        _, _, _, size, levels = line.split()
        for n in levels.split(","):
            used[int(n)] = int(size)
    have = ovl.skill_files()
    rows = []
    for level, tribe, wanted, arts in ovl.level_skills():
        if level not in used:
            continue
        built = ovl.level_files(tribe, wanted, arts, have)
        missing = [skills[s] for s in sorted(set(wanted)) if s in skills and s not in have]
        need = {lib for _, _, ls in missing for lib in ls if f"lib/{lib}" not in built}
        more = sum(size for _, size, _ in missing) + sum(libs[lib] for lib in need)
        more += sum(size for size, kinds in reserve if arts & kinds)
        rest = TOTAL - used[level] - more
        rows.append((level, tribe, used[level], more, rest, " ".join(n for n, _, _ in missing)))
    print(f"plads pr. overlay {TOTAL} byte")
    print("bane  stamme      nu  anslag tilbage  mangler")
    show = sorted(rows, key=lambda r: r[4])[:10] if "--kort" in sys.argv else rows
    for level, tribe, now, more, rest, names in show:
        print(f"{level:4}  {tribe:9} {now:5} {more:6} {rest:6}   {names}")
    print("mindste rest pr. stamme: " + ", ".join(f"{t} {min(r[4] for r in rows if r[1] == t)}" for t in ovl.TRIBES[1:]))
    print(f"baner: {len(rows)}, over graensen: {sum(r[4] < 0 for r in rows)}, mindste rest {min(r[4] for r in rows)}")


main()

#!/usr/bin/env python3
"""Samler build/reu0..119.reu til build/l2levels.pak til SD/USB.

Bane n ligger paa n * 512 KB, og spillet henter den direkte ind i REU'en
(uci.c). Loesningsplanen (0x7f100) og autoplay-flaget (0x7f040) nulstilles,
saa spilleren selv spiller banen.
Foerst: cargo run -p l2-sim --example c64-reu -- 120
      cargo run --release -p l2-sim --example c64-gfx
      cargo run --release -p l2-app --no-default-features --example c64-front
"""
import pathlib
import sys

build = pathlib.Path(__file__).resolve().parent / "build"
LEVELS, SIZE, MUSIC = 120, 512 * 1024, 256 * 1024
TUNES_PAK, TUNES = 0x4840000, 12 * 0x18000   # main.c
out = build / "l2levels.pak"
with open(out, "wb") as pak:
    for n in range(LEVELS):
        src = build / f"reu{n}.reu"
        if not src.exists():
            sys.exit(f"mangler {src}")
        image = bytearray(src.read_bytes())
        if len(image) != SIZE:
            sys.exit(f"{src}: {len(image)} byte, ventede {SIZE}")
        if image[0x30000:0x30004] != b"L2GF":
            sys.exit(f"{src}: ingen grafik, koer c64-gfx")
        image[0x7F040] = 0
        image[0x7F100:0x7F164] = bytes(100)
        pak.write(image)
    music = build / "music.bin"
    if not music.exists():
        sys.exit(f"mangler {music} (se MUSIK.md)")
    data = music.read_bytes()
    if len(data) > MUSIC:
        sys.exit(f"{music}: {len(data)} byte, hoejst {MUSIC}")
    pak.write(data.ljust(MUSIC, b"\0"))
    front = build / "front.bin"
    if not front.exists():
        sys.exit(f"mangler {front}, koer l2-app-eksemplet c64-front")
    pak.write(front.read_bytes())
    # introen (intro/build.sh) paa sin faste plads, 4 MB efter skaermbillederne (intro/intro.h)
    intro = build / "intro.bin"
    if intro.exists():
        at = LEVELS * SIZE + MUSIC + 4 * 1024 * 1024
        if pak.tell() > at:
            sys.exit(f"{front}: stoerre end 4 MB, introens plads")
        pak.write(bytes(at - pak.tell()))
        pak.write(intro.read_bytes())
    # stammernes melodier paa fast plads, 8 MB efter introens
    tunes = build / "tunes.bin"
    if not tunes.exists() or tunes.stat().st_size != TUNES:
        sys.exit(f"mangler {tunes} (se MUSIK.md)")
    if pak.tell() > TUNES_PAK:
        sys.exit(f"{intro}: stoerre end 8 MB, melodiernes plads")
    pak.write(bytes(TUNES_PAK - pak.tell()))
    pak.write(tunes.read_bytes())
print(f"{out}: {LEVELS} baner, {out.stat().st_size} byte")

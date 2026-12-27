#!/usr/bin/env python3
"""Samler build/reu0..119.reu til build/l2levels.pak til SD/USB.

Bane n ligger paa n * 512 KB, og spillet henter den direkte ind i REU'en
(uci.c). Loesningsplanen (0x7f100) og autoplay-flaget (0x7f040) nulstilles,
saa spilleren selv spiller banen.
Foerst: cargo run -p l2-sim --example c64-reu -- 120
"""
import pathlib
import sys

build = pathlib.Path(__file__).resolve().parent / "build"
LEVELS, SIZE = 120, 512 * 1024
out = build / "l2levels.pak"
with open(out, "wb") as pak:
    for n in range(LEVELS):
        src = build / f"reu{n}.reu"
        if not src.exists():
            sys.exit(f"mangler {src}")
        image = bytearray(src.read_bytes())
        if len(image) != SIZE:
            sys.exit(f"{src}: {len(image)} byte, ventede {SIZE}")
        image[0x7F040] = 0
        image[0x7F100:0x7F164] = bytes(100)
        pak.write(image)
print(f"{out}: {LEVELS} baner, {out.stat().st_size} byte")

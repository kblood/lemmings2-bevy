#!/usr/bin/env python3
"""Samler et REU-billede til VICE (16 MB), hvor spillet ikke selv kan hente filer:

  0         den valgte bane (build/reu<N>.reu), maerket med sit nummer
  $080000   titel- og slutmelodien (build/music.bin)
  $0C0000   oevebanernes figurbilleder (build/oeve.bin)
  $100000   skaermbillederne (build/front.bin)
  $500000   stammernes melodier 11 og 12 (build/tunes.bin)
  $5F0000   fremgangen (build/lemmings2.sav, hvis den findes)
  $B00000   stammernes melodier 1-5, og $B80000: 6-10
  $C00000   introen med de faste farver (build/intro.bin), kun med --intro

  image.py BANE(0-123) UD [--intro]      lav billedet (--intro: spil introen foerst og
                                         aabn hovedmenuen)
  image.py --start UD [--bane N] [--intro]
      det lille billede til spillet med datamappen (vice.sh, som startprogrammet):
      kun den valgte banes nummer, eller introen pakket ud paa forhaand
"""
import pathlib
import sys

import pack

build = pathlib.Path(__file__).resolve().parent / "build"
LEVEL, MUSIC, FRONT, SAVE = 512 * 1024, 0x80000, 0x100000, 0x5F0000
SIZE = 16 * 1024 * 1024
SLOT = 0x18000
# stammernes pladser (main.c: tune_slot)
TUNES = [a + i * SLOT for a, n in ((0xB00000, 5), (0xB80000, 5), (0x500000, 2)) for i in range(n)]
sav = build / "lemmings2.sav"


def image(level, chosen=True, intro=False):
    out = bytearray(SIZE)

    def put(at, path):
        if not path.exists():
            sys.exit(f"mangler {path} (se LAGRING.md)")
        data = path.read_bytes()
        out[at:at + len(data)] = data

    put(0, build / f"reu{level}.reu")
    put(MUSIC, build / "music.bin")
    if level >= pack.LEVELS:
        put(pack.OEVE, build / "oeve.bin")
    put(FRONT, build / "front.bin")
    tunes = build / "tunes.bin"
    if not tunes.exists():
        sys.exit(f"mangler {tunes} (se MUSIK.md)")
    data = tunes.read_bytes()
    for n, at in enumerate(TUNES):
        out[at:at + SLOT] = data[n * SLOT:(n + 1) * SLOT]
    if sav.exists():
        put(SAVE, sav)
    if chosen:
        out[0x7F053:0x7F055] = bytes([0xB5, level])
    if intro:
        path = build / "intro.bin"
        if not path.exists():
            sys.exit(f"mangler {path} (se INTRO.md)")
        data = path.read_bytes()
        # hoved, afspiller, lyd og de faste farver; de egne farver bruges kun med paletskift
        end = int.from_bytes(data[16:20], "little") + int.from_bytes(data[20:24], "little")
        out[0xC00000:0xC00000 + end] = data[:end]
        out[0x7F053] = 0        # ingen valgt bane: hovedmenuen
    return out


def start_image(level=None, intro=False):
    out = bytearray(SIZE)
    if not intro:       # $B5 = ingen intro; 255 = ingen bane, altsaa hovedmenuen
        out[0x7F053:0x7F055] = bytes([0xB5, 255 if level is None else level])
    else:
        files = []
        for number in (pack.G_INTRO, pack.G_INTRO + 1):     # hoved og lyd, faste farver
            folder = build / "l2data" / f"{number >> 3:02x}"
            files += [(f.name, f.read_bytes()) for f in sorted(folder.glob(f"{number:03x}*"))]
        if files:
            pack.unpack(files, out)
            out[0x7F055] = 0x49             # load.h: INTRO_READY
    return out


if __name__ == "__main__":
    if sys.argv[1] == "--start":
        level = int(sys.argv[sys.argv.index("--bane") + 1]) if "--bane" in sys.argv else None
        pathlib.Path(sys.argv[2]).write_bytes(start_image(level, "--intro" in sys.argv))
    else:
        pathlib.Path(sys.argv[2]).write_bytes(image(int(sys.argv[1]), intro="--intro" in sys.argv))

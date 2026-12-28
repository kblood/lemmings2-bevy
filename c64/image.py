#!/usr/bin/env python3
"""Samler et REU-billede til VICE (16 MB), hvor spillet ikke selv kan hente filer:

  0         den valgte bane (build/reu<N>.reu), maerket med sit nummer
  $080000   titel- og slutmelodien (build/music.bin)
  $100000   skaermbillederne (build/front.bin)
  $500000   stammernes melodier 11 og 12 (build/tunes.bin)
  $5F0000   fremgangen (build/lemmings2.sav, hvis den findes)
  $600000   Classic-banerne, 512 KB hver, saa menuen kan skifte bane
  $B00000   stammernes melodier 1-5, og $B80000: 6-10
  $C00000   introen med de faste farver (build/intro.bin), kun med --intro

  image.py BANE(0-119) UD [--uden-baner] [--intro]     lav billedet (--intro: spil introen
                                             foerst og aabn hovedmenuen)
  image.py --gem BILLEDE                     skriv fremgangen tilbage til build/lemmings2.sav
"""
import pathlib
import sys

build = pathlib.Path(__file__).resolve().parent / "build"
LEVEL, MUSIC, FRONT, SAVE, LEVELS = 512 * 1024, 0x80000, 0x100000, 0x5F0000, 0x600000
SAVE_BYTES = 486
SIZE = 16 * 1024 * 1024
SLOT = 0x18000
# stammernes pladser (main.c: tune_slot)
TUNES = [a + i * SLOT for a, n in ((0xB00000, 5), (0xB80000, 5), (0x500000, 2)) for i in range(n)]
sav = build / "lemmings2.sav"


def image(level, classic=True, intro=False):
    out = bytearray(SIZE)

    def put(at, path):
        if not path.exists():
            sys.exit(f"mangler {path} (se LAGRING.md)")
        data = path.read_bytes()
        out[at:at + len(data)] = data

    put(0, build / f"reu{level}.reu")
    put(MUSIC, build / "music.bin")
    put(FRONT, build / "front.bin")
    tunes = build / "tunes.bin"
    if not tunes.exists():
        sys.exit(f"mangler {tunes} (se MUSIK.md)")
    data = tunes.read_bytes()
    for n, at in enumerate(TUNES):
        out[at:at + SLOT] = data[n * SLOT:(n + 1) * SLOT]
    if sav.exists():
        put(SAVE, sav)
    if classic:
        out[0x7F053:0x7F055] = bytes([0xB5, level])
        for n in range(10):
            src = build / f"reu{n}.reu"
            if src.exists():
                put(LEVELS + n * LEVEL, src)
                out[LEVELS + n * LEVEL + 0x7F040] = 0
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


if __name__ == "__main__":
    if sys.argv[1] == "--gem":
        with open(sys.argv[2], "rb") as f:
            f.seek(SAVE)
            block = f.read(SAVE_BYTES)
        if block[:4] == b"L2S1":
            sav.write_bytes(block)
    else:
        pathlib.Path(sys.argv[2]).write_bytes(image(int(sys.argv[1]), "--uden-baner" not in sys.argv,
                                                "--intro" in sys.argv))

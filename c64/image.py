#!/usr/bin/env python3
"""Samler et REU-billede til VICE (16 MB), hvor spillet ikke selv kan hente filer:

  0         den valgte bane (build/reu<N>.reu), maerket med sit nummer
  $080000   musikken (build/music.bin)
  $100000   skaermbillederne (build/front.bin)
  $5F0000   fremgangen (build/lemmings2.sav, hvis den findes)
  $600000   Classic-banerne, 512 KB hver, saa menuen kan skifte bane

  image.py BANE(0-119) UD [--uden-baner]     lav billedet
  image.py --gem BILLEDE                     skriv fremgangen tilbage til build/lemmings2.sav
"""
import pathlib
import sys

build = pathlib.Path(__file__).resolve().parent / "build"
LEVEL, MUSIC, FRONT, SAVE, LEVELS = 512 * 1024, 0x80000, 0x100000, 0x5F0000, 0x600000
SAVE_BYTES = 486
SIZE = 16 * 1024 * 1024
sav = build / "lemmings2.sav"


def image(level, classic=True):
    out = bytearray(SIZE)

    def put(at, path):
        if not path.exists():
            sys.exit(f"mangler {path} (se LAGRING.md)")
        data = path.read_bytes()
        out[at:at + len(data)] = data

    put(0, build / f"reu{level}.reu")
    put(MUSIC, build / "music.bin")
    put(FRONT, build / "front.bin")
    if sav.exists():
        put(SAVE, sav)
    if classic:
        out[0x7F053:0x7F055] = bytes([0xB5, level])
        for n in range(10):
            src = build / f"reu{n}.reu"
            if src.exists():
                put(LEVELS + n * LEVEL, src)
                out[LEVELS + n * LEVEL + 0x7F040] = 0
    return out


if __name__ == "__main__":
    if sys.argv[1] == "--gem":
        with open(sys.argv[2], "rb") as f:
            f.seek(SAVE)
            block = f.read(SAVE_BYTES)
        if block[:4] == b"L2S1":
            sav.write_bytes(block)
    else:
        pathlib.Path(sys.argv[2]).write_bytes(image(int(sys.argv[1]), "--uden-baner" not in sys.argv))

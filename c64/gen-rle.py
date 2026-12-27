#!/usr/bin/env python3
"""RLE-komprimerer banebilleder (c64/build/reu<N>.reu) til disk-indlaesning:
regioner kodes separat og deles i 1024-byte chunk-PRG'er til $0400, som
6502-dekompressoren (main.c: load_level_rle) laeser via KERNAL LOAD og
STASH'er til REU. Filnavn: R<stamme/bane><region><chunk> (6 tegn).

RLE-format pr. region: byte 0xFF + u16-lille-endian count = zero-run;
ellers count (1..255) + count literal-byte.
"""
import pathlib
import subprocess
import sys

ADDR = 0xC100
CHUNK = 6912
REGIONS = [
    ("P", 0, 5 * 8192 * 2),       # planes
    ("E", 0x41204, 32),           # packed entrances
    ("A", 0x7a600, 126 * 20),     # statiske ANIMS
    ("M", 0x7f000, 0x60),         # minutes, exit, evner, vand
    ("S", 0x7f200, 512),          # walk-rows sprites
]


def rle(data: bytes) -> bytes:
    out = bytearray()
    i = 0
    while i < len(data):
        if data[i] == 0:
            j = i
            while j < len(data) and data[j] == 0 and j - i < 65535:
                j += 1
            if j - i >= 3:
                out += bytes([0xFF, (j - i) & 0xFF, ((j - i) >> 8) & 0xFF])
                i = j
                continue
        j = i
        while j < len(data) and j - i < 255:
            if data[j] == 0 and j + 2 < len(data) and data[j + 1] == 0 and data[j + 2] == 0:
                break
            j += 1
        out.append(j - i)
        out += data[i:j]
        i = j
    return bytes(out)


def main() -> int:
    first = int(sys.argv[1]) if len(sys.argv) > 1 else 0
    last = int(sys.argv[2]) if len(sys.argv) > 2 else 10
    dst = pathlib.Path("c64/build/rle")
    dst.mkdir(parents=True, exist_ok=True)
    for old in dst.glob("R*.prg"):
        old.unlink()
    total = 0
    for n in range(first, last):
        src = pathlib.Path(f"c64/build/reu{n}.reu")
        if not src.exists():
            print(f"mangler {src} - kør c64-reu først", file=sys.stderr)
            return 1
        data = src.read_bytes()
        for code, off, ln in REGIONS:
            enc = rle(data[off:off + ln])
            for ci, k in enumerate(range(0, len(enc), CHUNK)):
                chunk = enc[k:k + CHUNK]
                chunk = chunk + bytes(CHUNK - len(chunk))  # pad: altid 1024 byte
                name = f"R{n:02d}{code}{ci:02d}"
                (dst / f"{name}.prg").write_bytes(
                    bytes([ADDR & 0xFF, ADDR >> 8]) + chunk)
                total += len(chunk) + 2
        print(f"bane {n}: {total} byte samlet")
    print(f"total: {total} byte i {dst}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

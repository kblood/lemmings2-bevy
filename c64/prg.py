#!/usr/bin/env python3
"""Pakker stykkerne (kernen, menuerne, effekterne, startstykket, indlaeseren og beskeden) ind
efter programmet i en prg, som build.sh lige har linket.

    prg.py build/l2c64.prg

lld skriver kun det, der hoerer til programmet ($0801 og frem). Stykkerne ligger i .elf-filen;
de samles her, som swap.S vil have dem i REU-bank $5E (REU_* i link.ld), og pakkes i eet i
samme format som datafilerne (pack.py). swap.S (once) pakker dem ud til REU'en ved start.
prg'en skal slutte foer $CF00: dér ligger udpakkerens side, og derefter kommer I/O."""
import pathlib
import subprocess
import sys

import ovl
import pack

PIECES = {".kern": "KERN", ".frontov": "FRONT", ".fxov": "FX", ".startov": "START",
          ".loadov": "LOAD", ".highov": "HIGH", ".msgov": "MSG"}
END = 0xCF00

prg = pathlib.Path(sys.argv[1]).resolve()
elf = {name: data for name, _, data in ovl.sections(f"{prg}.elf") if name in PIECES}
symbols = {w[2]: int(w[0], 16) for w in (line.split() for line in ovl.tool("llvm-nm", f"{prg}.elf").splitlines()) if len(w) == 3}
bank, places = bytearray(), []
for section, name in PIECES.items():
    if section not in elf:              # test/billede.py har kun kernen, effekterne og startstykket
        continue
    at, data = symbols[f"REU_{name}"], elf[section]
    places.append((at, at + len(data), section))
    bank += bytes(max(0, at + len(data) - len(bank)))
    bank[at:at + len(data)] = data
places.sort()
for (_, end, a), (at, _, b) in zip(places, places[1:]):
    if end > at:
        sys.exit(f"{a} rammer {b} i REU-bank $5E: flyt REU_* i link.ld")
if len(bank) > 0x10000:
    sys.exit(f"stykkerne fylder {len(bank)} byte: mere end REU-bank $5E")
pack.LIMIT = 0x10000                    # eet stykke; ingen buffer at tage hensyn til
pack.MINMATCH, pack.MINOFFSET = 5, 1    # her taeller hver byte, og tiden er kort
packed, end = pack.pack_part(bytes(bank), 0, len(bank))
assert end == len(bank) and packed[-2:] == b"L2"
packed = packed[:-2]                    # "L2" siger kun noget om filer
size = symbols["__packed"] - 0x0801
program = prg.read_bytes()[:2 + size]
assert program[:2] == b"\x01\x08" and len(program) == 2 + size
if (over := symbols["__packed"] + len(packed) - END) > 0:
    sys.exit(f"prg'en er {over} byte for stor: den naar op i udpakkerens side (${END:04X})")
prg.write_bytes(program + packed)
print(f"stykkerne: {sum(len(d) for d in elf.values())} byte, pakket {len(packed)}; {-over} fri i prg'en")

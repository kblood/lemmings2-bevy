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



def pack_best(data):
    """Den korteste pakning i pack.py's format. Her taeller hver byte: stumperne vaelges bagfra,
    saa resten bliver kortest, og ikke bare den laengste foerst."""
    n = len(data)
    match, run = [(0, 0)] * n, [1] * n      # (laengde, hvor langt tilbage); ens byte i traek
    length = 0
    for i in range(1, n):
        length = max(length - 1, 3)         # mindst saa meget passer, hvor den forrige passede
        at = -1
        while length < min(n - i, 8192 + 3):
            found = data.find(data[i:i + length + 1], 0, i + length)
            if found < 0:
                break
            at = found
            length += 1
            while i + length < n and length < 8192 + 3 and data[at + length] == data[i + length]:
                length += 1
        if length > 3:
            if at < 0 or i - at > 0xFFFF:
                at = data.find(data[i:i + length], 0, i + length - 1)
            match[i] = length, i - at
    for i in range(n - 2, -1, -1):
        if data[i] == data[i + 1]:
            run[i] = min(run[i + 1] + 1, 8192)
    best, step = [0] * (n + 1), [None] * n  # byte fra i til enden, og den foerste stump
    for i in range(n - 1, -1, -1):
        choice = min((best[i + k] + k + 1, k) for k in range(1, min(127, n - i) + 1))
        cost, what = choice[0], ("lit", choice[1])
        for kind, top in ("run", run[i]), ("match", match[i][0]):
            for k in {top, *range(4, min(top, 67) + 1)}:
                if k >= 4:
                    c = best[i + k] + (4 if kind == "match" and k > 67 else 3)
                    if c < cost:
                        cost, what = c, (kind, k)
        best[i], step[i] = cost, what
    out, i = bytearray(), 0
    while i < n:
        kind, k = step[i]
        if kind == "lit":
            out += bytes([k]) + data[i:i + k]
        elif kind == "run":
            out += bytes([0xE0 | (k - 1) >> 8, (k - 1) & 255, data[i]])
        else:
            out += bytes([0x80 | (k - 4)]) if k <= 67 else bytes([0xC0 | (k - 4) >> 8, (k - 4) & 255])
            out += match[i][1].to_bytes(2, "little")
        i += k
    return bytes(out) + b"\0"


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
packed = pack_best(bytes(bank))
back = bytearray(len(bank))
pack.LIMIT = 0x10000                    # eet stykke; ingen buffer at tage hensyn til
pack.unpack([("prg", bytes(6) + packed + b"L2")], back)
assert back == bank
size = symbols["__packed"] - 0x0801
program = prg.read_bytes()[:2 + size]
assert program[:2] == b"\x01\x08" and len(program) == 2 + size
if (over := symbols["__packed"] + len(packed) - END) > 0:
    sys.exit(f"prg'en er {over} byte for stor: den naar op i udpakkerens side (${END:04X})")
prg.write_bytes(program + packed)
print(f"stykkerne: {sum(len(d) for d in elf.values())} byte, pakket {len(packed)}; {-over} fri i prg'en")

#!/usr/bin/env python3
"""Tager stammernes overlays ud af en bygget prg (ovl.py prg [reu ...] [--bin fil]).

Overlayene er linket sammen med netop den prg, saa begge faar det samme
bygningsnummer (ovl_id). Hvert banebillede (reu<N>.reu) faar sin stammes
overlay paa REU $3C000; --bin skriver alle tolv pladser a 16 KB.
"""
import os
import pathlib
import subprocess
import sys
import tempfile
import zlib

TRIBES = "classic beach cavelem circus egyptian highland medieval outdoor polar shadow space sports".split()
SLOT, AT = 16 * 1024, 0x3C000
MOS = pathlib.Path(os.environ.get("MOS", pathlib.Path.home() / "tools/llvm-mos")) / "bin"


def tool(name, *args):
    return subprocess.run([MOS / name, *args], check=True, capture_output=True, text=True).stdout


def main(argv):
    out = None
    if "--bin" in argv:
        i = argv.index("--bin")
        out = argv[i + 1]
        del argv[i : i + 2]
    prg, images = pathlib.Path(argv[0]), argv[1:]
    elf = f"{prg}.elf"
    sections = tool("llvm-readelf", "-S", elf)
    parts = []
    with tempfile.TemporaryDirectory() as tmp:
        for t in TRIBES:
            two = []
            for name in (f".ovl_{t}", f".ovl2_{t}", f".ovl3_{t}"):
                if f" {name} " not in sections:
                    two.append(b"")
                    continue
                f = pathlib.Path(tmp) / "s"
                tool("llvm-objcopy", f"--dump-section={name}={f}", elf, f"{tmp}/copy")
                two.append(f.read_bytes())
            parts.append(two)
    at = next(int(line.split()[0], 16) for line in tool("llvm-nm", elf).splitlines() if line.endswith(" ovl_id"))
    data = bytearray(prg.read_bytes())
    at += 2 - (data[0] | data[1] << 8)
    data[at : at + 4] = bytes(4)
    ident = zlib.crc32(bytes(data) + b"".join(b"".join(p) for p in parts)).to_bytes(4, "little")
    data[at : at + 4] = ident
    prg.write_bytes(data)

    slots = []
    for n, (one, two, three) in enumerate(parts):
        slot = b""
        if one:
            head = b"L2OV" + bytes([n, 0]) + ident + b"".join(len(p).to_bytes(2, "little") for p in (one, two, three))
            slot = head.ljust(16, b"\0") + one + two + three
            print(f"overlay {TRIBES[n]:9} {len(one):5} + {len(two):4} + {len(three):4} byte")
        assert len(slot) <= SLOT
        slots.append(slot.ljust(SLOT, b"\0"))
    for name in images:
        with open(name, "r+b") as f:
            f.seek(0x7F060)
            head = f.read(7)
            tribe = head[6] if head[:4] == b"L2RL" else 0
            f.seek(AT)
            f.write(slots[tribe])
    if out:
        pathlib.Path(out).write_bytes(b"".join(slots))


main(sys.argv[1:])

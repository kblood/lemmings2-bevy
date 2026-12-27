#!/usr/bin/env python3
"""Bygger EasyFlash-CRT-probe: bank 0 = probe.s, øvrige banker fyldt med bank-nr."""
import pathlib, struct, subprocess, sys
NBANKS = 32
code = pathlib.Path('c64/crt/probe.bin').read_bytes()
banks = []
for i in range(NBANKS):
    b = bytearray([i & 0xFF]) * 8192
    if i == 0:
        b[:len(code)] = code
    banks.append(bytes(b))
# $E000-vinduet: bank 0's sidste 8K er $E000-$FFFF -> resetvektor paa $FFFC
last = bytearray(banks[0])
last[0x1FFC] = 0x00; last[0x1FFD] = 0x80  # reset -> $8000
last[0x1FFE] = 0x00; last[0x1FFF] = 0x80
banks[0] = bytes(last)
hdr = bytearray(64)
hdr[0:8] = b'C64-TRANS'
hdr[8] = 0xC6; hdr[9] = 0x01
struct.pack_into('<H', hdr, 12, 64)
hdr[14] = 0x01
struct.pack_into('<H', hdr, 16, 32)   # EasyFlash
hdr[18] = 0x00; hdr[19] = 0x00        # EXROM/GAME aktive
struct.pack_into('<H', hdr, 20, 0x0801)
struct.pack_into('<H', hdr, 24, NBANKS)
hdr[26] = 1                            # subtype: REU-aware
pathlib.Path('c64/crt/probe.crt').write_bytes(bytes(hdr) + b''.join(banks))
print(f'probe.crt: {NBANKS} banker, {64 + NBANKS*8192} byte')

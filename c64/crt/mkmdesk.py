#!/usr/bin/env python3
"""Bygger Magic Desk-CRT-probe (type 19): 16 banker a 8 KiB, bank i fyldt med i."""
import sys; sys.path.insert(0, 'c64/crt')
from crtheader import make_header, chip_header
import pathlib
NBANKS = 16
code = pathlib.Path('c64/crt/mdesk.bin').read_bytes()
out = bytearray(make_header(19, exrom=0, game=1, name=b'MDESK PROBE'))
for i in range(NBANKS):
    bank = bytearray([i & 0xFF]) * 8192
    if i == 0:
        bank[:len(code)] = code
    out += chip_header(8192, 0x8000, bank=i)
    out += bank
pathlib.Path('c64/crt/mdesk.crt').write_bytes(bytes(out))
print(f'mdesk.crt: {NBANKS} banker, {len(out)} byte')

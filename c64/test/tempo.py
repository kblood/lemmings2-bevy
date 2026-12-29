#!/usr/bin/env python3
"""Maaler tempoet i det rigtige spil (build/l2c64.prg) ved 1 MHz i en skjult VICE:

    python3 c64/test/tempo.py BANE [BANE ...] [--sekunder N]

Banen startes gennem menuerne og passer sig selv. For hvert afsnit vises lemmingerne ude,
trin i sekundet (12,5 er fuld fart) og det mindste antal billeder musik, der laa klar i ringen
(0: den hakker).
Tiden er C64'ens egen (CIA2), saa maskinens belastning er lige meget. Kraever det samme
som gennem.py.
"""
import os
import pathlib
import re
import signal
import sys
import tempfile
import time

levels = [int(a) for a in sys.argv[1:] if a.isdigit()]
seconds = 100
if "--sekunder" in sys.argv:
    seconds = int(sys.argv[sys.argv.index("--sekunder") + 1])
    levels.remove(seconds)
sys.argv = ["tempo", tempfile.gettempdir()]
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from gennem import Vice, sym


def sample(v):
    """C64'ens billedtaeller, trin, lemminger ude og billeder musik klar, i samme pause."""
    text = v.monitor("bank io", "m dd06 dd07", "bank cpu", *(f"m {sym[n]:04x} {sym[n]:04x}" for n in
                                       ("fx_clock", "core_active", "mhead", "mtail", "state")))
    rows = [r.split() for r in re.findall(r">C:[0-9a-f]{4}((?:\s+[0-9a-f]{2}\b)+)", text)]
    b = [int(r[0], 16) for r in rows]
    frame = 0xFFFF - (b[0] | int(rows[0][1], 16) << 8)
    return frame, b[1], b[2], (b[3] - b[4]) & 63, b[5]


def play(n):
    with tempfile.TemporaryDirectory() as tmp:
        v = Vice(pathlib.Path(tmp))
        try:
            front = lambda s: v.read(sym["state"])[0] == 0 and v.read(sym["front_in"])[0] == 1 \
                and v.read(sym["screen"])[0] == s and v.read(sym["redraw"])[0] == 0 and v.read(0xD011)[0] & 0x30 == 0x30
            v.wait("hovedmenuen", lambda: front(0))
            v.click(30, 150)
            v.wait("kortet", lambda: front(1))
            v.click(160, 150)
            v.wait("forhaandsvisningen", lambda: front(2))
            v.write((sym["level_no"], [n - 1]), (sym["redraw"], [1]))
            v.wait(f"bane {n}", lambda: front(2))
            v.click(100, 100)
            v.wait("banen", lambda: v.read(sym["state"])[0] != 0 and v.read(sym["starting"])[0] == 0
                   and v.read(sym["core_active"])[0] > 2)
            last = sample(v)
            begin = last[0]
            print(f"bane {n}:   sekund  ude  trin/s  musik")
            for part in range(seconds // 10):
                steps, start, ready, out = 0, last[0], 63, 0
                while (last[0] - start) & 0xFFFF < 500:
                    now = sample(v)
                    if not now[4]:
                        print("        banen er slut")
                        return
                    steps += (now[1] - last[1]) & 0xFF
                    ready = min(ready, now[3])
                    out = max(out, now[2])          # midt i et trin taelles der op forfra
                    last = now
                frames = (last[0] - start) & 0xFFFF
                print(f"        {((last[0] - begin) & 0xFFFF) // 50:>8} {out:>4} {steps * 50 / frames:>7.1f} {ready:>6}")
        finally:
            os.killpg(v.p.pid, signal.SIGTERM)


for n in levels:
    play(n)

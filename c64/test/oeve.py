#!/usr/bin/env python3
"""Oevebanerne gennem menuerne i det rigtige spil, skjult i VICE (robust.py's Vice):

    python3 test/oeve.py MAPPE [proeve ...] [bane ...]      (uden navn: spil, mangler og valgt)

  spil        alle fire (eller bane 121-124): evnerne vaelges, banen spilles, R og M; intet gemmes
  mangler     figurbillederne (gruppe 10e) mangler: beskeden, og hovedmenuen, naar der opgives
  valgt       banen valgt af startprogrammet: evnerne, og saa den bane
  egne        i banens egne farver med pakken, ogsaa efter R; ogsaa almindelige baner (1-120).
              Foerst: UCI=test/uci-pak.c sh build.sh script

Kraever build.sh, pack.py, VICE_ROMS og xvfb. Skaermbillederne kommer i MAPPE."""
import pathlib
import sys
import tempfile
import time

import robust
from robust import C64, Vice, check, data, reu_image

import egne
import pack

PICKED = (1, 14, 27, 40, 50, 3, 33, 8)
levels = []


def pick(v, skills=PICKED):
    v.wait("evnerne", lambda: v.front(4))
    for n, skill in enumerate(skills):
        v.click((skill - 1) % 10 * 32 + 16, (skill - 1) // 10 * 24 + 12)
        v.wait(f"evne {n + 1}", lambda: v.read("chosen", 8)[n] == skill)


def at_level(v, level, what):
    v.wait(what, lambda: v.playing() and v.read("level")[0] == level, 240)
    check(tuple(v.read(v.sym["view_head"] + 12, 16)) == PICKED + (99,) * 8, f"{what}: de otte valgte evner, 99 af hver")


def again(v):
    v.wait("genstart begynder", lambda: v.tap(1, 2) or v.read("core_active")[0] <= 2)
    v.wait("genstartet", v.playing)


def test_spil(out):
    for level in levels or range(120, 124):
        with tempfile.TemporaryDirectory() as tmp, Vice(out, folder := data(tmp)) as v:
            v.wait("hovedmenuen", lambda: v.front(0))
            v.click(150, 185)
            pick(v)
            v.wait("stammerne", lambda: v.front(5))
            v.shot("oeve-stammer")
            v.click((level - 120) * 80 + 40, 180)
            at_level(v, level, f"oevebane {level + 1}")
            v.shot(f"oeve-{level + 1}")
            again(v)
            at_level(v, level, f"oevebane {level + 1} efter R")
            v.wait("hovedmenuen", lambda: v.front(0) or v.tap(4, 4))
            check(not (folder / "lemmings2.sav").exists(), "fremgangen er ikke roert")


def test_mangler(out):
    with tempfile.TemporaryDirectory() as tmp, Vice(out, data(tmp, ("10e",))) as v:
        v.wait("hovedmenuen", lambda: v.front(0))
        v.click(150, 185)
        pick(v)
        v.wait("stammerne", lambda: v.front(5))
        v.click(40, 180)
        v.wait("beskeden", v.message, 240)
        v.shot("oeve-mangler")
        robust.says(v, "THE FILE L2DATA/21/10E000 IS MISSING")
        v.answer(2)
        v.wait("hovedmenuen", lambda: v.front(0))
        time.sleep(1)
        v.shot("oeve-opgivet")


def test_valgt(out):
    level = (levels or [121])[0]
    with Vice(out, C64 / "build/l2data", start=bytes(reu_image.start_image(level))) as v:
        pick(v)
        at_level(v, level, f"valgt oevebane {level + 1}")


def test_egne(out):
    for level in levels or (12, 122):
        start, base, own = egne.disc(level)
        prg = C64 / "build/l2c64-script.prg"
        with Vice(out, start=bytes(start), prg=prg, keep=True) as v:
            if level >= 120:
                pick(v)
            else:
                v.wait("forhaandsvisningen", lambda: v.front(2))
                v.click(100, 100)
            v.wait("banen", v.playing, 240)
            robust.play_about(v, level)
            again(v)
            v.shot(f"egne-{level + 1}")
            after = v.quit()
        log, names = egne.palettes(after, own)
        print("paletter:", " ".join(names))
        check(names[-1] == "banens", f"bane {level + 1}: banens palet er sat")
        want = bytearray(base)
        want[0x72400:0x7A400] = own[:0x8000]
        want[0x30000:0x3C000] = own[0x8000:pack.OWN]
        parts = [("hoved", 0x30000, 0x3000C), ("objekter og effekter", 0x72400, 0x7A400)]
        if level >= 120:
            want[0x5C400:0x5F800], want[0x7C000:0x7D000] = own[pack.OWN:pack.OWN + 0x3400], own[pack.OWN + 0x3400:]
            parts += [("ikonerne", 0x5C400, 0x5F800), ("de sidste effektfelter", 0x7C000, 0x7D000)]
            for i, skill in enumerate(PICKED):
                icon = want[0x5C400 + (skill - 1) * 256:][:256]
                got = b"".join(after[0x30400 + (40 * r + 40 + i * 4) * 8:][:32] for r in range(4))
                check(got == icon[16:144], f"evne {skill} staar i panelet med banens farver")
        else:
            parts.append(("panelet", 0x30400, 0x30C00))
        for name, a, b in parts:
            check(after[a:b] == want[a:b], f"bane {level + 1}: {name} er saettet med egne farver")


TESTS = {n[5:]: f for n, f in list(globals().items()) if n.startswith("test_")}


def main():
    out = pathlib.Path(sys.argv[1]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    levels.extend(int(a) - 1 for a in sys.argv[2:] if a.isdigit())
    for name in [a for a in sys.argv[2:] if not a.isdigit()] or ("spil", "mangler", "valgt"):
        print(f"== {name}", flush=True)
        try:
            TESTS[name](out)
        except RuntimeError as e:
            check(False, f"{name}: {e}")
    sys.exit(f"{len(robust.failures)} fejl" if robust.failures else None)


if __name__ == "__main__":
    main()

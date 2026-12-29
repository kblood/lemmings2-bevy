#!/usr/bin/env python3
"""Langtidsproeve: mange baneskift, genstarter, gem/hent og menuer i een omgang.

    python3 c64/test/lang.py [--runder N] [--froe N] [--jobs N] [--vis]

Hvert job er en VICE uden vindue, der styres med mus og taster (spil.py) efter
en tilfaeldig, men gentagelig liste: aabn en bane gennem menuerne, giv tilfaeldige
evner, scroll, pause, hurtigt, viften, genstart (R), menu (M), giv op, spil en
loesning til ende, naeste bane, GEM og HENT. Undervejs ses efter:

- programmet, kernen og menuerne i RAM er uaendrede (ingen skriver ved siden af)
- maskinens stak staar samme sted ved samme trin hver gang (ingen laekage)
- en bane begynder altid ens: de foerste 60 trin giver samme figurer og ur som
  foerste gang, banen blev aabnet, ogsaa efter genstart og andre baner
- panelets antal er banens egne ved hver start
- fremgangen i RAM og lemmings2.sav er det, resultaterne siger
- musikken koerer videre, og taster og mus svarer
"""
import argparse
import random
import struct
import sys
import time
from concurrent.futures import ThreadPoolExecutor

from spil import BUILD, C64, R_RANKS, S_MAIN, S_MAP, S_PREVIEW, S_RESULT, TRIBES, Fejl, Spil, level_facts, map_points, on_pc, read_plan

HEAD = 0x30000              # banebilledets L2GF-hoved (view.c)


def elf_parts(path):
    """Navn -> (adresse, indhold) for sektionerne i prg'ens ELF-fil."""
    d = path.read_bytes()
    shoff = struct.unpack_from("<I", d, 0x20)[0]
    size, count, names = struct.unpack_from("<HHH", d, 0x2E)
    head = [struct.unpack_from("<IIIIII", d, shoff + i * size) for i in range(count)]
    out = {}
    for name, kind, _, at, offset, length in head:
        start = head[names][4] + name
        if kind == 1:
            out[d[start:d.index(0, start)].decode()] = at, d[offset:offset + length]
    return out


class Lang:
    def __init__(self, seed, options):
        self.random = random.Random(seed)
        self.options, self.seed = options, seed
        self.lines, self.counts = [], {}
        self.first, self.images, self.stack, self.drawn = {}, {}, {}, set()
        self.saved, self.medal, self.kept = [0] * 120, [0] * 120, None
        self.now = "opstart"
        self.game = None

    def say(self, text):
        self.lines.append(text)
        if self.options.vis:
            print(f"[{self.seed}] {text}", flush=True)

    def did(self, what):
        self.counts[what] = self.counts.get(what, 0) + 1

    def where(self):
        """Hvor spillet staar, naar noget gik galt."""
        g, out = self.game, []
        try:
            for _ in range(8):
                out.append(f"${g.pc() or 0:04x}")
                time.sleep(0.05)
            for name in ("state", "panel_mode", "level", "level_no", "screen", "redraw", "spr_on", "showing", "no_data", "keys", "buttons"):
                if name in g.sym:
                    out.append(f"{name}={g.byte(name)}")
            out.append(f"trin={g.passes()} fx_clock={g.byte('fx_clock')} over={g.over()}")
        except (Fejl, OSError, ValueError) as e:
            out.append(str(e))
        return " ".join(out)

    # ---------- eftersyn ----------
    def expect(self, ok, text):
        if not ok:
            raise Fejl(f"{self.now}: {text}")

    def code(self, section, drawn=False):
        """Koden er den samme som i ELF-filen; steder, koden selv retter, laeres foerste gang,
        og foerste gang der er tegnet figurer (asm/bob.s retter sig selv)."""
        at, want = self.parts[section]
        got = self.game.read(at, len(want))
        moved = {i for i in range(len(want)) if got[i] != want[i]}
        if section not in self.images:
            self.expect(len(moved) < 64, f"{section} er ikke den, der blev bygget: {len(moved)} byte")
            self.images[section] = moved
            self.say(f"{section}: {len(moved)} byte retter koden selv")
        if drawn and section not in self.drawn:
            self.drawn.add(section)
            self.expect(len(moved) < 64, f"{section} er ikke den, der blev bygget: {len(moved)} byte")
            self.say(f"{section}: {len(moved - self.images[section])} byte mere, naar der er tegnet")
            self.images[section] |= moved
        new = moved - self.images[section]
        self.expect(not new, f"{section} er aendret i RAM: " + ", ".join(f"${at + i:04x}={got[i]:02x} (var {want[i]:02x})" for i in sorted(new)[:8]))

    def pointer(self, where):
        """Maskinens stakpeger, mens maskinen staar ved `where`."""
        body = self.game.command(0x31, b"\0")[3]
        at = 2
        for _ in range(struct.unpack_from("<H", body)[0]):
            size, number, value = struct.unpack_from("<BBH", body, at)
            if number == 4:
                self.stack.setdefault(where, value)
                self.expect(value == self.stack[where], f"stakken staar paa {value:#x} ved {where}, var {self.stack[where]:#x}")
            at += size + 1

    def progress(self):
        g = self.game
        p = g.progress()
        self.expect(list(p[6:126]) == self.saved and list(p[126:246]) == self.medal, "fremgangen i RAM er ikke resultaterne")
        if self.kept:
            self.expect(list(p[246:366]) == self.kept[0] and list(p[366:486]) == self.kept[1], "den gemte fremgang er aendret")
        g.wait_frames(40)
        disk = (g.data / "lemmings2.sav").read_bytes()[2:488]
        self.expect(disk == p, "lemmings2.sav er ikke fremgangen")

    def menu(self):
        self.code(".text")
        self.code(".rodata")
        # mens en bane hentes, bruger indlaeseren (load.c) menuernes plads
        end = time.monotonic() + 30
        while True:
            try:
                return self.code(".frontov")
            except Fejl:
                if time.monotonic() > end:
                    raise
                time.sleep(0.2)

    # ---------- handlinger ----------
    def begin(self, level, opened):
        """Lige startet bane: 60 trin uden handlinger, og de er de samme hver gang."""
        g = self.game
        g.seconds, image = level_facts(level)
        g.begun = g.seconds
        g.ranks = image[R_RANKS:R_RANKS + 0x90]
        self.level = level
        self.expect(g.byte("level") == level, f"bane {g.byte('level') + 1} blev hentet")
        head = g.head()
        self.expect(head[12:28] == image[HEAD + 12:HEAD + 28], f"panelet er {head[12:28].hex()}, banens er {image[HEAD + 12:HEAD + 28].hex()}")
        stop = g.stop_at("fx_clock", 2)
        try:
            while True:
                self.expect(g.until_stop(60) is not None, "spillet staar stille")
                n = g.passes()
                if n >= 60:
                    break
            self.pointer("trin")
            self.expect(n == 60, f"trin {n} uden trin 60")
            self.code(".text", drawn=True)
            self.code(".kern")
            state = g.read("core_state", 19) + g.read("lems", 1600)[:g.read(g.sym["core_state"] + 8)[0] * 16]
        finally:
            g.drop_stop(stop)
            if not g.running:
                g.resume()
            g.warp(True)
        self.expect(self.first.setdefault(level, state) == state, f"bane {level + 1} er ikke, som da den blev aabnet foerst ({opened})")
        self.did("banestart" if opened != "R" else "genstart")

    def fool_around(self):
        """Tilfaeldige tryk paa en bane, der koerer."""
        g, r = self.game, self.random
        for _ in range(r.randint(1, 7)):
            if not g.playing():
                return
            what = r.choice(["evne", "evne", "evne", "pause", "hurtigt", "vifte", "scroll", "vent"])
            if what == "evne":
                g.pause(1)
                lems = [i for i, l in enumerate(g.lemmings()) if not l["gone"]]
                head = g.head()
                slots = [i for i in range(8) if head[12 + i] and head[20 + i]]
                if lems and slots:
                    given = g.give(r.choice(lems), head[12 + r.choice(slots)], r.random() < 0.5)
                    self.did("evne givet" if given is not None else "klik uden virkning")
                g.pause(0)
            elif what == "pause":
                g.pause(1)
                n = g.passes()
                g.wait_frames(30)
                self.expect(g.passes() <= n + 1, "uret gaar under pausen")
                g.pause(0)
            elif what == "hurtigt":
                g.point(304, 190, 6)
                g.click()
            elif what == "vifte":
                g.tap("f")
            elif what == "scroll":
                g.point(r.choice((0, 319)), r.randint(20, 140), 4)
                g.wait_frames(r.randint(10, 120))
                g.point(160, 80, 8)
            g.wait_frames(r.randint(5, 200))

    def win(self, level):
        """Spil banens loesning til ende."""
        g = self.game
        done = g.play(read_plan(BUILD / "spil" / f"{level + 1}.plan"), lambda *_: None)
        want = on_pc(level, done, 60)
        g.finish(*want[3:])
        self.expect(g.byte("res_saved") == want[0], f"reddede {g.byte('res_saved')}, pc'en {want[0]}")
        self.did("vundet" if want[0] else "tabt")

    def result(self):
        g = self.game
        saved, medal = g.byte("res_saved"), g.byte("res_medal")
        if medal and saved >= self.saved[self.level]:
            self.saved[self.level], self.medal[self.level] = saved, medal
        self.menu()
        self.progress()
        g.picture(BUILD / "tmp" / f"lang{self.seed}.png")
        return saved

    def round(self, number):
        g, r = self.game, self.random
        plans = [int(f.stem) - 1 for f in (BUILD / "spil").glob("*.plan") if "ikke altid" not in f.read_text().splitlines()[0]]
        winner = plans and r.random() < 0.3
        level = r.choice(sorted(plans)) if winner else r.randrange(120)
        self.now = f"runde {number}, bane {level + 1}"
        self.say(self.now + (" (loesningen)" if winner else ""))
        if g.byte("screen") != S_MAIN and r.random() < 0.5:
            g.to_main()
        if g.byte("screen") == S_MAIN and r.random() < 0.4:
            if self.kept and r.random() < 0.5:
                g.menu_click(280, 152, S_MAIN)
                self.saved, self.medal = list(self.kept[0]), list(self.kept[1])
                self.did("HENT")
            else:
                g.menu_click(280, 185, S_MAIN)
                self.kept = list(self.saved), list(self.medal)
                self.did("GEM")
            g.wait_frames(60)
            self.progress()
        g.to_preview(level)
        self.menu()
        g.warp(False)
        g.start()
        self.begin(level, "menuen")
        while True:
            if winner:
                self.win(level)
            else:
                self.fool_around()
            if not g.playing():
                break
            tune = g.read("mtail")[0]
            g.wait_frames(10)
            self.expect(g.read("mtail")[0] != tune, "musikken staar stille")
            way = r.choice(["R", "R", "M", "giv op"])
            if way == "M":
                g.to_main()
                self.did("menu fra banen")
                self.menu()
                return
            if way == "giv op":
                g.give_up()
                g.wait_front(S_RESULT)
                self.did("givet op")
                break
            # stands ved hvert trin, saa de foerste 60 ikke loeber forbi
            g.pause(0)
            before, stop = g.passes(), g.stop_at("fx_clock", 2)
            try:
                g.x("keydown", "r")
                for _ in range(200):
                    if g.until_stop(60) is None:
                        raise Fejl(f"{self.now}: spillet staar stille efter R: {self.where()}")
                    if g.passes() < before:
                        break
                    time.sleep(0.01)
                else:
                    self.expect(False, "R genstartede ikke")
            finally:
                g.x("keyup", "r")
                g.drop_stop(stop)
            g.warp(False)
            self.begin(level, "R")
            winner = False
        g.wait_front(S_RESULT)
        saved = self.result()
        way = r.randrange(3)
        if way == 0:
            g.menu_click(240, 168, S_MAIN)
        elif saved and way == 1 and level % 10 < 9:
            g.menu_click(64, 168, S_PREVIEW)
            self.expect(g.byte("level_no") == level + 1, f"naeste bane er {g.byte('level_no') + 1}")
            self.did("naeste bane")
        else:
            g.menu_click(160 if saved else 96, 168, S_PREVIEW)
            self.expect(g.byte("level_no") == level, "REPLAY gav en anden bane")
            self.did("spil igen")

    def session(self, points):
        begun = time.monotonic()
        ok = True
        try:
            self.game = Spil()
            self.parts = elf_parts(self.game.prg.with_name(self.game.prg.name + ".elf"))
            at, want = self.parts[".frontov"]       # menuernes variable ligger bagest
            self.parts[".frontov"] = at, want[:self.game.sym["__front_vars"] - at]
            self.game.points = points
            self.game.boot()
            self.game.open_all()
            self.menu()
            for n in range(1, self.options.runder + 1):
                self.round(n)
        except (Fejl, OSError, ValueError) as e:
            ok = False
            self.say(f"FEJL {self.now}: {type(e).__name__} {e}")
            if self.game:
                self.say("  " + self.where())
                self.game.picture(BUILD / "tmp" / f"lang{self.seed}-fejl.png")
        if self.game:
            self.game.close()
        what = ", ".join(f"{v} {k}" for k, v in sorted(self.counts.items()))
        self.say(f"{'OK  ' if ok else 'FEJL'} froe {self.seed}: {what} ({time.monotonic() - begun:.0f} s)")
        if not self.options.vis:
            print("\n".join(self.lines[-1:] if ok else self.lines[-6:]), flush=True)
        return ok


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--runder", type=int, default=20)
    p.add_argument("--froe", type=int, default=1)
    p.add_argument("--jobs", type=int, default=2)
    p.add_argument("--vis", action="store_true")
    o = p.parse_args()
    points = map_points()
    (BUILD / "tmp").mkdir(exist_ok=True)
    seed = o.froe
    with ThreadPoolExecutor(o.jobs) as pool:
        good = list(pool.map(lambda s: Lang(s, o).session(points), range(seed, seed + o.jobs)))
    sys.exit(0 if all(good) else 1)


if __name__ == "__main__":
    main()

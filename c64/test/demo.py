#!/usr/bin/env python3
"""Spiller demoerne (../demo/*.plan) i spillet, skjult i VICE i fuld fart, og sammenligner med pc'en.

    python3 c64/test/demo.py [BANE ...] [--jobs N] [--samlet] [--billeder MAPPE]
    python3 c64/test/demo.py --taster [--billeder MAPPE]

Uden --taster deles banerne (alle med en plan, eller BANE, 1-120) mellem N programmer. Hvert begynder i
hovedmenuen med D, og derefter roeres det ikke: demo foelger demo, til dets stykke er spillet, og den
naeste er begyndt; saa stopper et tryk den. Kun den foerste banes nummer skrives i hukommelsen.
For hver bane skal demoen selv slutte i planens trin (eller med banen), med samme antal reddede som
pc'en (spil-loes --tjek), alle planens evner givet og 60 lemminger. Pc'en proever ogsaa planen med
billedet paa forskellige figurer: animeret jord tegnes kun i billedet, og kameraet maa ikke aendre
resultatet. Til sidst skal fremgangen vaere,
som den var: den i hukommelsen og filen paa drevet.

--samlet   data fra det samlede billede (build/mister) i stedet for datamappen
--taster   D, afbrydelse, pause, hurtig fart og fri kamera med rigtige tryk, fra begge skaerme, og
           spillerens eget antal lemminger bagefter
"""
import argparse
import pathlib
import struct
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor

from vicestyr import BUILD, C64, Fejl, Vice

sys.path.insert(0, str(C64))
import demoplan  # noqa: E402

ROOT = C64.parent
LOESER = ROOT / "target/release/examples/spil-loes"
S_MAIN, S_PREVIEW = 0, 2
PROGRESS = 486
PAUSED, FAST = 1, 4             # view.h: MODE_*


def on_pc(level, *camera):
    """Reddede, evner givet og trinnet, banen slutter i; camera = figuren, billedet foelger."""
    out = subprocess.run([LOESER, "--tjek", str(level + 1), demoplan.PLANS / f"{level + 1}.plan",
                          *(("60", str(camera[0])) if camera else ())],
                         capture_output=True, text=True, check=True).stdout.split()
    return int(out[0]), int(out[1]), int(out[4])


def player():
    """En fremgang, hvor bane 1-3 og 11-12 er klaret, og 20 er reddet paa den sidste af dem."""
    sav = bytearray(PROGRESS)
    sav[:4] = b"L2S1"
    for n, saved in ((0, 50), (1, 40), (2, 20), (10, 30), (11, 7)):
        sav[6 + n], sav[126 + n] = saved, 1
    return b"\0\xa0" + sav


class Demo(Vice):
    def __init__(self, samlet=False, many=0, **more):
        self.folder = pathlib.Path(more.pop("tmp"))
        sav = self.folder / f"start-{id(self)}.sav"
        sav.write_bytes(player())
        extra = []
        self.image = None
        if samlet or many:
            self.image = self.folder / f"start-{id(self)}.reu"
            data = bytearray((BUILD / "mister/games/C64/Lemmings2/lemmings2.reu").read_bytes() if samlet else 16 << 20)
            data[0x7F052:0x7F055] = bytes([many, 0xB5, more["bane"] - 1 if more.get("bane") else 255])
            self.image.write_bytes(data)
            extra = ["-reuimage", str(self.image)]
        super().__init__(sav=sav, extra=extra, **more)
        sav.unlink()

    def byte(self, name):
        return self.read(name)[0]

    def close(self, keep=False):
        super().close(keep)
        if self.image:
            self.image.unlink(missing_ok=True)

    def wait(self, what, true, seconds=120):
        end = time.monotonic() + seconds
        while not true():
            if time.monotonic() > end:
                self.picture(BUILD / "tmp/demo-fejl.png")
                raise Fejl(f"{what}: kom ikke (state {self.byte('state')}, screen {self.byte('screen')})")
            time.sleep(0.02)

    def front(self, screen):
        """Siden er tegnet, og menuen venter paa et tryk."""
        return lambda: self.byte("state") == 0 and self.byte("front_in") == 1 and self.byte("redraw") == 0 \
            and self.byte("spr_on") and self.byte("screen") == screen

    def boot(self, screen=S_MAIN):
        self.focus()
        self.wait("menuen", self.front(screen), 240)
        self.watch()
        self.before = self.read("progress_ram", PROGRESS)
        if self.before != player()[2:]:
            raise Fejl("spillerens fremgang blev ikke hentet")

    def key(self, name, done, tries=3):
        for _ in range(tries):
            self.x("keydown", name)
            time.sleep(0.05)
            self.wait_frames(3)
            self.x("keyup", name)
            self.wait_frames(3)
            end = time.monotonic() + 8
            while time.monotonic() < end:
                if done():
                    return
                time.sleep(0.02)
        raise Fejl(f"tasten {name} gjorde intet")

    def poke(self, name, value):
        was, self.running = self.running, False
        at = self.sym[name]
        self.command(0x02, struct.pack("<BHHBH", 0, at, at, 0, 0) + bytes([value]))
        if was:
            self.resume()

    def playing(self):
        return self.byte("state") != 0 and self.byte("showing") != 0

    def passes(self):
        return self.word(self.sym["demo_now"] + 2)

    def untouched(self):
        problems = []
        if self.read("progress_ram", PROGRESS) != self.before:
            problems.append("fremgangen er aendret")
        if (self.data / "lemmings2.sav").read_bytes() != player():
            problems.append("lemmings2.sav er aendret")
        return problems

    def ended(self, stop, seconds=900):
        """Til demoen selv slutter: front_demo kaldes, mens kernens tal staar der endnu."""
        if self.until_stop(seconds) != stop:
            raise Fejl(f"demoen slutter ikke: bane {self.byte('level') + 1}, trin {self.passes()}")
        now = self.read("demo_now", 11)
        status = self.read("status", 12)
        head = self.read("view_head", 32)
        return dict(level=self.byte("level"), end=now[0] | now[1] << 8, passes=now[2] | now[3] << 8, over=status[8],
                    saved=status[4], total=self.read(self.sym["core_state"] + 10)[0], counts=head[20:28])


def judge(got, level):
    """Hvad der er galt med en spillet demo."""
    saved, given, over_at = on_pc(level)
    end, rows = demoplan.read(level)
    image = (BUILD / f"reu{level}.reu").read_bytes()
    problems = [f"pc'en faar et andet resultat, naar billedet foelger figur {who}"
                for who in (0, 5, 20, 59) if on_pc(level, who) != (saved, given, over_at)]
    if got["level"] != level:
        return [f"spillede bane {got['level'] + 1}, ventede {level + 1}"]
    if got["saved"] != saved:
        problems.append(f"{got['saved']} reddet, pc'en {saved}")
    if got["end"] != end or got["passes"] != min(end, over_at):
        problems.append(f"sluttede i trin {got['passes']}, ventede {min(end, over_at)} (planen {end}, banen {over_at})")
    used = sum(image[demoplan.COUNTS:demoplan.COUNTS + 8]) - sum(got["counts"])
    if used != len(rows) or given != len(rows):
        problems.append(f"{used} evner givet, pc'en {given}, planen {len(rows)}")
    if got["total"] != 60:
        problems.append(f"{got['total']} lemminger")
    return problems


def chain(job):
    levels, everything, o = job
    lines, bad = [], len(levels)
    game = None
    try:
        game = Demo(samlet=o.samlet, tmp=BUILD / "tmp")
        game.boot()
        done = 0
        while done < len(levels):
            # et stykke, der ligger i traek blandt dem med en plan
            at = everything.index(levels[done])
            game.poke("demo_level", levels[done])
            game.x("keydown", "d")
            game.wait_frames(4)
            game.x("keyup", "d")
            stop = game.stop_at("front_demo")
            while True:
                begun = time.monotonic()
                got = game.ended(stop)
                problems = judge(got, levels[done])
                bad -= not problems
                lines.append(f"{'ok  ' if not problems else 'FEJL'} bane {levels[done] + 1}: {got['saved']}/{got['total']} reddet, "
                             f"trin {got['passes']} ({time.monotonic() - begun:.0f} s)" + "".join(f"; {p}" for p in problems))
                print(lines[-1], flush=True)
                done += 1
                at = (at + 1) % len(everything)
                if done == len(levels) or levels[done] != everything[at]:
                    break
            game.drop_stop(stop)
            game.resume()
            game.wait("den naeste demo", lambda: game.playing() and game.byte("level") == everything[at] and game.passes() > 5)
            if o.billeder:
                game.picture(o.billeder / f"naeste-{everything[at] + 1}.png")
            game.key("m", game.front(S_MAIN))
            game.wait_frames(20)
        if problems := game.untouched():
            bad += 1
            print("FEJL", "; ".join(problems), flush=True)
    except (Fejl, OSError, ValueError, subprocess.CalledProcessError) as e:
        bad += 1
        print(f"FEJL stykket fra bane {levels[0] + 1}: {type(e).__name__} {e}", flush=True)
    finally:
        if game:
            game.close()
    return bad


def keys(o):
    """Rigtige tryk: fra hovedmenuen og fra en banes side."""
    def shot(game, name):
        if o.billeder:
            time.sleep(0.3)
            game.picture(o.billeder / f"{name}.png")

    def same(game, where):
        if problems := game.untouched():
            raise Fejl(f"{where}: {'; '.join(problems)}")
        print("ok  ", where, flush=True)

    def menu():
        game = Demo(samlet=o.samlet, tmp=BUILD / "tmp")
        try:
            game.boot()
            shot(game, "1-hovedmenu")
            game.key("d", lambda: game.byte("front_demos") == 1 and game.front(S_PREVIEW)())
            shot(game, "2-forhaandsvisning")
            game.key("Return", game.front(S_MAIN))
            same(game, "afbrudt, mens siden vises: hovedmenuen igen")
            for number, key in enumerate(("Return", "Escape", "m", "r", "BackSpace", "click")):
                game.key("d", lambda: game.byte("front_demos") == 1)
                game.wait("demoen", lambda: game.playing() and game.passes() > (400 if not number else 20))
                shot(game, f"3-demo-{key}")
                if key == "click":
                    game.x("mousedown", 1)
                    time.sleep(0.1)
                    game.wait_frames(4)
                    game.x("mouseup", 1)
                    game.wait("hovedmenuen", game.front(S_MAIN))
                else:
                    game.key(key, game.front(S_MAIN))
                if game.byte("front_demos"):
                    raise Fejl("alle-demoen gaar videre")
                same(game, f"{key} stopper demoen: hovedmenuen igen")
            shot(game, "4-hovedmenu-igen")
        finally:
            game.close()

    def page(many):
        # bane 13 har 7 tilbage fra bane 12
        game = Demo(samlet=o.samlet, tmp=BUILD / "tmp", bane=13, many=many)
        try:
            game.boot(S_PREVIEW)
            shot(game, f"5-side-{many}")
            total = many or 7
            stop = game.stop_at("front_demo")
            game.x("keydown", "d")
            game.until_stop(0.3)
            game.x("keyup", "d")
            got = game.ended(stop)
            game.drop_stop(stop)
            game.resume()
            if problems := judge(got, 12):
                raise Fejl("; ".join(problems))
            game.wait("siden igen", game.front(S_PREVIEW))
            if game.byte("level_no") != 12:
                raise Fejl("en anden side")
            same(game, f"bane 13 ({total} lemminger): demoen med 60 sluttede selv, og siden er der igen")

            # den samme demo med pause, hurtig fart og fri kamera skal ende ens
            game.key("d", game.playing)
            game.wait("trin", lambda: game.passes() > 120)  # hurtig fart kraever en lemming ude
            game.key("space", lambda: game.byte("panel_mode") == PAUSED)
            at = game.passes()
            game.wait_frames(60)
            if game.passes() != at:
                raise Fejl("pausen holder ikke")
            shot(game, f"6-pause-{many}")
            game.key("t", lambda: game.byte("panel_mode") == FAST)
            game.key("1", lambda: True)
            game.key("f", lambda: True)
            if game.byte("panel_mode") != FAST:
                raise Fejl("et evnevalg aendrede demoen")
            shot(game, f"7-hurtig-{many}")
            game.key("l", lambda: game.byte("lock") == 1)
            x = game.word("curx")
            game.x("keydown", "Right")
            game.wait("fri kamera", lambda: game.word("curx") > x + 50 or game.word("curx") == 319)
            game.wait_frames(50)
            game.x("keyup", "Right")
            shot(game, f"8-fri-{many}")
            game.key("l", lambda: game.byte("lock") == 0)
            stop = game.stop_at("front_demo")
            got = game.ended(stop)
            game.drop_stop(stop)
            game.resume()
            if problems := judge(got, 12):
                raise Fejl("; ".join(problems))
            same(game, "med pause, hurtig fart og fri kamera: samme resultat")

            # spillerens egen bane bagefter
            game.wait("siden igen", game.front(S_PREVIEW))
            game.key("Return", game.playing)
            if (n := game.read(game.sym["core_state"] + 10)[0]) != total:
                raise Fejl(f"spilleren fik {n} lemminger, ikke {total}")
            game.key("d", lambda: game.byte("panel_slot") == 5)
            game.key("m", lambda: game.byte("state") == 0)
            same(game, f"spilleren har stadig {total}; D er evnen paa plads 6 i banen")

            # en bane uden loesning
            game.key("m", game.front(S_MAIN))
        finally:
            game.close()

    def without():
        level = next(n for n in range(10, 120) if not demoplan.read(n))
        game = Demo(samlet=o.samlet, tmp=BUILD / "tmp", bane=level + 1)
        try:
            game.boot(S_PREVIEW)
            game.x("keydown", "d")
            game.wait_frames(10)
            game.x("keyup", "d")
            game.wait_frames(200)
            if not game.front(S_PREVIEW)() or game.byte("front_demos"):
                raise Fejl("D paa en bane uden demo gjorde noget")
            same(game, f"D paa bane {level + 1} uden loesning: intet")
        finally:
            game.close()

    bad = 0
    with ThreadPoolExecutor(o.jobs) as pool:
        for f in [pool.submit(menu), pool.submit(page, 0), pool.submit(page, 100), pool.submit(without)]:
            try:
                f.result()
            except (Fejl, OSError) as e:
                bad += 1
                print(f"FEJL {type(e).__name__} {e}", flush=True)
    return bad


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("levels", nargs="*", type=int)
    p.add_argument("--jobs", type=int, default=8)
    p.add_argument("--samlet", action="store_true")
    p.add_argument("--taster", action="store_true")
    p.add_argument("--billeder", type=pathlib.Path)
    o = p.parse_args()
    if o.billeder:
        o.billeder = o.billeder.resolve()
        o.billeder.mkdir(parents=True, exist_ok=True)
    (BUILD / "tmp").mkdir(exist_ok=True)
    subprocess.run(["cargo", "build", "-q", "--release", "-p", "l2-sim", "--example", "spil-loes"], cwd=ROOT, check=True)
    if o.taster:
        sys.exit(1 if keys(o) else 0)
    everything = [n for n in range(120) if demoplan.read(n)]
    # pakken og datamappen er lavet af de samme billeder (pack.py); pakken ses kun efter her
    pak = BUILD / "l2levels.pak"
    with open(pak, "rb") as f:
        for n in range(124):
            f.seek((n if n < 120 else 0) * 0x80000 + (0x5180000 + (n - 120) * 0x80000 if n >= 120 else 0) + demoplan.AT)
            if f.read(demoplan.SIZE) != demoplan.bytes_of(n, (BUILD / f"reu{n}.reu").read_bytes()):
                sys.exit(f"{pak}: bane {n + 1} har ikke planen fra demo/ (koer pack.py)")
    levels = sorted({n - 1 for n in o.levels}) or everything
    if without := [n + 1 for n in levels if n not in everything]:
        p.error(f"ingen plan i demo/ til bane {', '.join(map(str, without))}")
    n = min(o.jobs, len(levels))
    size = -(-len(levels) // n)
    jobs = [(levels[i:i + size], everything, o) for i in range(0, len(levels), size)]
    begun = time.monotonic()
    with ThreadPoolExecutor(n) as pool:
        bad = sum(pool.map(chain, jobs))
    print(f"{'FEJL' if bad else 'OK'}: {len(levels)} demoer, {bad} fejl, {time.monotonic() - begun:.0f} s")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()

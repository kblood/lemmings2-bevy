#!/usr/bin/env python3
"""Spiller baner paa C64 (VICE uden vindue) med mus og taster, til de er vundet.

    python3 c64/test/spil.py [BANE ...] [--jobs N] [--billeder MAPPE]

BANE er 1-120 eller stamme:nr; uden noget spilles alle, der har en plan i
build/spil/<bane>.plan (find dem med spil-loes --klik, crates/l2-sim/examples/spil-loes.rs;
planerne i demo/ kan ofte ikke klikkes).
Baner af samme stamme spilles i een omgang af programmet. Hver bane aabnes
gennem menuerne (de fire hjoerner aabner alle baner), evnerne vaelges i panelet, og
figurerne klikkes paa, mens spillet er paa pause efter det rigtige trin. Et evnevalg og
et klik paa banen slutter pausen som paa pc'en, saa P trykkes i samme aandedrag.

Trinnet, hver evne blev givet i, laeses af spillets ur, og netop den liste spilles
paa pc'en bagefter: C64'en skal have reddet lige saa mange og givet samme medalje.
Resultatsiden, fremgangen, filen lemmings2.sav og naeste banes forhaandsvisning
ses efter. Monitoren laeser kun.
"""
import argparse
import pathlib
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor

from vicestyr import BUILD, C64, Fejl, Vice

ROOT = C64.parent
TRIBES = "classic beach cavelem circus egyptian highland medieval outdoor polar shadow space sports".split()
MEDALS = ["None", "Bronze", "Silver", "Gold"]
S_MAIN, S_MAP, S_PREVIEW, S_RESULT = range(4)
PAUSED = 1                      # view.h: MODE_PAUSED
R_RANKS = 0x300A0               # pc'ens rang pr. tilstand i banebilledet (pick.c)
LOESER = ROOT / "target/release/examples/spil-loes"


def map_points():
    """Et punkt midt i hver stammes omraade paa kortet (front.bin, E_MAP_DATA)."""
    data = (BUILD / "front.bin").read_bytes()
    at = int.from_bytes(data[16 + 9 * 4:16 + 9 * 4 + 3], "little") + 256
    cells = data[at:at + 1000]
    points = {}
    for t in range(12):
        mine = [(i % 40, i // 40) for i in range(1000) if cells[i] == t]
        inside = lambda c: sum((c[0] + dx, c[1] + dy) in mine for dx in (-2, -1, 0, 1, 2) for dy in (-2, -1, 0, 1, 2))
        x, y = max(mine, key=inside)
        points[t] = x * 8 + 4, y * 8 + 4
    return points


class Spil(Vice):
    """Spillets taster, klik og tilstand oven paa Vice."""

    def boot(self):
        self.focus()
        for _ in range(600):
            if self.read("spr_on")[0]:
                break
            time.sleep(0.1)
        else:
            raise Fejl("menuen kom ikke")
        self.wait_front()
        self.watch()

    # ---------- tilstand ----------
    def byte(self, name):
        if name == "paused":
            return int(self.read("panel_mode")[0] == PAUSED)
        return self.read(name)[0]

    def over(self):
        return self.read(self.sym["core_state"] + 16)[0]

    def signed(self, name):
        v = self.word(name)
        return v - 65536 if v & 0x8000 else v

    def playing(self):
        return self.byte("state") != 0

    def clock(self):
        s = self.read("core_state", 4)
        refreshes = s[0] | s[1] << 8
        return refreshes - 65536 if refreshes & 0x8000 else refreshes, s[3] * 60 + s[2]

    def passes(self):
        """Trin siden banens start, regnet af uret (51 tael a 1/50 s pr. sekund, 4 pr. trin)."""
        refreshes, seconds = self.clock()
        n = self.begun - seconds
        return (1 + 51 * (n - 1) + 50 - refreshes) // 4 if n else 0

    def lemmings(self):
        n = self.read(self.sym["core_state"] + 8)[0]
        raw, fuses = self.read("lems", 1600), self.read("fuses", 100)
        out = []
        for i in range(n):
            r = raw[i * 16:i * 16 + 16]
            word = lambda k: int.from_bytes(r[k:k + 2], "little", signed=True)
            out.append(dict(x=word(0), y=word(2), dir=word(4), state=r[6], gone=r[13], abil=r[14], fuse=fuses[i]))
        return out

    def head(self):
        """Panelet: evner og antal (view.c)."""
        h = self.read("view_head", 32)
        if h[:4] != b"L2GF":
            raise Fejl("panelets data findes ikke")
        return h

    # ---------- styring ----------
    def tap(self, key, done=None):
        """Et tryk; med `done` holdt, til det er sket, og proevet igen, hvis VICE tabte det."""
        for _ in range(4 if done else 1):
            self.x("keydown", key)
            self.until(done, 200, 3) if done else self.settle()
            self.x("keyup", key)
            self.settle()
            if not done or done():
                return
        raise Fejl(f"tasten {key} virker ikke")

    def to_main(self):
        self.tap("m", lambda: self.byte("screen") == S_MAIN and not self.playing())
        self.wait_front(S_MAIN)

    def settle(self):
        """VICE's vindue skal naa at give trykket videre, ogsaa naar maskinen koerer hurtigt."""
        time.sleep(0.015)
        self.wait_frames(3)

    def until(self, true, frames=100, seconds=0.5):
        """Venter baade noget maskintid og noget rigtig tid paa, at noget sker."""
        begin, end = self.frames(), time.monotonic() + seconds
        while not true():
            if time.monotonic() > end and (self.frames() - begin) & 0xFFFF > frames:
                return False
            time.sleep(0.002)
        return True

    def point(self, x, y, slack=0):
        """Flytter sigtekornet med musen, til det staar der."""
        for _ in range(60):
            dx, dy = x - self.word("curx"), y - self.byte("cury")
            if abs(dx) <= slack and abs(dy) <= slack:
                # bevaegelser, X endnu ikke har givet videre, kan komme nu: staar det stille?
                self.settle()
                if abs(x - self.word("curx")) <= slack and abs(y - self.byte("cury")) <= slack:
                    return
                continue
            step = lambda d: max(-50, min(50, d * 2)) if abs(d) > 1 else d * 2
            self.x("mousemove_relative", "--", step(dx), step(dy))
            self.settle()
        raise Fejl(f"musen naaede ikke ({x}, {y}): staar paa ({self.word('curx')}, {self.byte('cury')})")

    def click(self):
        """Et tryk paa musens knap, holdt, til afbrydelsen (irq.s) har set det."""
        for action, want in (("mousedown", 0x10), ("mouseup", 0)):
            self.x(action, 1)
            end = time.monotonic() + 5
            while self.byte("buttons") & 0x10 != want:
                if time.monotonic() > end:
                    raise Fejl("museknappen naar ikke frem til spillet")
                time.sleep(0.002)
            self.wait_frames(2)

    def wait_front(self, screen=None, seconds=240):
        """Venter, til menuen har tegnet (og er paa den rette skaerm)."""
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            if not self.playing() and not self.byte("redraw") and self.byte("spr_on") and (screen is None or self.byte("screen") == screen):
                self.wait_frames(3)
                return
            time.sleep(0.02)
        raise Fejl(f"menuen viser {self.byte('screen')}, ventede {screen}")

    def menu_click(self, x, y, screen):
        self.point(x, y)
        self.click()
        self.wait_front(screen)

    # ---------- menuerne ----------
    def open_all(self):
        for x, y in ((0, 0), (319, 0), (319, 199), (0, 199)):
            bit = 1 << (x > 0) + 2 * (y > 0)
            for _ in range(3):
                self.point(x, y)
                self.click()
                self.wait_frames(10)
                if self.byte("corners") & bit or self.progress()[4]:
                    break
        self.wait_frames(100)
        if not self.progress()[4]:
            raise Fejl("de fire hjoerner aabnede ikke banerne")

    def progress(self):
        return self.read("progress_ram", 486)

    def to_preview(self, level):
        """Fra hovedmenuen gennem kortet og pilene til bane `level` (0-119)."""
        if self.byte("screen") != S_MAIN:
            self.to_main()
        self.menu_click(30, 152, S_MAP)
        self.menu_click(*self.points[level // 10], S_PREVIEW)
        self.arrows(level)

    def arrows(self, level):
        for _ in range(12):
            now = self.byte("level_no")
            if now == level:
                return
            if now // 10 != level // 10:
                raise Fejl(f"kortet aabnede bane {now + 1}, ikke stamme {level // 10}")
            self.menu_click(296 if now < level else 168, 138, S_PREVIEW)
        raise Fejl(f"pilene naaede ikke bane {level + 1}")

    def start(self):
        """Klik paa forhaandsvisningen; venter, til banen er i gang."""
        self.point(60, 100, 3)
        self.click()
        end = time.monotonic() + 60
        while not (self.playing() and self.byte("showing")):
            if time.monotonic() > end:
                raise Fejl("banen startede ikke")
            if not self.playing() and self.byte("no_data"):
                raise Fejl("spillet melder: ingen data")
            time.sleep(0.02)
        self.wait_frames(3)

    # ---------- under banen ----------
    def pause(self, on):
        for _ in range(8):
            if self.byte("paused") == on or not self.playing():
                return
            self.tap("space")
            for _ in range(60):
                if self.byte("paused") == on:
                    break
                self.wait_frames(1)
        raise Fejl("pausen svarer ikke")

    def run_to(self, target):
        """Koerer til mindst `target` trin er gaaet og holder pause der."""
        while self.passes() < target and self.playing():
            # stands efter hvert trin (fx_clock taeller dem), og tryk, saa pausen begynder
            # netop efter trin `target`. I gang med mellemrum, pause med P: saa er korte
            # skridt mulige, for tasten skal vaere set sluppet, foer den virker igen.
            # VICE's vindue er om at give et tryk videre; i almindelig fart er det under et
            # trin, i warp paa en travl maskine mange.
            stop = self.stop_at("fx_clock", 2)
            down = bool(self.byte("paused"))
            left = target - self.passes()
            self.warp(left > 5)
            try:
                if down:
                    self.x("keydown", "space")
                    time.sleep(0.03)
                while True:
                    if self.until_stop(60) is None:
                        raise Fejl(f"spillet gaar ikke videre fra trin {self.passes()}")
                    if down:
                        self.x("keyup", "space")
                        down = False
                    now = self.passes()
                    # play() i main.c: billeder, der allerede er talt op, giver flere trin,
                    # ogsaa efter pausen (per_pass = 4)
                    if now + max(0, self.byte("acc") - 4) // 4 >= target or self.over():
                        break
                    if target - now <= 5:
                        self.warp(False)
                self.x("keydown", "p")
                # stadig et trin ad gangen: efter ophold indhenter VICE uret uden warp
                for _ in range(60):
                    time.sleep(0.03)
                    if self.byte("paused") or not self.playing():
                        break
                    self.until_stop(0.3)
            finally:
                self.drop_stop(stop)
                if not self.running:
                    self.resume()
            for _ in range(300):
                if self.byte("paused") or not self.playing():
                    break
                self.wait_frames(1)
            self.x("keyup", "p")
            self.warp(True)
            self.settle()
            if self.playing():
                self.pause(1)
                self.wait_frames(8)

    def camera(self):
        return self.signed("view_cam_x") * 8, self.signed("view_cam_y") * 8

    def bring_into_view(self, x, y):
        """Scroller med musen mod kanten, til punktet er godt inde i billedet."""
        for lo, hi, size, which in ((40, 280, 319, 0), (30, 130, 199, 1)):
            for _ in range(200):
                at = (x, y)[which] - self.camera()[which]
                if lo <= at <= hi:
                    break
                edge = 0 if at < lo else size
                self.point(*((edge, 80) if which == 0 else (160, edge)))
                before = self.camera()[which]
                self.wait_frames(6)
                # musen maa ikke staa stille for laenge efter tastatur eller joystick
                if self.camera()[which] == before:
                    break
            self.point(160, 80, 4)
            self.wait_frames(3)

    def aim(self, wanted, lems):
        """Et punkt paa skaermen, hvor pick.c vaelger figuren (samme regel): den sidste i
        listen med den hoejeste rang blandt dem i pc'ens felt."""
        cx, cy = self.camera()
        rank = lambda l: min(4, self.ranks[l["state"]] + (l["abil"] != 0))
        me = lems[wanted]
        best = None
        for dy in range(-11, 1):
            for dx in range(-5, 5):
                x, y = me["x"] + dx, me["y"] + dy
                if not (3 <= x - cx <= 316 and 3 <= y - cy <= 157):
                    continue
                near = [(rank(l), i) for i, l in enumerate(lems)
                        if not l["gone"] and -5 <= x - l["x"] <= 4 and -11 <= y - l["y"] <= 0]
                if max(near)[1] == wanted:
                    room = abs(dx) + abs(dy + 5)
                    if best is None or room < best[0]:
                        best = room, (x - cx, y - cy)
        return best and best[1]

    def with_pause(self, *press):
        """Et tryk, der slutter pausen, og P lige efter: spillet naar hoejst et trin."""
        self.warp(False)
        head = self.byte("ev_head")
        self.x(*press, "keydown", "p")
        seen = self.until(lambda: (self.byte("ev_head") - head) & 15 >= 2, 100, 3)
        self.until(lambda: self.byte("ev_head") == self.byte("ev_tail"), 100, 3)
        self.settle()
        self.x("keyup", "p")
        self.x("mouseup", 1) if press[0] == "mousedown" else self.x("keyup", press[1])
        self.settle()
        self.warp(True)
        if not seen:
            raise Fejl(f"{press} naaede ikke frem")
        if self.playing():
            self.pause(1)
            self.wait_frames(8)

    def select(self, skill, before, keyboard):
        """Vaelger evnen i god tid, for valget slutter pausen."""
        slot = list(self.head()[12:20]).index(skill)
        if not self.playing() or self.byte("panel_slot") == slot or self.passes() > before - 4:
            return                      # give() goer det
        self.pause(1)
        self.choose(slot, keyboard)

    def choose(self, slot, keyboard):
        if keyboard:
            self.with_pause("keydown", "qweasdzx"[slot])
        else:
            self.point(slot * 32 + 16, 180, 6)
            self.with_pause("mousedown", 1)
        if self.byte("panel_slot") != slot:
            raise Fejl(f"plads {slot + 1} blev ikke valgt ({'tast' if keyboard else 'klik'})")

    def give(self, wanted, skill, keyboard):
        """Under pause: vaelger evnen i panelet og klikker paa figuren. Giver trinnet og figuren:
        staar flere oven i hinanden, kan kun den forreste vaelges, og en ens lige ved er lige
        saa god."""
        head = self.head()
        slot = list(head[12:20]).index(skill)
        left = head[20 + slot]
        if self.byte("panel_slot") != slot:
            self.choose(slot, keyboard)
        lems = self.lemmings()
        if wanted >= len(lems) or lems[wanted]["gone"]:
            return None
        self.bring_into_view(lems[wanted]["x"], lems[wanted]["y"])
        at = self.aim(wanted, lems)
        if not at:
            me = lems[wanted]
            for twin in sorted(range(len(lems)), key=lambda i: abs(lems[i]["x"] - me["x"])):
                l = lems[twin]
                if twin != wanted and abs(l["x"] - me["x"]) <= 6 and l == dict(me, x=l["x"]):
                    at = self.aim(twin, lems)
                    if at:
                        wanted = twin
                        break
            else:
                return None
        self.point(*at)
        trin = self.passes() - 1        # givet lige efter trinnet: som i pc'ens liste
        self.with_pause("mousedown", 1)
        now = self.head()[20 + slot]
        if now == left:
            return None                 # figuren kunne ikke
        if now != left - 1:
            raise Fejl(f"antallet af evnen {skill:#x} er {now}, ventede {left - 1}")
        return trin, wanted

    def play(self, plan, log):
        """Udfoerer planen. Giver listen over det, der faktisk blev givet."""
        self.begun = self.seconds
        done, name = [], {}
        for number, (at, skill, planned) in enumerate(plan):
            self.select(skill, at - 1, number & 1)
            self.run_to(at + 1)
            for _ in range(4):
                if not self.playing():
                    # alle gik tabt undervejs; dommen er, om pc'en siger det samme
                    log(f"       banen sluttede foer trin {at}")
                    return done
                wanted = name.get(planned, planned)
                given = self.give(wanted, skill, number & 1)
                log(f"         trin {self.passes()} (plan {at}): {skill:#04x} til {wanted}: {'givet' if given else 'ikke muligt'}, lemming {(self.lemmings() + [None] * 100)[wanted]}", True)
                if given:
                    trin, took = given
                    done.append((trin, skill, took))
                    if took != wanted:      # de to bytter roller i resten af planen
                        other = next((k for k, v in name.items() if v == took), took)
                        name[planned], name[other] = took, wanted
                    break
                self.run_to(self.passes() + 1)
            else:
                # planen kan stadig lykkes uden; dommen er resultatet
                log(f"       lemming {wanted} kunne ikke faa {skill:#04x} ved trin {at}-{self.passes()}: sprunget over")
        # hurtig fart bruges ikke: den lukker faerre figurer ud pr. trin, saa listen ville
        # give et andet resultat paa pc'en
        self.pause(0)
        self.warp(True)
        return done

    def give_up(self):
        """DEL: banen slutter med dem, der er reddet."""
        self.tap("BackSpace", lambda: not self.playing())

    def finish(self, last, over, seconds=400):
        """Venter paa banens slutning; staar der bare nogen tilbage, gives der op, naar de
        sidste er reddet."""
        end = time.monotonic() + seconds
        while self.playing():
            if over - last > 300 and self.passes() > last + 40:
                self.give_up()
                over = last
            if time.monotonic() > end:
                raise Fejl(f"banen slutter ikke: trin {self.passes()}")
            time.sleep(0.1)
        self.wait_front(S_RESULT)


def on_pc(level, plan, total):
    listing = "".join(f"{t} {s:02x} {l}\n" for t, s, l in plan)
    out = subprocess.run([LOESER, "--tjek", str(level + 1), "/dev/stdin", str(total)], input=listing, capture_output=True, text=True, check=True).stdout.split()
    return int(out[0]), int(out[1]), out[2], int(out[3]), int(out[4])


def read_plan(path):
    rows = [line.split("#")[0].split() for line in path.read_text().splitlines()]
    return [(int(r[0]), int(r[1], 16), int(r[2])) for r in rows if r]


def level_facts(level):
    """Banens tid i sekunder og banebilledet."""
    data = (BUILD / f"reu{level}.reu").read_bytes()
    return data[0x7F000] * 60 + data[0x7F068], data


def run_tribe(levels, options, points):
    lines, ok = [], True

    def say(text, detail=False):
        if not detail:
            lines.append(text)
        if options.vis:
            print(text, flush=True)

    folder = pathlib.Path(options.billeder) if options.billeder else None
    game = None
    try:
        for level in levels:
            name = f"bane {level + 1} ({TRIBES[level // 10]} {level % 10 + 1})"
            begun = time.monotonic()
            try:
                if game is None:
                    game = Spil()
                    game.points = points
                    game.boot()
                    game.open_all()
                if game.byte("screen") == S_PREVIEW and not game.playing() and game.byte("level_no") // 10 == level // 10:
                    game.arrows(level)
                else:
                    game.to_preview(level)
                game.seconds, image = level_facts(level)
                game.ranks = image[R_RANKS:R_RANKS + 0x90]
                game.start()
                plan = read_plan(BUILD / "spil" / f"{level + 1}.plan")
                done = game.play(plan, say)
                game.finish(*on_pc(level, done, 60)[3:])
                total, saved = game.byte("res_total"), game.byte("res_saved")
                medal = MEDALS[game.byte("res_medal")]
                want = on_pc(level, done, total)
                moved = [a[0] - b[0] for a, b in zip(done, plan)]
                text = f"{name}: {saved}/{total} reddet, {medal}; {len(done)} evner givet, {max(map(abs, moved), default=0)} trin fra planen"
                problems = []
                if (saved, medal) != (want[0], want[2]):
                    problems.append(f"pc'en siger {want[0]} {want[2]} med samme liste {done}")
                if want[1] != len(done):
                    problems.append(f"pc'en tog kun {want[1]} af {len(done)} tildelinger")
                if folder:
                    game.picture(folder / f"{level + 1}-resultat.png")
                if not saved:
                    problems.append("ikke vundet")
                else:
                    kept = game.progress()
                    if kept[6 + level] < saved or kept[126 + level] == 0:
                        problems.append(f"fremgangen blev ikke husket: {kept[6 + level]}, medalje {kept[126 + level]}")
                    game.wait_frames(50)
                    disk = (game.data / "lemmings2.sav").read_bytes()[2:]
                    if disk[:486] != kept:
                        problems.append("lemmings2.sav er ikke fremgangen")
                    game.menu_click(64, 168, S_PREVIEW if level % 10 < 9 else S_MAP)
                    if level % 10 < 9 and game.byte("level_no") != level + 1:
                        problems.append(f"naeste bane blev {game.byte('level_no') + 1}")
                    if folder:
                        time.sleep(0.3)
                        game.picture(folder / f"{level + 1}-naeste.png")
                ok &= not problems
                say(f"{'VUNDET' if not problems else 'FEJL  '} {text} ({time.monotonic() - begun:.0f} s)" + "".join(f"\n       {p}" for p in problems))
            except (Fejl, OSError, ValueError, subprocess.CalledProcessError) as e:
                ok = False
                say(f"FEJL   {name}: {type(e).__name__} {e}")
                if game:
                    game.picture(BUILD / "tmp" / f"fejl{level + 1}.png")
                    game.close()
                    game = None
    finally:
        if game:
            game.close()
    if not options.vis:
        print("\n".join(lines), flush=True)
    return ok


def level_number(s):
    if ":" in s:
        t, n = s.split(":")
        return TRIBES.index(t) * 10 + int(n) - 1
    return int(s) - 1


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("levels", nargs="*", type=level_number)
    p.add_argument("--jobs", type=int, default=4)
    p.add_argument("--billeder", help="mappe til skaermbilleder af resultat og naeste bane")
    p.add_argument("--vis", action="store_true", help="skriv undervejs")
    o = p.parse_args()
    levels = o.levels or sorted(int(f.stem) - 1 for f in (BUILD / "spil").glob("*.plan"))
    if o.billeder:
        pathlib.Path(o.billeder).mkdir(parents=True, exist_ok=True)
    (BUILD / "tmp").mkdir(exist_ok=True)
    subprocess.run(["cargo", "build", "-q", "--release", "-p", "l2-sim", "--example", "spil-loes"], cwd=ROOT, check=True)
    tribes = {}
    for n in levels:
        tribes.setdefault(n // 10, []).append(n)
    points = map_points()
    with ThreadPoolExecutor(o.jobs) as pool:
        good = list(pool.map(lambda t: run_tribe(t, o, points), tribes.values()))
    sys.exit(0 if all(good) else 1)


if __name__ == "__main__":
    main()

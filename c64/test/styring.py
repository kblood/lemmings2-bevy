#!/usr/bin/env python3
"""Styringen med rigtige tryk (xdotool) i en skjult VICE ved 1 MHz, mens mange lemminger er ude:

    python3 test/styring.py [bane] [--kun klik,tast,pil,joy,scroll,pause,kant,valg,holdt,
                                     forlad,port2,uden] [--antal N]

Maaler, om et klik rammer den figur, der sigtes paa, naar markoeren straks flyttes vaek, om to
tryk paa samme tast taeller som to, hvor jaevnt markoeren gaar, og hvor laenge pause og valg er
om at virke. Alle tider er billeder paa den efterlignede maskine (50 i sekundet). L2BUILD er
en anden byggemappe (l2c64.prg, .elf og l2data), til sammenligning med et aeldre byg.
"""
import statistics
import struct
import subprocess
import sys
import time

from vicestyr import MOS, Fejl, Vice


MODES = {"paused": 1, "fan_mode": 3, "fast": 4}


class Styring(Vice):
    def __init__(self, bane, mus=True, extra=()):
        super().__init__(bane=bane, mus=mus, extra=extra)
        for line in subprocess.run([MOS / "bin/llvm-nm", f"{self.prg}.elf"], capture_output=True, text=True).stdout.splitlines():
            f = line.split()
            if len(f) == 3 and f[1] in "tT":
                self.sym.setdefault(f[2], int(f[0], 16))
        self.new = "ev_head" in self.sym

    def byte(self, name, at=0):
        # panelets tilstand (view.h: MODE_*); aeldre byg har hver sin variabel
        if name in MODES and "panel_mode" in self.sym:
            return int(self.read("panel_mode")[0] == MODES[name])
        if name == "skill" and "panel_slot" in self.sym:
            return self.byte("view_head", 12 + self.byte("panel_slot"))
        return self.read(self.sym[name] + at)[0]

    def io(self, at):
        """Registrene, ogsaa naar maskinen staar med $01 = $34 (bank 3 er io)."""
        return self.read(at, 1, 3)[0]

    def frames(self):
        while True:
            hi, lo = self.io(0xDD07), self.io(0xDD06)
            if hi == self.io(0xDD07):
                return ~(lo | hi << 8) & 0xFFFF

    def wait_frames(self, n, seconds=240.0):
        begin, end = self.frames(), time.monotonic() + seconds
        while (self.frames() - begin) & 0xFFFF < n:
            if time.monotonic() > end:
                raise Fejl("maskinen staar stille")
            time.sleep(0.005)

    def register(self, wanted):
        body = self.command(0x31, b"\0")[3]
        at = 2
        for _ in range(struct.unpack_from("<H", body)[0]):
            size, number, value = struct.unpack_from("<BBH", body, at)
            if number == wanted:
                return value
            at += size + 1

    def shown(self):
        """Standser lige efter, at et billede er vist: figurerne er dem, der ses."""
        stop = self.stop_at(0xD018, 2)
        if self.until_stop(60) is None:
            raise Fejl("intet billede")
        self.drop_stop(stop)
        return self.lems()

    def lems(self):
        raw = self.read("lems", 16 * self.byte("core_state", 8))
        cx, cy = (struct.unpack("<h", self.read(n, 2))[0] * 8 for n in ("view_cam_x", "view_cam_y"))
        out = []
        for i in range(0, len(raw), 16):
            l = raw[i:i + 16]
            out.append(None if l[13] else ((l[0] | l[1] << 8) - cx, (l[2] | l[3] << 8) - cy, l[6], l[14]))
        return out

    def move(self, x, y, slack=1):
        for _ in range(80):
            dx, dy = x - self.word("curx"), y - self.byte("cury")
            if abs(dx) <= slack and abs(dy) <= slack:
                return
            step = lambda d: max(-50, min(50, d * 2))
            self.x("mousemove_relative", "--", step(dx), step(dy))
            time.sleep(0.02)
            self.wait_frames(3)
        raise Fejl(f"musen naaede ikke ({x}, {y}), men ({self.word('curx')}, {self.byte('cury')})")

    def seen(self, test, frames=400):
        """Billeder, til test() er sand."""
        begin = self.frames()
        while not test():
            if (self.frames() - begin) & 0xFFFF > frames:
                return None
            time.sleep(0.001)
        return (self.frames() - begin) & 0xFFFF

    def down(self, key):
        """Tasten holdes, til afbrydelsen maa have set den."""
        self.x("keydown", key)
        time.sleep(0.05)
        self.wait_frames(4)

    def up(self, key):
        self.x("keyup", key)
        time.sleep(0.05)
        self.wait_frames(4)

    def begin(self, out=55):
        self.focus()
        # X'ens egen gentagelse af en holdt tast ligner nye tryk
        subprocess.run(["xset", "r", "off"], env=self.env, check=True)
        for _ in range(400):
            if self.byte("screen") == 2 and self.byte("redraw") == 0 and self.byte("spr_on"):
                break
            time.sleep(0.2)
        self.wait_frames(20)
        for _ in range(20):
            self.x("keydown", "Return")
            self.wait_frames(30)
            self.x("keyup", "Return")
            self.wait_frames(30)
            if self.byte("state"):
                break
        end = time.time() + 150
        while time.time() < end:
            n = self.byte("core_state", 8)      # sluppet ud
            if self.byte("showing") and n >= out:
                break
            time.sleep(0.1)
        self.warp(False)
        a = self.byte("fx_clock")
        f = self.frames()
        self.wait_frames(400)
        trin = (self.byte("fx_clock") - a) & 255
        print(f"{self.prg}: {sum(l is not None for l in self.lems())} lemminger ude; {400 / max(1, trin):.1f} billeder pr. trin", flush=True)


def lone(lems):
    """Gaaende figurer for sig selv midt i billedet."""
    for i, l in enumerate(lems):
        if not l or l[2] or not (40 < l[0] < 280 and 30 < l[1] < 145):
            continue
        if all(j == i or not m or abs(m[0] - l[0]) > 16 or abs(m[1] - l[1]) > 18 for j, m in enumerate(lems)):
            yield i


def klik(g, antal):
    """Sigt, klik, og flyt straks markoeren 60 punkter vaek."""
    hit = wrong = none = tries = empty = 0
    wait = []
    skills = g.read(g.sym["view_head"] + 12, 16)
    slot = next((n for n in range(8) if skills[n] in (0x18,) and skills[n + 8]), None)
    if slot is None:
        slot = max(range(8), key=lambda n: skills[n + 8] if skills[n] else 0)
    skill = skills[slot]
    antal = min(antal, skills[slot + 8])
    g.down(str(slot + 1))
    g.up(str(slot + 1))
    print(f"klik: evne {skill:#x}, {skills[slot + 8]} af den", flush=True)
    while tries < antal:
        lems = g.shown()
        found = list(lone(lems))
        empty += 1
        if empty > 60:
            left = [l for l in lems if l]
            print(f"klik: ikke flere at sigte paa; {len(left)} ude, {sum(not l[2] for l in left)} gaaende, trin {g.byte('fx_clock')}, tilstand {g.byte('state')}")
            break
        if not found:
            g.resume()
            g.wait_frames(25)
            continue
        me = found[tries % len(found)]
        g.resume()
        g.move(lems[me][0], lems[me][1] - 6)
        now = g.shown()             # figuren er gaaet et stykke imens
        g.resume()
        if me not in lone(now):
            continue
        g.move(now[me][0], now[me][1] - 6)
        tries += 1
        empty = 0
        left = g.byte("view_head", 20 + slot)
        stop = g.stop_at("core_give")
        g.x("mousedown", 1)
        if g.seen(lambda: g.byte("buttons") & 0x10) is None:
            raise Fejl(f"afbrydelsen saa ikke knappen; pc {g.pc():#x}, musen i port {g.byte('mport') if g.new else 0:#x}")
        begin = g.frames()
        at, mark = g.lems()[me], (g.word("curx"), g.byte("cury"))
        for _ in range(3):
            g.x("mousemove_relative", "--", "-40", "0")
        g.x("mouseup", 1)
        got = g.until_stop(10)
        now = g.lems()[me]
        if got is None and g.byte("view_head", 20 + slot) < left:
            hit += 1                # givet, foer proeven naaede at vente paa det; andre er der ikke
        elif got is None and not (at and not at[2] and abs(mark[0] - at[0]) <= 4 and -11 <= mark[1] - at[1] <= 0):
            tries -= 1              # den faldt eller var gaaet fra markoeren, da knappen kom ned
        elif got is None:
            none += 1
            print(f'   intet: {me} stod {at}, klik {mark}, nu {now}, evne {g.byte("skill"):#x}, {g.byte("view_head", 20 + slot)} tilbage, markoer {g.word("curx")}, {g.byte("cury")}')
        else:
            who = g.register(0) & 255
            wait.append((g.frames() - begin) & 0xFFFF)
            hit += who == me
            wrong += who != me
            if who != me:
                after = g.lems()
                print(f"   en anden: {me} {now[me]} -> {after[me]}, men {who} {now[who]} -> {after[who]}")
        g.drop_stop(stop)
        g.resume()
        g.wait_frames(10)
    print(f"klik: {hit} af {tries} ramte den rigtige, {wrong} en anden, {none} ingen"
          + (f"; {statistics.mean(wait):.0f} billeder til trinnet (hoejst {max(wait)})" if wait else ""), flush=True)


def tast(g, antal):
    """To korte tryk paa pause: den skal vaere som foer."""
    good = 0
    for _ in range(antal):
        before = g.byte("paused")
        for _ in range(2):
            g.x("keydown", "space")
            time.sleep(0.02)
            g.wait_frames(3)
            g.x("keyup", "space")
            time.sleep(0.02)
            g.wait_frames(3)
        g.wait_frames(150)
        good += g.byte("paused") == before
        if g.byte("paused"):
            g.down("space")
            g.up("space")
            g.wait_frames(150)
    print(f"to tryk paa samme tast: {good} af {antal} gange talt som to", flush=True)


def track(g, press, release, name, frames=45):
    """Spritens sted i hvert billede, mens en retning holdes."""
    stop = g.stop_at("irq_kernal")
    at = []
    press()
    for n in range(frames):
        if g.until_stop(10) is None:
            raise Fejl("ingen afbrydelse")
        at.append(g.io(0xD000) | (g.io(0xD010) & 1) << 8)
    g.drop_stop(stop)
    g.resume()
    release()
    steps = [abs(b - a) for a, b in zip(at, at[1:])]
    first = next((i for i, s in enumerate(steps) if s), len(steps))
    steps = steps[first:]
    still = longest = 0
    for s in steps:
        still = 0 if s else still + 1
        longest = max(longest, still)
    print(f"{name}: {abs(at[-1] - at[0])} punkter paa {frames} billeder; stod stille hoejst {longest} billeder, sprang hoejst {max(steps, default=0)} punkter", flush=True)


def pil(g):
    for key in ("Right", "Left"):
        track(g, lambda: g.x("keydown", key), lambda: g.x("keyup", key), f"piletast {key}")
        g.wait_frames(30)


def joy(g):
    for key in ("KP_6", "KP_4"):
        track(g, lambda: g.x("keydown", key), lambda: g.x("keyup", key), f"joystick {key}")
        g.wait_frames(30)


def pause(g, antal):
    wait, steps = [], []
    for _ in range(antal):
        g.wait_frames(60)
        g.x("keydown", "space")
        # fra afbrydelsen har set tasten
        matrix = "kdown" if g.new else "ktap"
        while not g.byte(matrix, 4) & 0x80 and not g.byte("paused"):
            pass
        a = g.byte("fx_clock")
        n = g.seen(lambda: g.byte("paused"))
        g.wait_frames(100)
        if n is not None:
            wait.append(n)
            steps.append((g.byte("fx_clock") - a) & 255)
        g.x("keyup", "space")
        g.wait_frames(10)
        g.down("space")
        g.seen(lambda: not g.byte("paused"))
        g.up("space")
    if wait:
        print(f"pause: virker efter {statistics.mean(wait):.0f} billeder (hoejst {max(wait)}), trin imens {statistics.mean(steps):.1f} (hoejst {max(steps)})", flush=True)


def scroll(g):
    """Musen mod kanten: celler og billeder paa skaermen i loebet af tre sekunder."""
    right = g.word("view_cam_x") - g.byte("view_head", 28) < 10
    for x in ((319, 0) if right else (0, 319)):
        g.move(160, 80)
        g.wait_frames(40)
        g.move(x, 80, 0)
        stop = g.stop_at(0xD018, 2)
        at, times = [], []
        g.until_stop(20)
        begin = g.frames()
        while (g.frames() - begin) & 0xFFFF < 150:
            at.append(g.word("view_cam_x"))
            times.append(g.frames())
            g.until_stop(20)
        g.drop_stop(stop)
        g.resume()
        print(f"scroll mod {'hoejre' if x else 'venstre'}: {abs(at[-1] - at[0]) * 8} punkter paa {(times[-1] - times[0]) & 0xFFFF} billeder i {len(at) - 1} skridt", flush=True)


def check(what, good, more=""):
    print(("ok:   " if good else "FEJL: ") + what, more, flush=True)
    check.bad += not good


check.bad = 0


def valg(g):
    """Tasterne, og det, man kan under pause (kun den nye styring). Som paa pc'en slutter
    et evnevalg og et klik paa banen pausen; scroll og centrering goer ikke."""
    head = g.sym["view_head"]
    skills, count = g.read(head + 12, 8), lambda: g.read(head + 20, 8)
    tap = lambda *keys: ([g.down(k) for k in keys], [g.up(k) for k in reversed(keys)], g.wait_frames(60))
    has = [i for i in range(8) if skills[i] and count()[i]]
    for i in has:
        for keys in ((str(i + 1),), ("qweasdzx"[i],), ("Shift_L", f"F{i}") if i & 1 else (f"F{i + 1}",)):
            other = has[0] if i != has[0] else has[1]
            tap(str(other + 1))
            tap(*keys)
            check(f"{'+'.join(keys)} vaelger plads {i + 1}", g.byte("skill") == skills[i])
    tap(str(has[0] + 1))
    tap("plus")
    check("+ vaelger den naeste", g.byte("skill") == skills[has[1]])
    tap("minus")
    check("- vaelger den forrige", g.byte("skill") == skills[has[0]])
    for key, name in (("t", "fast"), ("f", "fan_mode"), ("l", "lock"), ("n", "muted")):
        now = g.byte(name)
        tap(key)
        there = g.byte(name)
        if key == "n":
            check("musikken er stille", g.word("tune_len") > 0 and g.byte("mhead") == g.byte("mtail"))
        tap(key)
        check(f"{key}: {name} til og fra", (there, g.byte(name)) == (not now, now), f"{now} {there} {g.byte(name)}")
    while len(found := list(lone(g.lems()))) < 3:
        g.wait_frames(20)
    tap("p")
    found = list(lone(g.lems()))
    check("p er pause", g.byte("paused") == 1)
    g.wait_frames(60)
    clock = g.byte("fx_clock")
    slot = has[1]
    g.move(slot * 32 + 16, 180, 6)
    g.x("mousedown", 1)
    n = g.seen(lambda: g.byte("skill") == skills[slot])
    g.x("mouseup", 1)
    check("spillet stod stille", clock == g.byte("fx_clock") or not g.byte("paused"))
    check("klik i panelet under pause vaelger og slutter pausen", n is not None and not g.byte("paused"), f"efter {n} billeder")
    while True:
        tap("p")
        found = list(lone(g.lems()))
        if found:
            break
        tap("p")
        g.wait_frames(20)
    lems, left = g.lems(), count()[slot]
    g.move(lems[found[0]][0], lems[found[0]][1] - 6)
    clock = g.byte("fx_clock")
    stop = g.stop_at("core_give")
    g.x("mousedown", 1)
    got = g.until_stop(20)
    who, there = g.register(0) & 255, g.byte("fx_clock")
    g.drop_stop(stop)
    g.resume()
    g.x("mouseup", 1)
    g.wait_frames(60)
    check("klik under pause giver figuren evnen med det samme og slutter pausen",
          got is not None and who == found[0] and there == clock and not g.byte("paused") and count()[slot] >= left - 1,
          f"{found[0]} {who}, {left} -> {count()[slot]}")
    tap("p")
    clock = g.byte("fx_clock")
    before = g.word("view_cam_x")
    right = before - g.byte("view_head", 28) < 10
    g.move(319 if right else 0, 80, 0)
    n = g.seen(lambda: g.word("view_cam_x") != before)
    check("scroll under pause", n is not None, f"efter {n} billeder")
    g.move(160, 80)
    g.wait_frames(60)
    before = g.word("view_cam_x")
    g.move(200 if right else 120, 80)
    g.x("mousedown", 3)
    g.wait_frames(6)
    g.x("mouseup", 3)
    g.wait_frames(60)
    check("hoejre knap centrerer", g.word("view_cam_x") - before == (5 if right else -5), f"{before} -> {g.word('view_cam_x')}")
    check("spillet stod stille imens", g.byte("fx_clock") == clock and g.byte("paused"))
    tap("Escape")                   # RUN/STOP: hovedmenuen
    for _ in range(100):
        if not g.byte("state") and not g.byte("redraw") and g.byte("spr_on"):
            break
        g.wait_frames(20)
    check("RUN/STOP gaar til hovedmenuen", g.byte("state") == 0 and g.byte("screen") == 0)


def kant(g):
    """Markoeren parkeret i bunden, hvor banen ikke kan scrolles laengere: spillet maa ikke gaa langsommere."""
    def trin():
        clock = g.byte("fx_clock")
        begin = g.frames()
        g.wait_frames(500)
        return ((g.byte("fx_clock") - clock) & 255) * 500 / ((g.frames() - begin) & 0xFFFF)
    g.move(160, 199, 0)
    g.wait_frames(150)
    edge = trin()
    g.move(160, 170)
    g.wait_frames(100)
    mid = trin()
    edge2 = (g.move(160, 199, 0), g.wait_frames(100), trin())[2]
    print(f"trin paa 500 billeder: {edge:.0f} og {edge2:.0f} ved bunden, {mid:.0f} ellers", flush=True)


def holdt(g):
    """Viften, to hurtige klik til kernen, og taster, mens joysticket holdes."""
    skills = g.read(g.sym["view_head"] + 12, 8)
    tap = lambda k: (g.down(k), g.up(k), g.wait_frames(60))
    tap("f")
    g.move(160, 20)
    g.x("mousedown", 1)
    n = g.seen(lambda: g.byte("fan") > 2, 600)
    g.x("mouseup", 1)
    check("viften blaeser, mens knappen holdes", n is not None)
    check("og falder igen", g.seen(lambda: g.byte("fan") == 0, 900) is not None)
    # hurtige klik: kernen skal se knappen gaa ned lige saa mange gange. Alle trin ses, for
    # xdotool klikker selv, mens maskinen gaar fra standsested til standsested
    stop = g.stop_at("take_mouse")
    keys, head = [], g.byte("ev_head")
    clicks = subprocess.Popen(["xdotool"] + "mousedown 1 sleep 0.05 mouseup 1 sleep 0.05".split() * 4, env=g.env)
    more = 24
    while more:
        g.until_stop(20)
        keys.append(g.byte("kmouse_keys") & 1)
        more -= clicks.poll() is not None
    pressed = (g.byte("ev_head") - head) & 15
    g.drop_stop(stop)
    g.resume()
    tap("f")
    check("hurtige klik naar alle kernen", pressed > 1 and "".join(map(str, [0] + keys)).count("01") == pressed, f"{pressed} tryk, {keys}")
    before = g.word("curx")          # 5 og 6 deler kolonne med venstre
    g.x("keydown", "KP_4")
    g.wait_frames(10)
    tap("4")
    tap("1")
    one = g.byte("skill") == skills[0]
    tap("4")
    moved = g.word("curx") != before
    g.x("keyup", "KP_4")
    check("evnevalg, mens joysticket holdes", one and g.byte("skill") == skills[3] and moved)


def forlad(g):
    """Pil-tilbage begynder forfra, og DEL giver op."""
    # tasten paa VICE's danske tastatur (gtk3_sym_da)
    g.down("onehalf")
    n = g.seen(lambda: g.byte("core_state", 8) < 10, 3000)
    g.up("onehalf")
    check("venstrepil begynder forfra", n is not None and g.byte("state") != 0)
    g.wait_frames(1500)
    g.down("BackSpace")
    n = g.seen(lambda: not g.byte("state"), 600)
    g.up("BackSpace")
    g.wait_frames(200)
    check("DEL giver op og viser resultatet", n is not None and g.byte("screen") == 3)


def main():
    a = sys.argv[1:]
    def opt(name, default):
        if name in a:
            i = a.index(name)
            v = a[i + 1]
            del a[i:i + 2]
            return v
        return default
    kun = opt("--kun", "klik,tast,pil,pause").split(",")
    antal = int(opt("--antal", "10"))
    bane = int(a[0]) if a else 11
    with Styring(bane, extra=("-joydev2", "1")) as g:
        g.begin()
        if "pil" in kun:
            pil(g)
        if "joy" in kun:
            joy(g)
        if "scroll" in kun:
            scroll(g)
        if "klik" in kun:
            klik(g, antal)
        if "tast" in kun:
            tast(g, antal)
        if "pause" in kun:
            pause(g, antal)
        if "kant" in kun:
            kant(g)
        if "holdt" in kun:
            holdt(g)
        if "forlad" in kun:
            forlad(g)
        if "valg" in kun:
            valg(g)
    if "port2" in kun:              # musen i port 2, joystick i port 1
        with Styring(bane, extra=("-controlport1device", "1", "-controlport2device", "3", "-joydev1", "1")) as g:
            g.begin(5)
            check("musen er fundet i port 2", g.byte("mport") == 0x80)
            g.move(100, 60)
            check("den flytter sigtekornet", True)
            joy(g)
            g.move(16, 180, 6)
            g.x("mousedown", 1)
            n = g.seen(lambda: g.byte("skill") == g.read(g.sym["view_head"] + 12)[0])
            g.x("mouseup", 1)
            check("venstre knap", n is not None)
    if "uden" in kun:               # ingen mus, joystick i port 1
        with Styring(bane, mus=False, extra=("-controlport1device", "1", "-joydev1", "1")) as g:
            g.begin(5)
            joy(g)
            check("ingen mus er fundet", g.byte("mport") == 0)
            g.x("keydown", "KP_0")
            check("fire i port 1", g.seen(lambda: g.byte("buttons") & 0x10) is not None)
            g.x("keyup", "KP_0")
    if check.bad:
        sys.exit(1)


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Fejl, genstart og gem i det rigtige spil (build/l2c64.prg), skjult i VICE:

    python3 test/robust.py MAPPE [proeve ...] [bane ...]     (uden navn: dem alle)

  reu         REU'en i alle stoerrelser og ingen: beskeden, og at det, der laa der, er uroert
  uden        ingen datafiler, intet drev; de laegges paa plads, og en tast proever igen
  filer       en bane, der mangler, en halv fil og et skaermbillede, der mangler
  bygning     en bane med en anden prg's overlay
  haeng       drevet (VICE's mappe) forsvinder midt i en bane
  kernal      en 1541 slukkes midt i KERNAL's haandtryk
  gem         skrivebeskyttet mappe, intet drev, skrivebeskyttet og fuld D64
  genstart    R giver noejagtig samme REU-billede og samme forloeb som en frisk bane
  forlad      M viser resultatet, og R kraever to tryk, naar nogen er reddet

Skaermbillederne kommer i MAPPE. Tilstande laeses og klik skrives gennem VICE's
monitor (kun denne maskine). Kraever build.sh, pack.py, VICE_ROMS, xvfb og c1541."""
import os
import pathlib
import random
import re
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor

C64 = pathlib.Path(__file__).resolve().parent.parent
MOS = pathlib.Path(os.environ.get("MOS", pathlib.Path.home() / "tools/llvm-mos"))
ROMS = pathlib.Path(os.environ.get("VICE_ROMS") or sys.exit("set VICE_ROMS to the folder with the C64 ROMs (kernal-901227-03.bin, basic-901226-01.bin, chargen-901225-01.bin)"))
PRG = C64 / "build/l2c64.prg"
LEVEL = 512 * 1024
CYCLES = 985248                         # pr. sekund (PAL)


def symbols(prg):
    found = {}
    for line in subprocess.run([MOS / "bin/llvm-nm", f"{prg}.elf"], capture_output=True, text=True, check=True).stdout.splitlines():
        f = line.split()
        if len(f) == 3:
            found.setdefault(f[2], int(f[0], 16))
    return found


class Vice:
    """folder: mappen som drev 8; reu: KB (0 = ingen); start: REU'ens indhold; more: flere valg."""

    def __init__(self, out, folder=None, reu=16384, start=None, more=(), prg=PRG, keep=None):
        self.out, self.sym, self.keep = out, symbols(prg), keep
        self.tmp = pathlib.Path(tempfile.mkdtemp(prefix="robust"))
        (self.tmp / "C64").mkdir()
        for f in ("kernal-901227-03.bin", "basic-901226-01.bin", "chargen-901225-01.bin"):
            shutil.copy(ROMS / f, self.tmp / "C64" / f)
        args = ["+reu"]
        if reu:
            image = self.tmp / "start.reu"
            image.write_bytes(start if start is not None else menu_image())
            args = ["-reu", "-reusize", str(reu), "-reuimage", image] + (["-reuimagerw"] if keep else [])
        self.image = self.tmp / "start.reu"
        if folder:
            args += ["-device8", "1", "-fs8", folder, "+drive8truedrive", "-virtualdev8"]
        with socket.socket() as s:
            s.bind(("127.0.0.1", 0))
            self.port = s.getsockname()[1]
        env = {k: v for k, v in os.environ.items() if k != "WAYLAND_DISPLAY"} | {"GDK_BACKEND": "x11"}
        self.log = open(self.tmp / "log", "wb")
        self.p = subprocess.Popen(
            ["xvfb-run", "-a", "x64sc", "-default", "-directory", f"{self.tmp}:$$", "-warp", "+sound", *args,
             "-remotemonitor", "-remotemonitoraddress", f"ip4://127.0.0.1:{self.port}", "-autostartprgmode", "1",
             *more, "-autostart", prg],
            env=env, stdout=self.log, stderr=self.log, start_new_session=True)
        time.sleep(2)

    def __enter__(self):
        return self

    def __exit__(self, *_):
        try:
            os.killpg(self.p.pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
        self.p.wait()
        shutil.rmtree(self.tmp, ignore_errors=True)

    def monitor(self, *commands, stay=False):
        for _ in range(8):
            try:
                return self.once(commands, stay)
            except (TimeoutError, ConnectionResetError):
                pass
        raise RuntimeError("VICE's monitor svarer ikke")

    def once(self, commands, stay):
        end = time.time() + 240
        while True:
            try:
                s = socket.create_connection(("127.0.0.1", self.port), 5)
                break
            except OSError:
                if time.time() > end or self.p.poll() is not None:
                    raise RuntimeError("VICE svarer ikke")
                time.sleep(0.3)
        s.settimeout(8)
        text = b""
        for c in ("~ $1234", *commands):
            answer = b""
            s.sendall(c.encode() + b"\n")
            while not re.search((rb"4660.*" if c[0] == "~" else b"") + rb"\(C:\$[0-9a-f]{4}\) $", answer, re.S):
                piece = s.recv(65536)
                if not piece:
                    raise ConnectionResetError
                answer += piece
            text += answer
        if not stay:
            s.sendall(b"x\n")
        s.close()
        return text.decode("latin1")

    def read(self, at, n=1):
        at = self.sym[at] if isinstance(at, str) else at
        text = self.monitor(f"m {at:04x} {at + n - 1:04x}")
        # hoejst 16 paa en linje: tegnene bagefter kan ligne tal
        return [int(b, 16) for line in re.findall(r">C:[0-9a-f]{4}((?:\s+[0-9a-f]{2}\b)+)", text) for b in line.split()[:16]][:n]

    def write(self, *pairs):
        self.monitor(*(f"> {self.sym[at] if isinstance(at, str) else at:04x} " + " ".join(f"{b:02x}" for b in data) for at, data in pairs))

    def shot(self, name):
        self.monitor(f'scrsh "{self.out / name}.png" 2')

    def wait(self, what, test, seconds=120):
        end = time.time() + seconds
        while not test():
            if time.time() > end or self.p.poll() is not None:
                self.shot(f"FEJL-{what.replace(' ', '-')}")
                raise RuntimeError(f"naaede ikke: {what}; paa skaermen:\n{self.text()}")
            time.sleep(0.2)

    def text(self):
        """Tekstskaermen."""
        def char(c):
            c &= 0x7F
            return chr(c + 64) if 1 <= c <= 26 else chr(c) if 32 <= c < 64 else "/" if c == 47 else " "
        rows = self.read(0x0400, 1000)
        return "\n".join(filter(None, ("".join(map(char, rows[i:i + 40])).rstrip() for i in range(0, 1000, 40))))

    # ---- spillets tilstande ----
    def front(self, n):
        return self.read("state")[0] == 0 and self.read("front_in")[0] == 1 and self.read("screen")[0] == n \
            and self.read("redraw")[0] == 0 and self.read(0xD011)[0] & 0x30 == 0x30

    def playing(self):
        return self.read("state")[0] != 0 and self.read("starting")[0] == 0 and self.read("front_in")[0] == 0 and self.read("core_active")[0] > 2

    def message(self):
        """Beskeden er fremme: text-tilstand og teksten nederst."""
        return self.read(0xD011)[0] & 0x7F == 0x1B and self.read(0xD018)[0] & 0xF0 == 0x10 and "ANY KEY" in self.text()

    def click(self, x, y):
        self.write(("curx", [x & 255, x >> 8]), ("cury", [y]), ("mouse_click", [0x10]))

    def tap(self, action):
        """En handling i trykkoeen, som tastetabellen i irq.s laegger den: 13 = R, 15 = M."""
        head = self.read("ev_head")[0]
        self.write(("mouse_click", [0]), (self.sym["ev_kind"] + head, [action]), ("ev_head", [head + 1 & 15]))

    def answer(self, value):
        """Svarer paa beskeden: 1 = proev igen, 2 = opgiv. steady() giver det og saa 0 (sluppet)."""
        self.write(("steady", [0xA9, value, 0x60]))
        self.wait("beskeden er vaek", lambda: self.read(0xD011)[0] & 0x7F == 0x0B)
        self.write(("steady", [0xA9, 0, 0x60]))

    def type(self, key):
        """En rigtig tast i VICE's eget vindue (den skjulte skaerm)."""
        env = dict(os.environ)
        for pid in subprocess.run(["pgrep", "-s", str(self.p.pid), "x64sc"], capture_output=True, text=True).stdout.split():
            for item in pathlib.Path(f"/proc/{pid}/environ").read_bytes().split(b"\0"):
                if item.startswith((b"DISPLAY=", b"XAUTHORITY=")):
                    name, value = item.decode().split("=", 1)
                    env[name] = value
        assert env.get("DISPLAY") not in (None, "", os.environ.get("DISPLAY")), "ikke vores egen skaerm"
        window = subprocess.run(["xdotool", "search", "--name", "VICE"], env=env, capture_output=True, text=True).stdout.split()
        subprocess.run(["xdotool", "windowfocus", window[-1]], env=env)
        subprocess.run(["xdotool", "keydown", key], env=env, check=True)
        time.sleep(0.5)
        subprocess.run(["xdotool", "keyup", key], env=env, check=True)

    def leave_level(self):
        """M: et tryk kan falde mellem spillets laesning og nulstilling, saa proev igen."""
        for _ in range(20):
            self.tap(15)
            time.sleep(1)
            if self.read("state")[0] == 0:
                break
        self.wait("resultatet", lambda: self.front(3))

    def open_level(self, n):
        self.write(("level_no", [n]), ("tribe", [n // 10]), ("screen", [2]), ("redraw", [1]))
        self.wait(f"forhaandsvisningen af bane {n + 1}", lambda: self.front(2))

    def quit(self):
        """Slutter VICE paent, saa REU'en bliver skrevet, og giver den."""
        try:
            self.monitor("quit", stay=True)
        except (RuntimeError, TimeoutError, ConnectionResetError, BrokenPipeError):
            pass
        self.p.wait(30)
        return self.image.read_bytes()


# ---------- proeverne ----------
sys.path.insert(0, str(C64))
import image as reu_image  # noqa: E402
import pack  # noqa: E402

SLOT_1 = pack.TUNES[1]                  # anden stammes melodi: (REU-adresse, laengde)


def menu_image():
    return bytes(reu_image.start_image())       # hovedmenuen uden intro


def data(tmp, without=()):
    """En kopi af datamappen, uden de filer, der begynder med et af navnene."""
    folder = pathlib.Path(tmp) / "l2data"
    shutil.copytree(C64 / "build/l2data", folder, ignore=lambda d, names: [n for n in names if n == "lemmings2.sav" or n.startswith(tuple(without) or "?")])
    return folder


def check(ok, what):
    print(("ok:   " if ok else "FEJL: ") + what, flush=True)
    failures.extend([] if ok else [what])


failures = []


def size_of(kb):
    return "NONE" if not kb else f"{kb} KB" if kb < 1024 else f"{kb // 1024} MB"


def test_reu(out):
    for kb in (0, 128, 256, 512, 1024, 2048, 4096, 8192, 16384):
        # uden datafiler naar 16 MB naeste besked; det, der laa i REU'en, skal staa der endnu
        start = bytearray(os.urandom(kb * 1024))
        with Vice(out, reu=kb, start=start, keep=bool(kb), more=("-drive8type", "0")) as v:
            if kb < 16384:
                v.wait("beskeden om REU'en", lambda: "TRY AGAIN" in v.text())
                found = re.search(r"FOUND: +(.*)", v.text())[1]
                v.shot(f"reu-{kb}")
                check(found == size_of(kb), f"REU {kb} KB: fundet {found}")
                v.monitor('keybuf " "')         # en tast proever igen: samme svar
                time.sleep(1)
                check(size_of(kb) in v.text() and "NOT" not in v.text(), f"REU {kb} KB: stadig beskeden efter en tast")
            else:
                v.wait("naeste besked", v.message)
                check(True, "REU 16384 KB er nok")
            if kb:
                after = v.quit()
                banks = [b for b in (0, 1, 2, 4, 8, 16, 32, 64, 128) if b * 65536 < len(start)]
                wrong = [b for b in banks if after[b * 65536 + 0xFFF0] != start[b * 65536 + 0xFFF0]]
                check(not wrong, f"REU {kb} KB: indholdet er uroert")
                if kb < 16384:
                    check(after == start, f"REU {kb} KB: hele REU'en er uroert")
    # REU'en rettes i menuen, mens beskeden staar der
    with Vice(out, reu=512, start=bytes(512 * 1024), more=("-drive8type", "0")) as v:
        v.wait("beskeden om REU'en", lambda: "TRY AGAIN" in v.text())
        v.monitor('resourceset "REUfilename" ""', 'resourceset "REUsize" "16384"')
        v.monitor('keybuf " "')
        v.wait("fortsaetter med 16 MB", v.message)
        check(True, "REU'en rettet undervejs: en tast, og spillet gaar videre")


def says(v, *words):
    text = " ".join(v.text().split())
    missing = [w for w in words if w not in text]
    check(not missing, f"beskeden siger {words}" + (f"; i stedet: {text}" if missing else ""))


def test_uden(out):
    with Vice(out, more=("-drive8type", "0")) as v:
        v.wait("beskeden", v.message)
        v.shot("uden-drev")
        says(v, "THE GAME DATA WAS NOT FOUND", "NO COMMAND INTERFACE", "THERE IS NO DRIVE 8.")
    with Vice(out) as v:                    # en 1541 uden diskette
        v.wait("beskeden", v.message)
        v.shot("uden-diskette")
        says(v, "NO GAME DATA IN DRIVE 8.", "THE DRIVE SAYS: 7")
    with tempfile.TemporaryDirectory() as tmp:
        folder = pathlib.Path(tmp) / "l2data"
        folder.mkdir()
        with Vice(out, folder) as v:
            v.wait("beskeden", v.message)
            v.shot("uden-filer")
            says(v, "NO GAME DATA IN DRIVE 8.", "L2DATA AS DRIVE 8", "TRY AGAIN")
            shutil.rmtree(folder)
            data(tmp)
            for _ in range(10):         # paa en travl maskine kan et kort tryk blive vaek
                v.type("Return")
                time.sleep(3)
                if not v.message():
                    break
            v.wait("hovedmenuen, da filerne kom", lambda: v.front(0))
            v.shot("uden-filer-lagt-paa-plads")
            check(True, "en rigtig tast proever igen, og hovedmenuen kommer")


def test_filer(out):
    with tempfile.TemporaryDirectory() as tmp:
        folder = data(tmp)
        v_ok = C64 / "build/l2data"
        (folder / "01/00b000").unlink()             # bane 12
        with Vice(out, folder) as v:
            v.wait("hovedmenuen", lambda: v.front(0))
            v.open_level(10)
            v.click(100, 100)
            v.wait("bane 11", v.playing, 200)
            v.leave_level()
            v.open_level(11)
            v.click(100, 100)
            v.wait("beskeden om bane 12", v.message)
            v.shot("filer-mangler")
            says(v, "THE FILE L2DATA/01/00B000 IS MISSING", "THE DRIVE SAYS: 62", "GO ON WITHOUT")
            v.type("Escape")                        # RUN/STOP, tasten selv
            v.wait("forhaandsvisningen igen", lambda: v.front(2))
            v.shot("filer-opgivet")
            check(v.read("state")[0] == 0, "den forrige bane spilles ikke i stedet")
            shutil.copy(v_ok / "01/00b000", folder / "01/00b000")
            half = (v_ok / "01/00b003").read_bytes()
            (folder / "01/00b003").write_bytes(half[:len(half) // 2])
            v.click(100, 100)
            v.wait("beskeden om den halve fil", v.message)
            v.shot("filer-halv")
            says(v, "THE FILE L2DATA/01/00B003 IS DAMAGED")
            (folder / "01/00b003").write_bytes(half)
            v.answer(1)
            v.wait("bane 12", v.playing, 200)
            check(v.read("level")[0] == 11, "efter et nyt forsoeg spilles bane 12")
            v.shot("filer-bane12")
            v.leave_level()
            blocks = [p for p in folder.glob("4?/2*")]
            for p in blocks:
                p.unlink()
            v.click(0xD0, 0xA0)
            v.wait("hovedmenuen", lambda: v.front(0))
            v.click(30, 150)                        # kortet er ikke hentet endnu
            v.wait("beskeden om skaermbilledet", v.message)
            v.shot("filer-skaermbillede")
            says(v, "IS MISSING", "TRY AGAIN")
            check("GO ON" not in v.text(), "skaermbilleder kan ikke undvaeres")
            for p in blocks:
                shutil.copy(v_ok / p.relative_to(folder), p)
            before = v.read("front_hidden")
            v.answer(1)
            v.wait("kortet", lambda: v.front(1) and v.read("front_hidden") != before)   # tegnet og skiftet frem
            v.shot("filer-kortet")


def test_bygning(out):
    with tempfile.TemporaryDirectory() as tmp:
        folder = data(tmp)
        image = bytearray((C64 / "build/reu10.reu").read_bytes())
        assert image[0x3C000:0x3C004] == b"L2OV"
        for i in range(4, 10):
            image[0x3C000 + i] ^= 0x55
        for name, content in pack.group((10, 0, bytes(image))):
            (folder / "01" / name).write_bytes(content)
        with Vice(out, folder) as v:
            v.wait("hovedmenuen", lambda: v.front(0))
            v.open_level(10)
            v.click(100, 100)
            v.wait("beskeden", v.message)
            v.shot("bygning")
            says(v, "ANOTHER VERSION OF THE PROGRAM", "PRESS FIRE OR ANY KEY")
            v.answer(1)
            v.wait("forhaandsvisningen igen", lambda: v.front(2))
            v.open_level(11)
            v.click(100, 100)
            v.wait("bane 12", v.playing, 200)
            check(True, "en anden bane kan spilles bagefter")


def test_haeng(out):
    with tempfile.TemporaryDirectory() as tmp:
        folder = data(tmp)
        with Vice(out, folder) as v:
            v.wait("hovedmenuen", lambda: v.front(0))
            hits = 0
            for turn in range(8):
                if hits == 3:
                    break
                v.open_level(10)
                v.click(100, 100)
                off = 'resourceset "VirtualDevice8" "0"', 'resourceset "Drive8Type" "0"'
                on = 'resourceset "Drive8Type" "1542"', 'resourceset "VirtualDevice8" "1"'
                while True:         # drevet vaek, naar programmet er midt i kio.s eller KERNAL
                    text = v.monitor("r", *off)
                    pc = int(re.search(r"\.;([0-9a-f]{4})", text)[1], 16)
                    if (v.sym["kread"] <= pc < 0xD000 or 0xE000 <= pc < 0xFF00) and v.read("state")[0]:
                        break
                    if v.message():     # det korte blik uden drev var nok
                        break
                    v.monitor(*on)
                    if v.playing():
                        break
                if v.playing():         # hentet, foer drevet kunne fjernes: en gang til
                    v.leave_level()
                    v.write(("load_kept", [0]))
                    continue
                hits += 1
                v.wait("beskeden", v.message)
                v.shot(f"haeng-{turn}")
                print(f"   drevet forsvandt ved ${pc:04x}")
                says(v, "NO ANSWER FROM DRIVE 8")
                v.monitor(*on)
                v.answer(1)
                v.wait("banen eller forhaandsvisningen", lambda: v.playing() or v.front(2), 200)
                if not v.playing():     # drevet forsvandt, foer klikket var brugt
                    v.click(100, 100)
                    v.wait("banen", v.playing, 200)
                check(True, "drevet kom igen, og banen spiller")
                v.leave_level()
                v.write(("load_kept", [0]))         # hent den igen
            check(hits, f"drevet blev fjernet midt i hentningen {hits} gange")


def test_kernal(out):
    """Et rigtigt drev (hele 1541'eren efterlignet) slukkes midt i KERNAL's haandtryk."""
    with tempfile.TemporaryDirectory() as tmp:
        disk = pathlib.Path(tmp) / "gem.d64"
        subprocess.run(["c1541", "-format", "gem,01", "d64", disk], check=True, stdout=subprocess.DEVNULL)
        start = reu_image.image(10)
        start[0x7F053:0x7F055] = b"\xb5\xff"
        with Vice(out, start=start, more=["-8", disk, "-drive8truedrive"]) as v:
            v.wait("hovedmenuen", lambda: v.front(0))
            for turn in range(4):
                v.wait("hovedmenuen", lambda: v.front(0))
                v.write(("mouse_click", [0]))
                v.click(270, 185)
                for _ in range(turn * 2):
                    v.monitor("r")
                end = time.time() + 30
                while time.time() < end:
                    text = v.monitor("r", 'resourceset "Drive8Type" "0"')
                    pc = int(re.search(r"\.;([0-9a-f]{4})", text)[1], 16)
                    if 0xED00 <= pc < 0xEEB3:
                        break
                    v.monitor('resourceset "Drive8Type" "1542"')
                before = v.monitor("stopwatch")
                v.wait("beskeden", v.message)
                took = [int(re.findall(r"\d{4,}", t)[-1]) for t in (before, v.monitor("stopwatch"))]
                v.shot(f"kernal-{turn}")
                print(f"   slukket ved ${pc:04x}; beskeden kom efter hoejst {(took[1] - took[0]) / CYCLES:.0f} s")
                says(v, "NOT SAVED")
                v.monitor('resourceset "Drive8Type" "1542"', f'attach "{disk}" 8')
                time.sleep(1)
                for _ in range(6):          # en 1541, der lige er taendt, melder 74 nogle sekunder
                    v.answer(1)
                    v.wait("hovedmenuen efter et nyt forsoeg", lambda: v.front(0) or v.message())
                    if v.front(0):
                        break
                    time.sleep(3)
                time.sleep(3)
            listing, end = "", time.time() + 60
            while "lemmings2.sav" not in listing and time.time() < end:
                time.sleep(2)
                listing = subprocess.run(["c1541", disk, "-list"], capture_output=True, text=True).stdout
        check("lemmings2.sav" in listing, "drevet taendt igen: fremgangen kom paa disketten")


def finish(v, saved):
    """Banen slutter med saa mange reddet."""
    v.write((v.sym["status"] + 4, [saved]), (v.sym["status"] + 8, [1]), (v.sym["core_state"] + 16, [1]))
    v.wait("resultatet", lambda: v.front(3) or v.message())


def save_button(v):
    v.write(("mouse_click", [0]), ("screen", [0]), ("redraw", [1]))
    v.wait("hovedmenuen", lambda: v.front(0))
    v.click(270, 185)
    time.sleep(1)


def test_gem(out):
    with tempfile.TemporaryDirectory() as tmp:
        folder = data(tmp)
        sav = folder / "lemmings2.sav"
        with Vice(out, folder) as v:
            v.wait("hovedmenuen", lambda: v.front(0))
            v.open_level(10)
            v.shot("gem-forhaandsvisning")
            v.click(100, 100)
            v.wait("bane 11", v.playing, 200)
            folder.chmod(0o555)
            finish(v, 45)
            v.wait("beskeden efter en vunden bane", v.message)
            v.shot("gem-skrivebeskyttet")
            says(v, "YOUR PROGRESS IS NOT SAVED", "THE DRIVE SAYS")
            check(not sav.exists(), "der er ingen fil")
            v.answer(2)
            v.wait("resultatet", lambda: v.front(3))
            v.shot("gem-resultatet-bagefter")
            save_button(v)
            v.shot("gem-knappen-fejler")
            check(not v.message() and not sav.exists(), "SAVE: samme fejl giver menuens korte besked")
            folder.chmod(0o755)
            save_button(v)
            v.shot("gem-knappen-virker")
            check(sav.exists() and sav.stat().st_size == 488, "SAVE skriver filen, naar den kan")
            before = sav.read_bytes()
            v.monitor('resourceset "VirtualDevice8" "0"', 'resourceset "Drive8Type" "0"')
            save_button(v)
            v.wait("beskeden uden drev", v.message)
            v.shot("gem-uden-drev")
            says(v, "THE DRIVE DOES NOT ANSWER")
            v.monitor('resourceset "Drive8Type" "1542"', 'resourceset "VirtualDevice8" "1"')
            v.answer(1)
            v.wait("hovedmenuen", lambda: v.front(0))
            time.sleep(1)
            check(sav.read_bytes() == before, "prøv igen: samme fremgang staar i filen")
    # en rigtig diskette: spillet ligger i REU'en, kun fremgangen paa drevet
    with tempfile.TemporaryDirectory() as tmp:
        disk = pathlib.Path(tmp) / "gem.d64"
        big = pathlib.Path(tmp) / "fyld"
        big.write_bytes(bytes(168500))
        for kind, words in (("skrivebeskyttet", "WRITE PROTECT ON"), ("fuld", "THE DRIVE SAYS: 6"), ("tom", None)):
            subprocess.run(["c1541", "-format", "gem,01", "d64", disk, *(["-write", big, "fyld"] if kind == "fuld" else [])],
                           check=True, stdout=subprocess.DEVNULL)
            start = reu_image.image(10)
            start[0x7F053:0x7F055] = b"\xb5\xff"     # hovedmenuen
            more = ["-8", disk, "-drive8truedrive"] + (["-attach8ro"] if kind == "skrivebeskyttet" else [])
            with Vice(out, start=start, more=more) as v:
                v.wait("hovedmenuen", lambda: v.front(0))
                save_button(v)
                if words:
                    v.wait("beskeden", v.message)
                    v.shot(f"gem-d64-{kind}")
                    says(v, "NOT SAVED", words)
                else:
                    time.sleep(5)
                    v.wait("hovedmenuen", lambda: v.front(0))
                    v.shot("gem-d64-gemt")
                    listing = subprocess.run(["c1541", disk, "-list"], capture_output=True, text=True).stdout
                    check("lemmings2.sav" in listing, "gemt paa en D64 (1541)")


# det, start.c (parts) laegger tilbage ved genstart: (start, laengde) i banens billede
KEPT = [(0x1EC00, 0x7B00), (0x7B600, 0x1A00), (0x54000, 0x800), (0x5A800, 0x400), (0x5B000, 0xA00), (0x40000, 0x9C00), (0x32000, 0xA000)]
# farveplanerne 0-3 aendrer kernen ogsaa (indtil agent/fart er flettet ind), men intet laeser dem
UNREAD = 0x1EC00
PASSES = 400
# foerste bane, reb, haeldere, gynger og kanoner m.m.: nummer fra 0
RESTART = (0, 10, 12, 45, 70, 95, 100)


class Session:
    """Een forbindelse til monitoren, der holdes aaben: uden den aabner VICE sin egen, naar et
    brudpunkt naas."""

    def __init__(self, v):
        v.monitor("r")                          # vaagen?
        self.s = socket.create_connection(("127.0.0.1", v.port), 5)
        self.s.settimeout(1200)
        self.v = v
        self.s.sendall(b"~ $1234\n")
        self.until(rb"4660.*\(C:\$[0-9a-f]{4}\) $")

    def until(self, pattern):
        text = b""
        while not re.search(pattern, text, re.S):
            piece = self.s.recv(65536)
            if not piece:
                raise RuntimeError("monitoren lukkede")
            text += piece
        return text.decode("latin1")

    def do(self, command):
        self.s.sendall(command.encode() + b"\n")
        return self.until(rb"\(C:\$[0-9a-f]{4}\) $")

    def run_to(self, name, skip=0):
        at = self.v.sym[name]
        number = re.search(r"(?:BREAK|#|:)\s*(\d+)", self.do(f"break exec {at:04x}"))[1]
        if skip:
            self.do(f"ignore {number} {skip:x}")
        self.s.sendall(b"x\n")
        self.until(rb"\(C:\$%04x\) $" % at)
        self.do(f"del {number}")

    def read(self, name, n):
        at = self.v.sym[name]
        text = self.do(f"m {at:04x} {at + n - 1:04x}")
        return [int(b, 16) for line in re.findall(r">C:[0-9a-f]{4}((?:\s+[0-9a-f]{2}\b)+)", text) for b in line.split()[:16]][:n]

    def tap(self, action):
        head = self.read("ev_head", 1)[0]
        self.do(f"> {self.v.sym['ev_kind'] + head:04x} {action:02x}")
        self.do(f"> {self.v.sym['ev_head']:04x} {head + 1 & 15:02x}")

    def leave(self):
        self.s.sendall(b"x\n")
        self.s.close()

    def quit(self):
        self.s.sendall(b"quit\n")
        self.v.p.wait(60)
        self.s.close()
        return self.v.image.read_bytes()


def play_about(v, seed):
    """Tilfaeldige evner til tilfaeldige figurer og klik paa banen, saa jord og objekter aendres."""
    pick = random.Random(seed)
    word = lambda at: int.from_bytes(bytes(v.read(at, 2)), "little")
    for i in range(40):
        if v.read("state")[0] == 0:
            raise RuntimeError(f"banen sluttede undervejs (trin {i}, kerne {v.read('core_state', 12)}, status {v.read('status', 12)})")
        if i >= 10 and v.read("core_state", 4)[3] == 0:     # warp er hurtig paa en ledig maskine: under et minut tilbage
            break
        v.click(pick.randrange(8) * 32 + 16, 175)
        time.sleep(0.1)
        n = v.read("core_state", 9)[8]
        lem = v.read(v.sym["lems"] + 16 * pick.randrange(max(n, 1)), 16)
        x = (lem[0] | lem[1] << 8) - 8 * word("view_cam_x")
        y = lem[2] - 8 * word("view_cam_y") - 5
        if 0 <= x < 320 and 0 <= y < 160:
            v.click(x, y)
        else:
            v.click(pick.randrange(40, 280), pick.randrange(20, 150))
        time.sleep(0.1)


def restart_run(out, level, how, passes, seed):
    """Banen startes, og efter passes trin uden styring: (REU'en, figurerne og kernens tilstand).
    how: "frisk" fra filerne, "R" genstartet efter noget spil, "spillet" uden genstart.
    seed: hvilken tilfaeldig plan der spilles (play_about)."""
    with Vice(out, C64 / "build/l2data", keep=True) as v:
        v.wait("hovedmenuen", lambda: v.front(0))
        v.open_level(level)
        v.click(100, 100)
        v.wait(f"bane {level + 1}", v.playing, 200)
        if how != "frisk":
            play_about(v, seed)
        m = Session(v)
        if how != "spillet":
            m.do(f"> {v.sym['status'] + 4:04x} 00")     # ingen reddet: eet tryk er nok
            if how == "frisk":
                m.do(f"> {v.sym['load_kept']:04x} 00")
            m.do(f"> {v.sym['mouse_click']:04x} 00")
            m.tap(13)
            m.do("stopwatch reset")
            m.run_to("swap_front")          # genstarten begynder; foer det koerte hovedloekkens omgang ud
            waited = int(re.findall(r"\d+", m.do("stopwatch"))[0])
            m.run_to("start_core")
            m.run_to("core_pass")           # billedet er fremme (main.c), og det foerste trin begynder
            shown = int(re.findall(r"\d+", m.do("stopwatch"))[0])
            if passes:
                m.run_to("core_pass", passes - 1)
        state = [m.read(n, k) for n, k in (("lems", 1600), ("core_state", 32), ("status", 12))]
        if how == "R" and not passes:
            check(shown - waited < CYCLES, f"bane {level + 1}: genstarten til billedet {(shown - waited) / CYCLES:.2f} s"
                  f" (tasten ventede {waited / CYCLES:.2f} s paa, at omgangen blev faerdig)")
        return m.quit()[:LEVEL], state


def test_genstart(out):
    for level in levels or RESTART:
        # nogle baner (bane 96) daar alle lemminger uden styring, og saa slutter banen rigtigt
        # (core.s: alle ude og ingen rykker): da proeves en anden plan; hvert tjek koeres igen
        for attempt in range(12):
            seed = level + 1000 * attempt
            jobs = [(out, level, "frisk", 0, seed), (out, level, "R", 0, seed), (out, level, "spillet", 0, seed),
                    (out, level, "frisk", PASSES, seed), (out, level, "R", PASSES, seed)]
            try:
                with ThreadPoolExecutor(3) as pool:
                    fresh, again, played, fresh2, again2 = pool.map(lambda j: restart_run(*j), jobs)
                break
            except RuntimeError as e:
                if "sluttede undervejs" not in str(e) or attempt == 11:
                    raise
                print(f"  bane {level + 1}: {e}; proever en anden plan", flush=True)
        pages = [p for p in range(LEVEL // 256) if fresh[0][p * 256:p * 256 + 256] != played[0][p * 256:p * 256 + 256]]
        outside = [p for p in pages if p * 256 >= UNREAD and not any(a <= p * 256 < a + n for a, n in KEPT)]
        check(pages and not outside, f"bane {level + 1}: spillet aendrede {len(pages)} sider, alle i det gemte" + "".join(f" {p:03x}" for p in outside))
        planes = sum(a != b for a, b in zip(fresh[0][:UNREAD], again[0]))
        check(fresh[0][UNREAD:] == again[0][UNREAD:], f"bane {level + 1}: hele banebilledet er som frisk efter R"
              + (f" (bortset fra {planes} byte i farveplanerne, som intet laeser)" if planes else ""))
        for name, a, b in zip(("lems", "core_state", "status"), fresh[1], again[1]):
            if a != b:
                print("  ", name, [(i, x, y) for i, (x, y) in enumerate(zip(a, b)) if x != y][:20])
        check(fresh[1] == again[1], f"bane {level + 1}: figurer og kerne er som friske efter R")
        fresh2, again2 = ((a[UNREAD:], b) for a, b in (fresh2, again2))
        check(fresh2 == again2, f"bane {level + 1}: billede, figurer og kerne ens efter {PASSES} trin")


def test_forlad(out):
    with Vice(out, C64 / "build/l2data") as v:
        v.wait("hovedmenuen", lambda: v.front(0))
        v.open_level(10)
        v.click(100, 100)
        v.wait("bane 11", v.playing, 200)
        v.write((v.sym["status"] + 4, [12]))        # tolv er reddet
        m = Session(v)                              # warp er hurtigere end os: styr det trin for trin
        m.tap(13)
        m.run_to("core_pass", 6)
        waiting = m.read("restart_in", 1)[0]
        m.do(f'scrsh "{out / "forlad-R-een-gang"}.png" 2')
        check(waiting > 0 and m.read("starting", 1) == [0], "R med reddede: banen fortsaetter, og der staar, at der skal et tryk til")
        m.run_to("core_pass", 60)
        check(m.read("restart_in", 1) + m.read("starting", 1) == [0, 0], "uden et tryk mere sker der ikke noget")
        m.leave()
        v.leave_level()
        time.sleep(1)
        v.shot("forlad-M")
        check(v.read("res_saved") == [12], "M viser resultatet med de 12 reddede")
        saved = v.read(v.sym["progress_ram"] + 6 + 10)[0]
        check(saved == 12, "og fremgangen har dem")
        v.tap(13)                                   # R paa resultatet
        v.wait("banen igen", v.playing, 60)
        m = Session(v)
        m.do(f"> {v.sym['status'] + 4:04x} 0c")
        m.tap(13)
        m.run_to("core_pass", 6)
        m.tap(13)
        m.run_to("start_core")
        m.leave()
        v.wait("genstartet", lambda: v.playing() and v.read(v.sym["status"] + 4) == [0])
        check(True, "R to gange starter forfra")


def test_uci(out):
    """Command Interface findes ikke i VICE: et falsk (uci-falsk.c) svarer, og goer de samme fejl."""
    prg = C64 / "build/l2c64-uci.prg"
    if not prg.exists():
        raise RuntimeError("foerst: sh build.sh uci")
    OFF, NO_PAK, NO_FOLDER, SHORT, NO_CREATE, FULL = 1, 2, 4, 8, 16, 32
    with tempfile.TemporaryDirectory() as tmp:
        levels = []
        for n in (10, 11):
            shutil.copy(C64 / f"build/reu{n}.reu", tmp)
            levels.append(pathlib.Path(tmp) / f"reu{n}.reu")
        subprocess.run([sys.executable, C64 / "ovl.py", prg, *levels], check=True, stdout=subprocess.DEVNULL)
        levels = [bytearray(f.read_bytes().ljust(LEVEL, b"\0")) for f in levels]
        folder = data(tmp)
        for n, level in zip((10, 11), levels):
            for name, content in pack.group((n, 0, bytes(level))):
                (folder / "01" / name).write_bytes(content)
            level[0x7F056:0x7F05C] = bytes([0xB6, n]) + (0x4F00000).to_bytes(4, "little")

        def disc(how):
            image = menu_image()
            image = bytearray(image)
            full = reu_image.image(10, chosen=False)
            image[0x108000:0x500000] = full[0x108000:0x500000]
            image[0xD90000:0xD98000] = full[0x100000:0x108000]      # uden den er der intet at vise
            image[0xC00000:0xC80000], image[0xC80000:0xD00000] = levels
            music = (C64 / "build/music.bin").read_bytes()
            image[0xD00000:0xD00000 + len(music)] = music
            tunes = (C64 / "build/tunes.bin").read_bytes()
            image[0xD40000:0xD40000 + SLOT_1[1]] = tunes[SLOT_1[0] - pack.TUNES_AT:][:SLOT_1[1]]
            image[0xD6A000:0xD6A004] = b"L2OK"
            image[0xD80000] = how
            return bytes(image)

        # ingen pakke, ingen mappe; saa slukket; saa en afbrudt kopi; saa er alt i orden
        with Vice(out, start=disc(NO_PAK | NO_FOLDER), prg=prg, more=("-drive8type", "0")) as v:
            v.wait("beskeden", v.message)
            v.shot("uci-intet")
            says(v, "THE GAME DATA WAS NOT FOUND", "PUT L2LEVELS.PAK IN THE FOLDER LEMMINGS2")
            check("NO COMMAND INTERFACE" not in v.text(), "og ikke, at Command Interface er slukket")
            v.write(("uci_how", [OFF]))
            v.answer(1)
            v.wait("beskeden igen", v.message)
            v.shot("uci-slukket")
            says(v, "NO COMMAND INTERFACE", "SWITCH IT ON")
            v.write(("uci_how", [SHORT]))
            v.answer(1)
            v.wait("beskeden om pakken", v.message)
            v.shot("uci-afbrudt-kopi")
            says(v, "L2LEVELS.PAK IS DAMAGED")
            v.write(("uci_how", [0]))
            v.answer(1)
            v.wait("hovedmenuen", lambda: v.front(0))
            v.open_level(10)
            v.click(100, 100)
            v.wait("bane 11", v.playing, 200)
            v.shot("uci-bane11")
            finish(v, 45)
            v.wait("resultatet", lambda: v.front(3))
            save_button(v)
            v.shot("uci-gemt")
            check(not v.message(), "gemt paa SD-kortet uden besked")
            for how, name in ((NO_CREATE, "skrivebeskyttet"), (FULL, "fuldt")):
                v.write(("uci_how", [how]))
                v.write((v.sym["progress_ram"] + 6 + 11, [how]))    # noget nyt at gemme
                save_button(v)
                v.wait("beskeden", v.message)
                v.shot(f"uci-kort-{name}")
                says(v, "NOT SAVED", "THE SD CARD OR USB STICK MAY BE FULL, WRITE PROTECTED OR TAKEN OUT")
                v.write(("uci_how", [0]))
                v.answer(1)
                v.wait("hovedmenuen", lambda: v.front(0))
                time.sleep(1)
                check(not v.message(), f"kort {name}: proev igen, og saa er det gemt")
            v.open_level(11)
            v.write(("uci_how", [NO_PAK]))
            v.click(100, 100)
            v.wait("beskeden", v.message)
            v.shot("uci-taget-ud")
            says(v, "L2LEVELS.PAK CANNOT BE FOUND ANY MORE")
            v.answer(2)
            v.wait("forhaandsvisningen", lambda: v.front(2))
            v.write(("uci_how", [0]))
            v.click(100, 100)
            v.wait("bane 12", v.playing, 200)
            check(v.read("level")[0] == 11, "kortet tilbage: bane 12 spilles")
        # mappen gennem Software IEC-maalet (her drev 8)
        with Vice(out, folder, start=disc(NO_PAK), prg=prg) as v:
            v.wait("hovedmenuen", lambda: v.front(0))
            half = (folder / "01/00b002").read_bytes()
            (folder / "01/00b002").write_bytes(half[:1000])
            v.open_level(10)
            v.click(100, 100)
            v.wait("bane 11", v.playing, 200)
            finish(v, 45)
            v.wait("resultatet", lambda: v.front(3))
            save_button(v)
            check((folder / "lemmings2.sav").exists() and not v.message(), "mappen: fremgangen er gemt")
            (folder / "lemmings2.sav").chmod(0o444)
            folder.chmod(0o555)
            v.write((v.sym["progress_ram"] + 6 + 11, [7]))
            save_button(v)
            v.wait("beskeden", v.message)
            v.shot("uci-mappe-skrivebeskyttet")
            says(v, "THE SD CARD OR USB STICK MAY BE FULL, WRITE PROTECTED OR TAKEN OUT")
            folder.chmod(0o755)
            (folder / "lemmings2.sav").chmod(0o644)
            v.answer(1)
            v.wait("hovedmenuen", lambda: v.front(0))
            time.sleep(2)                           # filen skrives og laeses igen
            check(not v.message(), "mappen: proev igen, og saa er det gemt")
            v.open_level(11)
            v.click(100, 100)
            v.wait("beskeden", v.message)
            v.shot("uci-mappe-halv")
            says(v, "THE FILE L2DATA/01/00B002 IS DAMAGED")
            (folder / "01/00b002").unlink()
            v.answer(1)
            v.wait("beskeden igen", v.message)
            v.shot("uci-mappe-mangler")
            says(v, "THE FILE L2DATA/01/00B002 IS MISSING")
            (folder / "01/00b002").write_bytes(half)
            v.answer(1)
            v.wait("bane 12", v.playing, 200)
            check(True, "mappen: bane 12 spilles, da filen kom tilbage")


TESTS = {n[5:]: f for n, f in list(globals().items()) if n.startswith("test_")}


def main():
    out = pathlib.Path(sys.argv[1]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    global levels
    levels = [int(a) - 1 for a in sys.argv[2:] if a.isdigit()]
    for name in [a for a in sys.argv[2:] if not a.isdigit()] or TESTS:
        print(f"== {name}", flush=True)
        try:
            TESTS[name](out)
        except (RuntimeError, subprocess.TimeoutExpired) as e:
            check(False, f"{name}: {e}")
    sys.exit(f"{len(failures)} fejl" if failures else None)


if __name__ == "__main__":
    main()

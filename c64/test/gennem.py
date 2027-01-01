#!/usr/bin/env python3
"""Koerer det rigtige spil (build/l2c64.prg) skjult i VICE med datafilerne som drev 8 og
klikker sig gennem menuer, banestart, resultat, gem, hent, naeste bane og genstart:

    python3 test/gennem.py MAPPE [bane] [--klik N] [--intro] [--antal N]

Skaermbillederne kommer i MAPPE; bane er 1-120. --klik giver N evner til tilfaeldige figurer
paa banen (lang proeve af stakken; de skal kunne overleve saa laenge), --intro begynder med
introen, --antal giver hver bane N lemminger (som startprogrammets 100) og klikker foerst, naar
alle er ude. Vaelg ikke en stammes sidste bane (10, 20 ...): efter den kommer kortet, ikke naeste bane.

Klik og taster skrives i irq.s' variable gennem VICE's monitor (kun denne maskine), saa
intet afhaenger af X; reddede lemminger skrives ind i kernens status. Kraever build.sh,
pack.py, VICE_ROMS og xvfb. Til sidst vises, hvor dybt stakken har vaeret.
"""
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

C64 = pathlib.Path(__file__).resolve().parent.parent
MOS = pathlib.Path(os.environ.get("MOS", pathlib.Path.home() / "tools/llvm-mos"))
ROMS = pathlib.Path(os.environ.get("VICE_ROMS") or sys.exit("set VICE_ROMS to the folder with the C64 ROMs (kernal-901227-03.bin, basic-901226-01.bin, chargen-901225-01.bin)"))
intro = "--intro" in sys.argv
if intro:
    sys.argv.remove("--intro")
clicks = 0
if "--klik" in sys.argv:
    at = sys.argv.index("--klik")
    clicks = int(sys.argv[at + 1])
    del sys.argv[at:at + 2]
antal = 0
if "--antal" in sys.argv:
    at = sys.argv.index("--antal")
    antal = int(sys.argv[at + 1])
    del sys.argv[at:at + 2]
out = pathlib.Path(sys.argv[1]).resolve()
first = int(sys.argv[2]) if len(sys.argv) > 2 else 11
out.mkdir(parents=True, exist_ok=True)

sym = {}
for line in subprocess.run([MOS / "bin/llvm-nm", C64 / "build/l2c64.prg.elf"], capture_output=True, text=True, check=True).stdout.splitlines():
    f = line.split()
    if len(f) == 3 and (f[1] in "BbDdTt" or f[2] == "__stack"):
        sym.setdefault(f[2], int(f[0], 16))

with socket.socket() as s:
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]


class Vice:
    def __init__(self, tmp):
        (tmp / "C64").mkdir()
        for f in ("kernal-901227-03.bin", "basic-901226-01.bin", "chargen-901225-01.bin"):
            shutil.copy(ROMS / f, tmp / "C64" / f)
        shutil.copytree(C64 / "build/l2data", tmp / "data", ignore=lambda d, n: ["lemmings2.sav"])
        subprocess.run([sys.executable, C64 / "image.py", "--start", tmp / "start.reu", *(["--intro"] if intro else [])], check=True)
        if antal:
            with open(tmp / "start.reu", "r+b") as f:
                f.seek(0x7F052)
                f.write(bytes([antal]))
        env = {k: v for k, v in os.environ.items() if k != "WAYLAND_DISPLAY"} | {"GDK_BACKEND": "x11"}
        self.data = tmp / "data"
        self.p = subprocess.Popen(
            ["xvfb-run", "-a", "x64sc", "-default", "-directory", f"{tmp}:$$", "-warp", "+sound",
             "-device8", "1", "-fs8", tmp / "data", "+drive8truedrive", "-virtualdev8",
             "-reu", "-reusize", "16384", "-reuimage", tmp / "start.reu",
             "-remotemonitor", "-remotemonitoraddress", f"ip4://127.0.0.1:{port}",
             "-autostartprgmode", "1", "-autostart", C64 / "build/l2c64.prg"],
            env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
        time.sleep(2)           # spoerges monitoren for tidligt, gaar den i staa

    def monitor(self, *commands):
        for _ in range(8):              # forbindelsen gaar en sjaelden gang i staa
            try:
                return self.once(*commands)
            except TimeoutError:
                pass
        sys.exit("VICE's monitor svarer ikke")

    def once(self, *commands):
        """Kommandoerne i een pause; giver svarene samlet."""
        end = time.time() + 60
        while True:
            try:
                s = socket.create_connection(("127.0.0.1", port), 5)
                break
            except OSError:
                if time.time() > end:
                    sys.exit("VICE svarer ikke")
                time.sleep(0.3)
        s.settimeout(8)
        text = b""
        # een kommando ad gangen, til prompten er der; svaret paa den foerste (4660)
        # skiller den fra monitorens hilsen
        for c in ("~ $1234", *commands):
            answer = b""
            s.sendall(c.encode() + b"\n")
            while not re.search((rb"4660.*" if c[0] == "~" else b"") + rb"\(C:\$[0-9a-f]{4}\) $", answer, re.S):
                answer += s.recv(65536)
            text += answer
        s.sendall(b"x\n")
        s.close()
        return text.decode("latin1")

    def read(self, at, n=1):
        text = self.monitor(f"m {at:04x} {at + n - 1:04x}")
        data = [int(b, 16) for line in re.findall(r">C:[0-9a-f]{4}((?:\s+[0-9a-f]{2}\b)+)", text) for b in line.split()]
        return data[:n]

    def write(self, *pairs):
        self.monitor(*(f"> {at:04x} " + " ".join(f"{b:02x}" for b in data) for at, data in pairs))

    def shot(self, name):
        self.monitor(f'scrsh "{out / name}.png" 2')
        print("billede", name)

    def wait(self, what, test, seconds=900):
        end = time.time() + seconds
        while not test():
            if self.p.poll() is not None:
                sys.exit(f"VICE stoppede: {what}")
            if time.time() > end:
                self.shot("fejl")
                names = ("state", "starting", "level", "core_active", "front_in", "screen", "redraw", "core_missing")
                sys.exit(f"naaede ikke: {what}: " + ", ".join(f"{n} {self.read(sym[n])}" for n in names))
            time.sleep(0.2)
        # hovedloekken skal naa rundt: saa er det tegnet
        live = sym["mouse_live"]
        self.write((live, [0]))
        while time.time() < end + 60 and (self.read(live) == [0] or not test()):
            time.sleep(0.2)         # efter introen er menuen foerst ved at blive hentet
        print("ok:", what)

    def click(self, x, y):
        self.write((sym["curx"], [x & 255, x >> 8]), (sym["cury"], [y]), (sym["mouse_click"], [0x10]))

    def act(self, action):
        """En handling i trykkoeen, som tastetabellen i irq.s laegger den."""
        head = self.read(sym["ev_head"])[0]
        self.write((sym["ev_kind"] + head, [action]), (sym["ev_head"], [head + 1 & 15]))


def main():
    with tempfile.TemporaryDirectory() as tmp:
        v = Vice(pathlib.Path(tmp))
        try:
            state, starting, level = sym["state"], sym["starting"], sym["level"]
            redraw, screen = sym["redraw"], sym["screen"]
            front = lambda n: v.read(state)[0] == 0 and v.read(sym["front_in"])[0] == 1 \
                and v.read(screen)[0] == n and v.read(redraw)[0] == 0 and v.read(0xD011)[0] & 0x30 == 0x30
            # state er en bool efter LTO; core_active: figurer paa banen; saa er foerste billede tegnet
            playing = lambda: v.read(state)[0] != 0 and v.read(starting)[0] == 0 and v.read(sym["core_active"])[0] > 2

            def finish(saved):
                v.write((sym["status"] + 4, [saved]), (sym["status"] + 8, [1]), (sym["core_state"] + 16, [1]))
                v.wait("resultatet", lambda: front(3))

            if intro:
                for n in range(4):      # den faar lov at spille faerdig
                    time.sleep(1.5)
                    v.shot(f"0-intro{n}")
            def stacks(where):
                top = sym["__stack"]
                soft = v.read(top - 256, 256)
                hard = v.read(0x0100, 0x90)
                used = [len(m) - next((i for i, b in enumerate(m) if b != 0xA5), len(m)) for m in (soft, hard)]
                print(f"{where}: den bloede stak har brugt {used[0]} byte, hardwarestakken {used[1] + 0x70}")

            v.wait("hovedmenuen", lambda: front(0))
            v.monitor("f 0100 018f a5")             # hardwarestakken vokser ned fra $01ff
            top = sym["__stack"]
            v.monitor(f"f {top - 256:04x} {top - 1:04x} a5")    # den bloede ned fra KERN
            v.shot("1-menu")
            v.click(30, 150)
            v.wait("kortet", lambda: front(1))
            v.shot("2-kort")
            v.click(160, 150)
            v.wait("forhaandsvisningen fra kortet", lambda: front(2))
            v.shot("3-forhaandsvisning")
            v.write((sym["level_no"], [first - 1]), (redraw, [1]))
            v.wait(f"forhaandsvisningen af bane {first}", lambda: front(2))
            v.click(100, 100)
            v.wait("banen", playing)
            v.shot("4-bane")
            for key, action, name in ("N", 18, "music_off"), ("K", 23, "snd_off"):
                for want in 1, 0:
                    v.act(action)
                    v.wait(f"{key}: {name} = {want}", lambda: (v.read(sym[name])[0] != 0) == want)
            if antal:
                v.wait(f"alle {antal} er ude", lambda: v.read(sym["core_state"] + 8)[0] == antal)
                v.shot("4a-alle-ude")
            random.seed(1)
            hits = 0
            for n in range(clicks):
                v.click(random.randrange(8) * 32 + 16, 175)
                time.sleep(0.3)
                word = lambda at: int.from_bytes(bytes(v.read(at, 2)), "little")
                count = v.read(sym["core_state"] + 8)[0]
                lem = v.read(sym["lems"] + 16 * random.randrange(count), 16)
                x = (lem[0] | lem[1] << 8) - 8 * word(sym["view_cam_x"])
                y = lem[2] - 8 * word(sym["view_cam_y"]) - 5
                if not lem[13] and 0 <= x < 320 and 0 <= y < 160:
                    v.click(x, y)
                    hits += 1
                time.sleep(0.3)
            if clicks:
                print(f"{hits} af {clicks} figurer var paa billedet og blev klikket")
                v.shot("4b-efter-klik")
                stacks("banen")
                if v.read(state) == [0]:
                    sys.exit("banen sluttede undervejs")
            finish(45)
            v.shot("5-resultat")
            print("fremgang:", (v.data / "lemmings2.sav").exists() and "lemmings2.sav er skrevet" or "INGEN lemmings2.sav")
            v.click(0x30, 0xA0)
            v.wait("naeste forhaandsvisning", lambda: front(2))
            v.click(100, 100)
            v.wait("naeste bane", lambda: playing() and v.read(level)[0] == first)
            total = v.read(sym["core_state"] + 10)[0]
            print("lemminger paa naeste bane:", total, "(som oensket)" if total == (antal or 45) else f"FEJL: skulle vaere {antal or 45}")
            v.shot("6-naeste")
            v.act(13)                               # R
            v.wait("genstart begynder", lambda: v.read(sym["core_active"])[0] <= 2)
            v.wait("genstartet", playing)
            v.shot("7-genstart")
            finish(0)
            v.shot("8-ingen-reddet")
            v.click(0xD0, 0xA0)
            v.wait("hovedmenuen igen", lambda: front(0))
            v.click(270, 185)                       # GEM
            time.sleep(3)
            v.shot("9-gemt")
            v.click(270, 150)                       # HENT
            time.sleep(3)
            v.shot("10-hentet")
            stacks("i alt")
        finally:
            os.killpg(v.p.pid, signal.SIGTERM)


if __name__ == "__main__":
    main()

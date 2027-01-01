"""VICE uden vindue til proever, der spiller med de rigtige taster og den rigtige mus.

Vice starter x64sc i sin egen Xvfb, uden lyd. Tryk og musebevaegelser sendes med
xdotool til netop den skaerm; den binaere fjernmonitor bruges kun til at laese
hukommelsen og til at standse maskinen paa bestemte steder, aldrig til at skrive i
den. Hver Vice har sin egen skaerm, port og kopi af datamappen, saa flere kan
koere samtidig.
"""
import os
import pathlib
import shutil
import signal
import socket
import struct
import subprocess
import sys
import tempfile
import time

C64 = pathlib.Path(__file__).resolve().parent.parent
BUILD = pathlib.Path(os.environ.get("L2BUILD", C64 / "build"))
ROMS = pathlib.Path(os.environ.get("VICE_ROMS") or sys.exit("set VICE_ROMS to the folder with the C64 ROMs (kernal-901227-03.bin, basic-901226-01.bin, chargen-901225-01.bin)"))
MOS = pathlib.Path(os.environ.get("MOS", pathlib.Path.home() / "tools/llvm-mos"))

HIT, STOPPED = 0x11, 0x62


class Fejl(Exception):
    """Spillet eller VICE gjorde ikke det, proeven venter."""


def symbols(prg):
    """Navne til adresser, og alle adresser for navne, der er flere af."""
    out = subprocess.run([MOS / "bin/llvm-nm", f"{prg}.elf"], capture_output=True, text=True, check=True).stdout
    table, every, other = {}, {}, {}
    for line in out.splitlines():
        words = line.split(maxsplit=2)
        if len(words) < 3:
            continue
        at, kind, name = words
        # variable, og funktioner i det faste program; ens navne: den globale
        if kind in "bBdD" or kind == "T":
            every.setdefault(name, []).append(int(at, 16))
            if kind in "BDT" or name not in table:
                table[name] = int(at, 16)
        elif kind == "t":       # menuernes variable ligger i samme stykke som deres kode
            other.setdefault(name, int(at, 16))
    return {**other, **table}, every


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


class Vice:
    def __init__(self, prg=None, bane=None, mus=True, sav=None, extra=(), log=None):
        """bane: 1-120 aabnes i forhaandsvisningen; ellers hovedmenuen. sav: en gemt
        fremgang, der laegges i datamappen."""
        self.prg = pathlib.Path(prg or BUILD / "l2c64.prg")
        self.sym, self.every = symbols(self.prg)
        self.dir = pathlib.Path(tempfile.mkdtemp(prefix="spil-"))
        self.data = self.dir / "l2data"
        self.data.mkdir()
        for f in (BUILD / "l2data").iterdir():
            if f.is_dir():
                (self.data / f.name).symlink_to(f.resolve())
        if sav:
            shutil.copy(sav, self.data / "lemmings2.sav")
        roms = self.dir / "C64"
        roms.mkdir()
        for f in ("kernal-901227-03.bin", "basic-901226-01.bin", "chargen-901225-01.bin"):
            shutil.copy(ROMS / f, roms)
        start = self.dir / "start.reu"
        cmd = [sys.executable, C64 / "image.py", "--start", start]
        subprocess.run(cmd + (["--bane", str(bane - 1)] if bane else []), check=True)
        self.guard = None
        self.port, self.text, self.fast = free_port(), free_port(), True
        self.talk = None
        self.requests = 0
        self.waiting = []
        self.held = set()
        self.xvfb = self.proc = self.sock = None
        read, write = os.pipe()
        self.xvfb = subprocess.Popen(["Xvfb", "-displayfd", str(write), "-screen", "0", "1024x800x24", "-nolisten", "tcp"],
                                     pass_fds=(write,), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        os.close(write)
        with os.fdopen(read) as f:
            number = f.readline().strip()
        if not number:
            raise Fejl("Xvfb startede ikke")
        self.env = dict(os.environ, DISPLAY=f":{number}", GDK_BACKEND="x11")
        for name in ("WAYLAND_DISPLAY", "XAUTHORITY"):
            self.env.pop(name, None)
        self.log = open(log or self.dir / "vice.log", "wb")
        self.proc = subprocess.Popen(
            ["x64sc", "-default", "-directory", f"{self.dir}:$$", "+sound", "-warp",
             "-device8", "1", "-fs8", str(self.data), "+drive8truedrive", "-virtualdev8",
             "-reu", "-reusize", "16384", "-reuimage", str(start), "+confirmonexit",
             "-controlport1device", "3" if mus else "0", *(["-mouse"] if mus else []),
             "-binarymonitor", "-binarymonitoraddress", f"ip4://127.0.0.1:{self.port}",
             "-remotemonitor", "-remotemonitoraddress", f"ip4://127.0.0.1:{self.text}",
             "-jamaction", "2", "-autostartprgmode", "1", *extra, "-autostart", str(self.prg)],
            env=self.env, stdout=self.log, stderr=subprocess.STDOUT)
        for _ in range(200):
            try:
                self.sock = socket.create_connection(("127.0.0.1", self.port), 30)
                break
            except OSError:
                if self.proc.poll() is not None:
                    raise Fejl(f"VICE sluttede: {self.dir}/vice.log")
                time.sleep(0.1)
        else:
            raise Fejl("ingen forbindelse til VICE's monitor")
        self.sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        self.running = True
        self.window = None

    def watch(self):
        """Staa vagt ved KERNAL's BRK: er programmet loebet ud i tom hukommelse, ender det der."""
        self.guard = self.stop_at(0xFE66)

    def fallen(self):
        self.guard = None
        self.running = False
        time.sleep(0.2)
        lines = self.ask("r", "chis 200", "m 0100 01ff", "m 0000 00ff")
        to = BUILD / "tmp" / f"brk-{os.getpid()}-{self.port}.txt"
        to.write_text(lines)
        raise Fejl(f"programmet loeb paa et BRK (se {to})")

    def ask(self, *lines, seconds=1):
        """Tekstmonitorens svar, mens maskinen staar."""
        if self.talk is None:
            self.talk = socket.create_connection(("127.0.0.1", self.text), 30)
        out = ""
        for line in ("",) + lines:
            self.talk.settimeout(seconds)
            if line:
                self.talk.sendall(line.encode() + b"\n")
            try:
                while True:
                    out += self.talk.recv(65536).decode("latin-1")
            except socket.timeout:
                pass
        return out

    # ---------- monitoren ----------
    def _read(self, n):
        out = b""
        while len(out) < n:
            piece = self.sock.recv(n - len(out))
            if not piece:
                raise Fejl("VICE lukkede forbindelsen")
            out += piece
        return out

    def _message(self):
        """(type, fejl, svar paa nr., indhold)"""
        _, _, size, kind, error, number = struct.unpack("<BBIBBI", self._read(12))
        return kind, error, number, self._read(size)

    def command(self, code, body=b""):
        self.requests += 1
        self.sock.sendall(struct.pack("<BBIIB", 2, 2, len(body), self.requests, code) + body)
        while True:
            m = self._message()
            if m[0] == HIT and self.guard is not None and struct.unpack_from("<I", m[3])[0] == self.guard:
                self.fallen()
            if m[2] == self.requests:
                if m[1]:
                    raise Fejl(f"monitoren svarede fejl {m[1]:#x} paa {code:#x}")
                return m
            self.waiting.append(m)

    def resume(self):
        self.command(0xAA)
        self.running = True

    def read(self, at, n=1, bank=0):
        """Laeser hukommelsen og lader maskinen fortsaette, hvis den koerte."""
        if isinstance(at, str):
            at = self.sym[at]
        was = self.running
        self.running = False
        body = self.command(0x01, struct.pack("<BHHBH", 0, at, at + n - 1, 0, bank))[3]
        if was:
            self.resume()
        return body[2:]

    def word(self, at):
        return int.from_bytes(self.read(at, 2), "little")

    def stop_at(self, at, op=4, length=1, condition=None):
        """Standsested: op 4 udfoer, 2 skriv, 1 laes. Giver nummeret."""
        if isinstance(at, str):
            at = self.sym[at]
        was = self.running
        self.running = False
        body = self.command(0x12, struct.pack("<HHBBBB", at, at + length - 1, 1, 1, op, 0))[3]
        number = struct.unpack_from("<I", body)[0]
        if condition:
            self.command(0x22, struct.pack("<IB", number, len(condition)) + condition.encode())
        if was:
            self.resume()
        return number

    def drop_stop(self, number):
        was = self.running
        self.running = False
        self.command(0x13, struct.pack("<I", number))
        if was:
            self.resume()

    def until_stop(self, seconds=30.0):
        """Koer til et standsested; giver dets nummer (None: tiden gik)."""
        if not self.running:
            self.resume()
        end = time.monotonic() + seconds
        hit = None
        self.waiting = []
        while True:
            left = end - time.monotonic()
            if left <= 0:
                self.sock.settimeout(60)
                return None
            self.sock.settimeout(left)
            try:
                kind, _, _, body = self._message()
            except socket.timeout:
                self.sock.settimeout(60)
                return None
            if kind == HIT and body[4]:
                if struct.unpack_from("<I", body)[0] == self.guard:
                    self.fallen()
                hit = struct.unpack_from("<I", body)[0]
            if kind == STOPPED and hit is not None:
                self.sock.settimeout(60)
                self.running = False
                return hit

    def warp(self, on):
        """Fuld fart eller almindelig. Den binaere monitor kan det ikke, tekstmonitoren kan."""
        if on == self.fast:
            return
        self.fast = on
        # forbindelsen bliver staaende: lukkes den, mens maskinen staar, starter den ikke igen
        if self.talk is None:
            self.talk = socket.create_connection(("127.0.0.1", self.text), 30)
        # hvert ophold, ogsaa den binaere monitors, skriver en prompt her: smid dem vaek
        self.talk.setblocking(False)
        try:
            while self.talk.recv(65536):
                pass
        except BlockingIOError:
            pass
        self.talk.settimeout(1)
        self.talk.sendall(b"warp on\n" if on else b"warp off\n")
        got = b""
        try:
            while got.count(b"(C:$") < 1 + self.running:
                got += self.talk.recv(1000)
        except socket.timeout:
            pass
        if self.running:
            self.talk.sendall(b"x\n")

    def pc(self):
        was = self.running
        self.running = False
        body = self.command(0x31, b"\0")[3]
        if was:
            self.resume()
        at = 2
        for _ in range(struct.unpack_from("<H", body)[0]):
            size, number, value = struct.unpack_from("<BBH", body, at)
            if number == 3:
                return value
            at += size + 1
        return None

    # ---------- tid ----------
    def frames(self):
        """Skaermbilleder siden start (CIA2's timer B, som main.c selv bruger)."""
        return ~self.word(0xDD06) & 0xFFFF

    def wait_frames(self, n, seconds=20.0):
        begin, end = self.frames(), time.monotonic() + seconds
        while (self.frames() - begin) & 0xFFFF < n:
            if time.monotonic() > end:
                at = self.pc()
                raise Fejl(f"maskinen staar stille ved ${at:04x}: {self.read(max(at - 8, 0), 16).hex(' ')} (koerte: {self.running})")
            time.sleep(0.002)

    # ---------- taster og mus ----------
    def x(self, *words):
        subprocess.run(["xdotool", *map(str, words)], env=self.env, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    def focus(self):
        if self.window is None:
            for _ in range(100):
                out = subprocess.run(["xdotool", "search", "--onlyvisible", "--class", "x64sc"], env=self.env, capture_output=True, text=True).stdout.split()
                if out:
                    self.window = out[-1]
                    break
                time.sleep(0.1)
            else:
                raise Fejl("VICE's vindue kom ikke")
            # X'ens egen gentagelse af en holdt tast ligner nye tryk
            subprocess.run(["xset", "r", "off"], env=self.env, check=True)
            self.x("windowfocus", "--sync", self.window)
            self.x("mousemove", "--window", self.window, 300, 200)

    def picture(self, to):
        subprocess.run(["import", "-window", "root", str(to)], env=self.env, check=False, stderr=subprocess.DEVNULL)

    def close(self, keep=False):
        for p in (self.proc, self.xvfb):
            if p and p.poll() is None:
                p.send_signal(signal.SIGTERM if p is self.xvfb else signal.SIGKILL)
                p.wait()
        for s in (self.sock, self.talk):
            if s:
                s.close()
        self.log.close()
        if not keep:
            shutil.rmtree(self.dir, ignore_errors=True)

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()

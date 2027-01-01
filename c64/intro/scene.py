#!/usr/bin/env python3
"""Koerer talismanen, beskeden og slutningen i VICE (uden vindue og lyd) hele vejen gennem menuen:
en kampagne, der er spillet faerdig, laegges i lemmings2.sav, resultatsiden for en stammes sidste
bane vises, og der klikkes paa "Award me!". Alt hentes fra build/l2data som drev 8.

  scene.py UD [--stamme N] [--guld | --metal N] [--stammer N,N..] [--ntsc] [--hver N]
           [--tryk AFSPILLER:TICK ...] [--kun award|slut] [--ur]

  --guld      alle baner 60 reddet og guld (saa kommer slutningen); ellers er stamme n's metal n % 3 + 1
  --stammer   kun de stammer er klaret (ellers alle tolv)
  --hver N    gem hver N'te ramme (0: ingen) som UD/award-00012.png osv.; tallet er afspillerens ur
  --tryk      tryk paa det tidspunkt (award:200); ellers trykkes der, naar scenen venter
  --tast A:TICK:TAST:N   holder en rigtig tast (xdotool i vores egen Xvfb) nede i N ticks, f.eks.
              slut:400:Escape:4 (RUN/STOP) eller award:100:Return:60; saa trykkes der ikke ellers
  --ur        maal maskincyklerne pr. tick
  --rundt     slutmelodien saettes frem til sit sidste billede, saa den begynder forfra
  --uden award|slut   den scenes filer mangler: saa skal spillet bare staa paa kortet

I slutningen kontrolleres det, at det er slutmelodien fra build/music.bin, der spilles. Efter hver
scene kontrolleres det, at SID'ens styrke er sat igen, og at billedet stadig er kortet.

Koer fra c64 efter intro/build.sh, build.sh og pack.py; kraever xvfb og til --tast xdotool. Billederne kontrolleres med scenetjek.py
(talismanen) og tjek.py (slutningen)."""
import argparse
import os
import pathlib
import re
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time

c64 = pathlib.Path(__file__).resolve().parent.parent
build = c64 / "build"
ap = argparse.ArgumentParser()
ap.add_argument("ud")
ap.add_argument("--stamme", type=int, default=11)
ap.add_argument("--guld", action="store_true")
ap.add_argument("--metal", type=int)
ap.add_argument("--stammer")
ap.add_argument("--ntsc", action="store_true")
ap.add_argument("--hver", type=int, default=1)
ap.add_argument("--tryk", nargs="*", default=[])
ap.add_argument("--tast", nargs="*", default=[])
ap.add_argument("--kun")
ap.add_argument("--ur", action="store_true")
ap.add_argument("--rundt", action="store_true")
ap.add_argument("--uden", choices=["award", "slut"])
args = ap.parse_args()
out = pathlib.Path(args.ud).resolve()
out.mkdir(parents=True, exist_ok=True)
roms = pathlib.Path(os.environ.get("VICE_ROMS") or sys.exit("set VICE_ROMS to the folder with the C64 ROMs (kernal-901227-03.bin, basic-901226-01.bin, chargen-901225-01.bin)"))
mos = os.environ.get("MOS", os.path.expanduser("~/tools/llvm-mos"))


def symbols(name):
    text = subprocess.check_output([mos + "/bin/llvm-nm", str(build / f"intro/{name}.elf")], text=True)
    sym = {m[2]: int(m[1], 16) for m in re.finditer(r"^([0-9a-f]+) \w (\S+)$", text, re.M)}
    code = subprocess.check_output([mos + "/bin/llvm-objdump", "-d", str(build / f"intro/{name}.elf")], text=True)
    sym["tick"] = int(re.search(rf"^ *([0-9a-f]+):.*\binc\t\${sym['ticks']:x}\b", code, re.M)[1], 16)
    return sym


player = {"award": symbols("award"), "slut": symbols("player")}
player["besked"] = player["award"]
main = {}
for line in (build / "l2c64.map").read_text().splitlines():
    m = re.match(r"\s*([0-9a-f]+)\s+[0-9a-f]+\s+[0-9a-f]+\s+\d+\s+(front_tick|front_result|mouse_click|curx|cury)$", line)
    if m:
        main[m[2]] = int(m[1], 16)
assert len(main) == 5, main
text = subprocess.check_output([mos + "/bin/llvm-nm", str(build / "l2c64.prg.elf")], text=True)
main["screen"] = int(re.search(r"^([0-9a-f]+) \w screen$", text, re.M)[1], 16)     # front.c: 1 er kortet

tribes = [int(t) for t in args.stammer.split(",")] if args.stammer else range(12)
saved, medal = bytearray(120), bytearray(120)
for t in tribes:
    for i in range(t * 10, t * 10 + 10):
        saved[i] = 60 if args.guld else 40
        medal[i] = 3 if args.guld else args.metal or t % 3 + 1
tmp = tempfile.TemporaryDirectory()
folder = pathlib.Path(tmp.name) / "l2data"
folder.mkdir()
for f in (build / "l2data").iterdir():
    if f.is_dir() and f.name != {"award": "62", "slut": "61"}.get(args.uden):
        (folder / f.name).symlink_to(f)
(folder / "lemmings2.sav").write_bytes(b"\0\0L2S1\0\0" + saved + medal + bytes(240))
subprocess.run([sys.executable, str(c64 / "image.py"), "--start", tmp.name + "/start.reu"], check=True)
(pathlib.Path(tmp.name) / "C64").mkdir()
for f in ("kernal-901227-03.bin", "basic-901226-01.bin", "chargen-901225-01.bin"):
    (pathlib.Path(tmp.name) / "C64" / f).write_bytes((roms / f).read_bytes())
with socket.socket() as s:
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
env = dict(os.environ, GDK_BACKEND="x11")
env.pop("WAYLAND_DISPLAY", None)
read, write = os.pipe()     # egen skaerm uden vindue
xvfb = subprocess.Popen(["Xvfb", "-displayfd", str(write), "-screen", "0", "1024x768x24", "-ardelay", "1000000"], pass_fds=[write],
                        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
env["DISPLAY"] = ":" + os.read(read, 16).decode().strip()
vice = subprocess.Popen(
    ["x64sc", "-default", "-warp", "+sound", "-directory", tmp.name + ":$$",
     "-device8", "1", "-fs8", str(folder), "+drive8truedrive", "-virtualdev8", "-reu", "-reusize", "16384",
     "-reuimage", tmp.name + "/start.reu", "-autostartprgmode", "1", "+autostart-delay-random",
     *(["-ntsc"] if args.ntsc else []), "-remotemonitor", "-remotemonitoraddress", f"ip4://127.0.0.1:{port}",
     "-autostart", str(build / "l2c64.prg")],
    env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)


def answer():
    text = b""
    while not re.search(rb"\(C:\$[0-9a-f]{4}\) $", text):
        part = conn.recv(4096)
        if not part:
            sys.exit("VICE lukkede forbindelsen")
        text += part
    return text


def send(line):
    conn.sendall(line.encode() + b"\n")
    return answer()


def run():
    """Fortsaet til naeste stop; giver svaret, eller None hvis der ikke sker mere."""
    conn.sendall(b"x\n")
    text = answer()
    while b"Stop on" not in text and b"BREAK" not in text:
        text += answer()
    return text


def peek(at, n):
    text = send(f"m {at:04x} {at + n - 1:04x}").decode("latin1")
    data = []
    for line in re.findall(r">C:[0-9a-f]{4} ((?: ?[0-9a-f]{2} ?)+)", text):
        data += [int(b, 16) for b in line.split()]
    return bytes(data[:n])


def clock():
    return int(re.search(rb"(\d+)\s*\r?\n\(C:", send("r"))[1])      # maskincykler


def watch(at):
    """Et brudpunkt; giver nummeret."""
    return int(re.search(rb"(?:BREAK|STOP|WATCH|TRACE): (\d+)", send(f"break exec {at:04x}"))[1])


def until(at, same=None):
    """Koer til adressen; med `same` til den kode ligger der."""
    n = watch(at)
    while True:
        run()
        if same is None or peek(at, len(same)) == same:
            break
    send(f"del {n}")


def xdotool(*what):
    subprocess.run(["xdotool", *what], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


keys = {}
for p in args.tast:
    who, at, key, n = p.split(":")
    keys.setdefault(who, []).extend([(int(at), "keydown", key), (int(at) + int(n), "keyup", key)])
press = {}
for p in args.tryk:
    who, at = p.split(":")
    press.setdefault(who, []).append(int(at))


def scene(who):
    """Afspilleren er lige begyndt: foelg dens ur, til den vender tilbage."""
    sym, saves, frames, start, count = player[who], [], 0, None, 0
    stop = watch(sym["tick"])
    # tilbage i programmet: naeste stop paa front_tick
    back = watch(main["front_tick"])
    quiet, before, hold = 0, None, list(press.get(who, []))
    first = last = 0
    late = []
    while True:
        text = run()
        if re.search(rb"#%d " % back, text):
            break
        now = int.from_bytes(peek(sym["ticks"], 2), "little")   # foer den taelles op
        if args.ur:
            last = clock()
            first = first or last
            count += 1
        if args.hver and now % args.hver == 0:
            line = int(re.search(rb"(\d+) +\d+ +\d+\s*\r?\n\(C:", send("r"))[1])
            if line < 240:      # afspilleren naaede foerst uret inde i naeste billede: vent, til det er tegnet
                late.append(now)
                n = watch(sym["position"])
                send(f"cond {n} if RL > $fa")
                while not re.search(rb"#%d " % n, run()):
                    pass
                send(f"del {n}")
            send(f'screenshot "{out}/{who}-{now:05d}.png" 2')
        frames += 1
        if who == "slut" and frames % 25 == 0:
            melody(sym)
        if who in keys:
            while keys[who] and now >= keys[who][0][0]:
                _, what, key = keys[who].pop(0)
                window = subprocess.check_output(["xdotool", "search", "--onlyvisible", "--class", "x64sc"], env=env, text=True).split()[-1]
                xdotool("windowfocus", window)
                xdotool(what, key)
                # afspilleren slutter foerst, naar tasten er sluppet, og saa er dens ur gaaet i staa
                if what == "keydown":
                    slip = threading.Timer(10, xdotool, ("keyup", key))
                    slip.daemon = True
                    slip.start()
        elif hold:
            if now >= hold[0]:
                hold.pop(0)
                send(f"> {sym['hit']:04x} 01")
        elif who not in press:
            # tryk, naar der intet er sket laenge
            state = peek(0xDD00, 1) + peek(sym["pictures"], 4) if who == "slut" else peek(sym["state"], 12)
            busy = who == "award" and peek(0xD015, 1) != b"\0"
            quiet = 0 if state != before or busy else quiet + 1
            before = state
            if quiet == (30 if who == "slut" else 110):
                send(f"> {sym['hit']:04x} 01")
                quiet = 0
    send(f"del {stop}")
    send(f"del {back}")
    if who == "slut":
        if not heard:
            sys.exit("slutmelodien blev ikke spillet")
        print(f"slutmelodien: {len(heard)} proever, alle fra music.bin; billede {heard[0]}-{max(heard)}, sidst {heard[-1]}")
    print(f"{who}: {frames} ticks", f"; {(last - first) / max(count - 1, 1):.1f} cykler pr. tick" if args.ur else "",
          f"; uret kom inde i billedet {len(late)} gange" if late else "", flush=True)


TUNE = 0xA0000                  # player.c, main.c: tune_slot
ending = (build / "music.bin").read_bytes()[0x20000:]
heard = []


def melody(sym):
    """Det billede af slutmelodien, afspilleren sidst hentede; det skal staa i music.bin."""
    pos = int.from_bytes(peek(sym["tune_pos"], 4), "little")
    if not pos:
        return
    n = (pos - TUNE - 16) // 16 - 1
    if peek(sym["audio"], 15) != ending[16 + n * 16:31 + n * 16]:
        sys.exit(f"slutmelodien: billede {n} er ikke det, der staar i music.bin")
    heard.append(n)
    if args.rundt and len(heard) == 5:
        frames = int.from_bytes(ending[4:6], "little")
        send(f"> {sym['tune_at']:04x} 01 00")
        send(f"> {sym['tune_pos']:04x} " + " ".join(f"{b:02x}" for b in (TUNE + frames * 16).to_bytes(4, "little")))


def after(name, ticks=5):
    """Tilbage i menuen: kortet bliver staaende, og menuens musik kan hoeres. Kortet bevaeger sig, og et
    trin kan vare otte billeder, saa her maa kun gaa faa trin, hvis der kommer en scene mere."""
    for _ in range(3):
        until(tick)
    send(f'screenshot "{out}/{name}.png" 2')
    for _ in range(ticks):
        until(tick)
    same = peek(main["screen"], 1) == b"\x01" and re.search(rb">C:d010 +(?:[0-9a-f]{2} +)[3b]b", send("io d000")) is not None
    regs = re.search(rb">C:d410 ((?: *[0-9a-f]{2})+)", send("io d400"))[1].split()
    volume = int(regs[8], 16) & 15
    print(f"{name}: styrke {volume}, " + ("kortet staar" if same else "BILLEDET ER SKIFTET"), flush=True)
    if volume != 15 or not same:
        sys.exit("fejl efter scenen")


signal.signal(signal.SIGTERM, lambda *_: sys.exit(1))    # saa VICE lukkes i finally
try:
    for _ in range(400):
        try:
            conn = socket.create_connection(("127.0.0.1", port))
            break
        except OSError:
            time.sleep(0.05)
    # monitoren melder sig af sig selv: tag det hele, saa svarene passer til ordrerne
    conn.sendall(b"print 4660\n")   # hex: 18016
    text = b""
    while not re.search(rb"18016\D.*\(C:\$[0-9a-f]{4}\) $", text, re.S):
        text += conn.recv(4096)
    conn.settimeout(900)
    tick, result = main["front_tick"], main["front_result"]
    until(tick)
    # som main.c, naar banen er slut: front_result(bane, 60, 60, 0) kaldt herfra
    sp = int(re.search(rb"\.;[0-9a-f]{4} [0-9a-f]{2} [0-9a-f]{2} [0-9a-f]{2} ([0-9a-f]{2})", send("r"))[1], 16)
    send(f"> {0x100 + sp - 1:04x} {tick - 1 & 255:02x} {tick - 1 >> 8:02x}")
    kept = peek(2, 6)
    first = re.search(rb"\.;[0-9a-f]{4} ([0-9a-f]{2}) ([0-9a-f]{2})", send("r"))
    n = args.stamme * 10 + 9
    was = 60 if args.guld else 39       # faerre end foer: det gemte resultat bliver staaende
    send("> 0004 3c 00 00 00")
    send(f"r sp={sp - 2:02x}")
    send(f"r a={n:02x}, x={was:02x}, pc={result:04x}")
    until(tick)
    send("> 0002 " + " ".join(f"{b:02x}" for b in kept))
    send(f"r a={first[1].decode()}, x={first[2].decode()}")
    for _ in range(4):
        until(tick)
    send(f'screenshot "{out}/resultat.png" 2')
    for name, v in (("curx", 0x30), ("cury", 0xA0), ("mouse_click", 0x10)):
        send(f"> {main[name]:04x} {v:02x}")
    begin = clock()
    if args.uden != "award":
        until(0x9000, (build / "award-player.bin").read_bytes()[:16])
        print(f"talismanen hentet paa {(clock() - begin) / 985248:.1f} s")
        scene("award")
    after("kort", 250 if args.uden else 5)     # uden slutningen: forbi de tre sekunder
    if len(list(tribes)) == 12 and args.kun != "award" and not args.uden:
        who = "slut" if args.guld else "besked"
        begin = clock()
        until(0x9000, (build / ("intro-player.bin" if who == "slut" else "award-player.bin")).read_bytes()[:16])
        print(f"{who}: hentet {(clock() - begin) / 985248:.1f} s efter kortet")
        scene(who)
        after("kort2")
    conn.sendall(b"quit\n")
    try:
        vice.wait(10)
    except subprocess.TimeoutExpired:
        pass
finally:
    if vice.poll() is None:
        os.killpg(vice.pid, signal.SIGKILL)
    xvfb.kill()

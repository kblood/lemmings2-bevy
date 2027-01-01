#!/usr/bin/env python3
"""Gemmer hver eneste ramme, VICE viser af introen (uden vindue og lyd), til kontrol af afspilleren.

  ramme.py REU MAPPE SPRING ANTAL     spring SPRING rammer over, gem derefter ANTAL

Brudpunktet staar i poll(), hvor rammetaelleren taelles op: lige efter linje 251, saa hele
billedet er tegnet. Koer fra c64 efter intro/build.sh; sammenlign med intro/tjek.py.
Til sidst skrives, hvor mange maskincykler der gik pr. tick (PAL 19656; NTSC 20514, for hver sjette
ramme taeller ikke). VICE_EXTRA er flere x64sc-valg, f.eks. -ntsc."""
import os
import pathlib
import re
import signal
import socket
import subprocess
import sys
import time

reu, out, skip, count = sys.argv[1], pathlib.Path(sys.argv[2]).resolve(), int(sys.argv[3]), int(sys.argv[4])
build = pathlib.Path(__file__).resolve().parent.parent / "build"
roms = os.environ.get("VICE_ROMS") or sys.exit("set VICE_ROMS to the folder with the C64 ROMs (kernal-901227-03.bin, basic-901226-01.bin, chargen-901225-01.bin)")
mos = os.environ.get("MOS", os.path.expanduser("~/tools/llvm-mos"))
out.mkdir(parents=True, exist_ok=True)
# adressen: "inc ticks" i poll()
syms = subprocess.check_output([mos + "/bin/llvm-nm", str(build / "intro/player.elf")], text=True)
ticks = int(re.search(r"^([0-9a-f]+) b ticks$", syms, re.M)[1], 16)
code = subprocess.check_output([mos + "/bin/llvm-objdump", "-d", str(build / "intro/player.elf")], text=True)
stop = int(re.search(rf"^ *([0-9a-f]+):.*\binc\t\${ticks:x}\b", code, re.M)[1], 16)

with socket.socket() as s:
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
env = dict(os.environ, GDK_BACKEND="x11")
env.pop("WAYLAND_DISPLAY", None)
vice = subprocess.Popen(
    ["xvfb-run", "-a", "x64sc", "-default", "-warp", "+sound", "-kernal", roms + "/kernal-901227-03.bin",
     "-basic", roms + "/basic-901226-01.bin", "-chargen", roms + "/chargen-901225-01.bin", "-reu",
     "-reusize", "16384", "-reuimage", reu, "-autostartprgmode", "1", "+autostart-delay-random",
     *os.environ.get("VICE_EXTRA", "").split(), "-remotemonitor", "-remotemonitoraddress", f"ip4://127.0.0.1:{port}", "-autostart",
     str(build / "l2c64.prg")],
    env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)


def answer(conn):
    """Laes til monitorens naeste prompt."""
    text = b""
    while not re.search(rb"\(C:\$[0-9a-f]{4}\) $", text):
        part = conn.recv(4096)
        if not part:
            sys.exit("VICE lukkede forbindelsen")
        text += part
    return text


try:
    for _ in range(200):
        try:
            conn = socket.create_connection(("127.0.0.1", port))
            break
        except OSError:
            time.sleep(0.05)
    conn.settimeout(600)

    def send(line):
        conn.sendall(line.encode() + b"\n")
        return answer(conn)

    # monitoren melder sig af sig selv: laes til dette svar, saa svarene passer til ordrerne
    conn.sendall(b"print 4660\n")       # hex: 18016
    text = b""
    while not re.search(rb"18016\D.*\(C:\$[0-9a-f]{4}\) $", text, re.S):
        text += conn.recv(4096)
    send(f"break exec {stop:04x}")
    if skip:
        send(f"ignore 1 {skip:x}")
    first, last, shown = None, 0, 0
    conn.settimeout(600 if skip else 20)     # brudpunktet rammes ikke mere, naar introen er slut
    for n in range(count):
        conn.sendall(b"x\n")
        try:
            # vent paa selve stoppet: en prompt, der kommer forsinket fra forrige kommando, ville
            # ellers give et skaermbillede midt i en ramme og forkerte rammenumre
            text = answer(conn)
            while b"Stop on" not in text:
                text += answer(conn)
        except socket.timeout:
            break
        send(f'screenshot "{out}/{skip + n:05d}.png" 2')
        text = send("r")
        while not (found := re.search(rb"(\d+)\s*\r?\n\(C:", text)):
            text = answer(conn)
        last = int(found[1])
        first = first or (n, last)
        shown = n
        conn.settimeout(20)
    if first and shown > first[0]:
        print(f"{(last - first[1]) / (shown - first[0]):.1f} cykler pr. tick")
    conn.sendall(b"quit\n")    # saa det sidste skaermbillede bliver skrevet faerdigt
    try:
        vice.wait(30)
    except subprocess.TimeoutExpired:
        pass
finally:
    if vice.poll() is None:
        os.killpg(vice.pid, signal.SIGKILL)

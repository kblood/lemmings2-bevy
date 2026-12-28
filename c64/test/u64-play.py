#!/usr/bin/env python3
"""Starter build/l2c64.prg paa en C64 Ultimate, starter en bane med joysticket
og gemmer skaermen (fra maskinens videostroem) som PNG.
Brug: C64U_HOST=<adresse> python3 c64/test/u64-play.py <mappe til billeder>"""
import json, os, socket, struct, sys, time, urllib.request
from PIL import Image

HOST = os.environ.get("C64U_HOST") or sys.exit("saet C64U_HOST")
OUT = sys.argv[1]
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
PAL = [(0,0,0),(255,255,255),(136,0,0),(170,255,238),(204,68,204),(0,204,85),(0,0,170),(238,238,119),
       (221,136,85),(102,68,0),(255,119,119),(51,51,51),(119,119,119),(170,255,102),(0,136,255),(187,187,187)]

def call(path, data=None, kind=None, method=None):
    req = urllib.request.Request(f"http://{HOST}{path}", data=data, method=method,
                                 headers={"Content-Type": kind} if kind else {})
    for attempt in range(3):
        try:
            with urllib.request.urlopen(req, timeout=30) as r:
                return r.read()
        except OSError:
            if attempt == 2: raise
            time.sleep(3)

def joy(*inputs, hold=0.4):
    def send(transition, names):
        ev = {"kind": "joystick", "port": 2, "inputs": names, "transition": transition}
        call("/v1/machine:input", json.dumps({"events": [ev]}).encode(), "application/json", "POST")
    send("press", list(inputs)); time.sleep(hold); send("release", list(inputs)); time.sleep(1.0)

def shot(name):
    """Et billede af videostroemmen: 12 byte hoved, saa linjer a 384 punkter, 4 bit pr. punkt."""
    group = "239.0.1.64" # multicast: firmware 1.2.1 afviser en almindelig adresse
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as udp, socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as probe:
        probe.connect((HOST, 80))
        udp.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        udp.bind(("", 11000))
        udp.setsockopt(socket.IPPROTO_IP, socket.IP_ADD_MEMBERSHIP,
                       struct.pack("4s4s", socket.inet_aton(group), socket.inet_aton(probe.getsockname()[0])))
        udp.settimeout(5)
        call(f"/v1/streams/video:start?ip={group}:11000", method="PUT")
        lines, started = {}, False
        for _ in range(3000):
            packet = udp.recv(2048)
            line = int.from_bytes(packet[4:6], "little")
            if started:
                for i in range((len(packet) - 12) // 192):
                    lines[(line & 0x7FFF) + i] = packet[12 + i * 192:204 + i * 192]
                if line & 0x8000: break
            elif line & 0x8000:
                started = True
        call("/v1/streams/video:stop", method="PUT")
    img = Image.new("RGB", (384, max(lines) + 1))
    for y, data in lines.items():
        for x in range(384):
            img.putpixel((x, y), PAL[data[x // 2] >> (4 * (x & 1)) & 15])
    img.resize((768, img.height * 2), Image.NEAREST).save(os.path.join(OUT, name + ".png"))

call("/v1/runners:run_prg", open(os.path.join(ROOT, "c64/build/l2c64.prg"), "rb").read(),
     "application/octet-stream", "POST")
time.sleep(8); shot("1-hovedmenu")
joy("fire"); shot("2-forhaandsvisning")    # markoeren staar paa PLAY
joy("fire"); time.sleep(3); shot("3-spil")
time.sleep(10); shot("4-spil-senere")

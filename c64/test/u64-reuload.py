#!/usr/bin/env python3
"""Indlaes en .reu-fil i C64 Ultimate's REU via REST: kører
reuload.prg, så fyrer den 4 KB-blokke til $A000 og lader loaderen
STASH'e dem til REU-offset. Brug: u64-reuload.py <host> <reu-fil>"""
import sys, time, urllib.request

HOST = sys.argv[1] if len(sys.argv) > 1 else "c64u"
PATH = sys.argv[2] if len(sys.argv) > 2 else "c64/build/m1.reu"
BASE = f"http://{HOST}"

def req(method, path, data=None, headers=None):
    r = urllib.request.Request(BASE + path, data=data, method=method, headers=headers or {})
    with urllib.request.urlopen(r, timeout=10) as resp:
        return resp.status, resp.read()

def put(path):
    return req("PUT", path)

def writemem_hex(addr, data_bytes):
    return put(f"/v1/machine:writemem?address={addr:04X}&data={data_bytes.hex().upper()}")

def writemem_bin(addr, data_bytes):
    return req("POST", f"/v1/machine:writemem?address={addr:04X}", data=data_bytes,
               headers={"Content-Type": "application/octet-stream"})

def readmem(addr, length):
    _, body = req("GET", f"/v1/machine:readmem?address={addr:04X}&length={length}")
    return body

def main():
    data = open(PATH, "rb").read()
    print(f"loader: {len(data)} byte -> {HOST}")
    put("/v1/machine:reset"); time.sleep(3)
    _, _ = req("POST", "/v1/runners:run_prg",
               data=open("c64/build/reuload.prg", "rb").read(),
               headers={"Content-Type": "application/octet-stream"})
    time.sleep(1)
    CH = 4096
    for off in range(0, len(data), CH):
        chunk = data[off:off + CH]
        writemem_bin(0xA000, chunk)
        ctl = bytes([1, off & 0xff, (off >> 8) & 0xff, (off >> 16) & 0xff,
                     len(chunk) & 0xff, (len(chunk) >> 8) & 0xff, 0, 0, 0])
        writemem_hex(0xC000, ctl)
        for _ in range(50):
            if readmem(0xC008, 1)[0] == 1:
                break
            time.sleep(0.1)
        else:
            print(f"TIMEOUT ved offset {off:#x}"); return 1
        writemem_hex(0xC008, bytes([0]))
        if (off // CH) % 16 == 0:
            print(f"  {off:#x}/{len(data):#x}")
    print("REU indlaest")
    return 0

if __name__ == "__main__":
    sys.exit(main())

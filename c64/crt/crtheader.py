"""CRT-format (VICE manual 17.14): 64-byte header, BIG-ENDIAN.
0-15 'C64 CARTRIDGE   ', 16-19 header-laengde (64), 20-21 version (1.0),
22-23 hardware-type, 24 EXROM (0=aktiv), 25 GAME (0=aktiv),
26 subtype, 27-31 reserveret, 32-63 navn (nul-padded).
Derefter CHIP-paketter: 'CHIP', 4-byte packet-laengde, 2-byte type
(0=ROM), 2-byte bank, 2-byte load-adresse, 2-byte billed-stoerrelse."""
import struct

def make_header(hwtype: int, exrom: int = 0, game: int = 1, subtype: int = 0,
                name: bytes = b'') -> bytes:
    hdr = bytearray(64)
    hdr[0:16] = b'C64 CARTRIDGE   '
    struct.pack_into('>I', hdr, 16, 64)
    struct.pack_into('>H', hdr, 20, 0x0100)
    struct.pack_into('>H', hdr, 22, hwtype)
    hdr[24] = exrom
    hdr[25] = game
    hdr[26] = subtype
    hdr[32:32 + min(len(name), 32)] = name[:32]
    return bytes(hdr)

def chip_header(size: int, load: int, bank: int = 0, typ: int = 0) -> bytes:
    c = bytearray(16)
    c[0:4] = b'CHIP'
    struct.pack_into('>I', c, 4, 16 + size)
    struct.pack_into('>H', c, 8, typ)
    struct.pack_into('>H', c, 10, bank)
    struct.pack_into('>H', c, 12, load)
    struct.pack_into('>H', c, 14, size)
    return bytes(c)

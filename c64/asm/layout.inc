/* PLAN-C64 runde 66: delte konstanter for den haandskrevne 6502
 * walk-core (Astra design-spec §3). Kun konstanter; ingen kode.
 * LLVM-MOS-assembler-syntax (.equ / 0x). Tallene er krydstjekket mod
 * l2-sim/l2-data i PLAN-C64 runde 65. */
#ifndef L2LAYOUT_INC
#define L2LAYOUT_INC

/* Plads til lemminger: en stamme har 60, men en bane kan startes med 100 (REU $7F052).
 * Ogsaa CORE_LEMS i core.h. */
.equ MAX_LEMS, 100

/* Cellens geometri: 16x8 pixel, banen 82x24 celler. */
.equ CELL_W, 16
.equ CELL_H, 8
.equ COLS, 82
.equ ROWS, 24
/* Et plan: 1 bit pr. pixel: 82*16/8 = 164 byte pr. raekke, 24*8 = 192
 * pixel-raekker: 164*192 = 31488. */
.equ PLANE_SIZE, 31488
.equ NPLANES, 5          /* fire grafikplaner + solid */

/* REU-kort (Astra §3, mindst 512 KiB): */
.equ REU_PLANES,  0x00000   /* 5 planer, 157440 byte */
.equ REU_TILES,   0x26700   /* tiles og indekser */
.equ REU_CACHE,   0x28800   /* grafikcache/pakkede assets */
.equ REU_MEM,     0x40000   /* mutable Mem-regioner, 39736 byte */
.equ REU_LEMS,    0x49B38   /* lemmingposter, grafik, arbejdslager */
.equ REU_BLOB,    0x60000   /* levelblob, 108027 byte */
.equ REU_RESERVE, 0x7A5FB   /* reserve og testspor */

/* Mem-regionernes logiske adresser (l2-sim/src/mem.rs): */
.equ OBJECTS,   0x1a8fc
.equ ENTRANCES, 0x137d8
.equ STEER,     0x6a2c8
.equ SWINGS,    0xcda90
.equ POURS,     0xd6984

/* Ordindeks i et plan: y*COLS + (x>>4); maske: 0x8000 >> (x&15). */
/* Packed Mem follows mem.rs REGIONS. Static ANIMS (enter.rs) lives
 * separately in the reserved area, followed by the M1 test trace. */
.equ REU_ENTRANCES, REU_MEM + 0x1bb00 - OBJECTS
/* Skaermbilledet (crates/l2-sim/examples/c64-gfx.rs, view.c). */
.equ REU_GFX_BITMAP, 0x32000
.equ REU_GFX_SCREEN, 0x3a000
.equ REU_GFX_COLOUR, 0x3b000
.equ ANIMS, 0xb54c
.equ REU_ANIMS, REU_RESERVE + 5
#endif

/* Graensefladen mellem kernen (resident) og stammernes kode (overlay).
 * Se c64/STAMMER.md. Inkluderes efter layout.inc. */
#ifndef L2TRIBE_INC
#define L2TRIBE_INC

/* tilstande 0..NSTATES-1 har hver en plads i tabellerne */
.equ NSTATES, 0x90

/* overlayets tre omraader i C64'en (link.ld, ovl.sh) */
.equ OVL1, 0x9000
.equ OVL1_SIZE, 0x1000
.equ OVL2, 0xc480
.equ OVL2_SIZE, 0x0b80
.equ OVL3, 0x7800
.equ OVL3_SIZE, 0x1000

/* REU (crates/l2-sim/examples/common/image.rs skriver banens data) */
.equ REU_OVERLAY, 0x3c000   /* 16 KB: "L2OV"-hoved og stammens kode */
/* kodestykker, der deles om et vindue (lib/seg.s, ovl.py): 8 a 4 KB */
.equ REU_SEG,     0x28000
.equ REU_PROG,    0x4a000   /* programmets tabeller, adresse $4000-$CFFF */
.equ REU_THROWS,  0x53000   /* pc'ens faerdige kast ($2a8c), hoej byte foerst */
.equ REU_XREC,    0x54000   /* 16 byte pr. lemming */
.equ REU_PARTFRAMES, 0x54800 /* antal billeder pr. objektdel, (adresse - OBJECTS) / 2 */
.equ REU_OBJECTS, 0x40000   /* objektposterne og linkene (mem.rs OBJECTS, LINKS) */
.equ REU_CELLS,   0x55000   /* banens celler, 4 byte */
.equ REU_MASKFIRST, 0x56f80 /* 16 byte: maskens foerste billede */
.equ REU_MASKS,   0x57000   /* 128 byte pr. maskebillede */
.equ REU_LEVEL,   0x7f060   /* "L2RL": banens maal */

/* Arbejdsposten: current (core.s) og de sjaeldnere felter i xrec. */
.equ px, current
.equ py, current + 2
.equ dir, current + 4
.equ state, current + 6
.equ frame, current + 8
.equ fall, current + 10
.equ turned, current + 12
.equ gone, current + 13
.equ abilities, current + 14 /* 1 loeber, 2 svoemmer, 4 $16, 8 $12, $10 $29, $20 $2a, $40 $28, $80 $0a */
.equ counter, current + 15   /* byggerens tael */

.equ X_V28, 0
.equ X_V2A, 2
.equ X_V2C, 4
.equ X_V2E, 6
.equ X_V26, 8
.equ X_HOTX, 10              /* fortegnsbyte */
.equ X_HOTY, 11              /* fortegnsbyte */
.equ X_STAT, 12              /* 4 skjult, 8 holder skud, 16 sigter */
.equ ptr_x, xrec + 13        /* pc'ens jordpeger, og 1: den er ingenting (walk.s keep_ptr) */
.equ ptr_odd, xrec + 15
.equ v28, xrec + X_V28
.equ v2a, xrec + X_V2A
.equ v2c, xrec + X_V2C
.equ v2e, xrec + X_V2E
.equ v26, xrec + X_V26
.equ hot_x, xrec + X_HOTX
.equ hot_y, xrec + X_HOTY
.equ stat, xrec + X_STAT

/* core_missing: et tilstandsnummer (< 0xe0) = ikke flyttet endnu */
.equ MISSING_OVERLAY, 0xf0   /* intet overlay, eller bygget til en anden prg */
.equ MISSING_OBJECT, 0xf1    /* faelde eller andet objekt */
.equ MISSING_ICE, 0xf2
.equ MISSING_EXPLODE, 0xf3
.equ MISSING_QUEUE, 0xf4

/* mouse_keys */
.equ MOUSE_LEFT, 1           /* venstre knap holdes */
.equ MOUSE_FAN, 2            /* viften er valgt paa panelet */
.equ MOUSE_TAKEN, 4          /* trykket ramte en figur og naar ikke videre */

/* Masker (queue_stamp), numre som i pc'ens dig(..) */
.equ MASK_SCOOPER, 1
.equ MASK_CLUB, 7
/* 13-15: de tegnede billeder (pc DRAW, common bank), se image.rs */
.equ MASK_STACK, 13
.equ MASK_PLATFORM, 14
.equ MASK_PLANT, 15
/* Stemplernes ring (terrain.s): dig_kind, dig_x ... */
.equ DIG_RING, 128
#endif

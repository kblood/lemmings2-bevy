/* Afspilleren som raa kode i to stykker: $9000 (4 KB) og Command Interface-koden paa $C800, med
   variabler paa $CE00. Omraaderne er stammernes overlay, som foerst hentes ved banestart. Den deler
   programmets imaginaere registre og stak (samme C-kald) og har ingen egne nulsidevariabler. */
__rc0 = 0x02;
INCLUDE imag-regs.ld

MEMORY {
    ram  (rwx) : ORIGIN = 0x9000, LENGTH = 0x1000
    high (rwx) : ORIGIN = 0xC800, LENGTH = 0x0600
    work (rw)  : ORIGIN = 0xCE00, LENGTH = 0x0200
}

SECTIONS {
    .high : { *uci.o(.text .text.* .rodata .rodata.* .data .data.*) *(.text.high.*) } > high
    .text : { KEEP(*(.text.entry)) *(.text .text.* .rodata .rodata.* .data .data.*) } > ram
    .bss (NOLOAD) : { __bss_start = .; *(.bss .bss.* .noinit .noinit.* COMMON) __bss_end = .; } > work
}

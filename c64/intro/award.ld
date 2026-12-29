/* Talismanens afspiller (award.c), som player.ld; de store tabeller ligger efter spritene ($8000). */
__rc0 = 0x02;
INCLUDE imag-regs.ld

MEMORY {
    ram  (rwx) : ORIGIN = 0x9000, LENGTH = 0x1000
    tables (rw) : ORIGIN = 0x8340, LENGTH = 0x0540
    work (rw)  : ORIGIN = 0xCE00, LENGTH = 0x0200
    high (rwx) : ORIGIN = 0xC800, LENGTH = 0x0600
}

SECTIONS {
    .high : { *uci.o(.text .text.* .rodata .rodata.* .data .data.*) *(.text.high.*) } > high
    .text : { KEEP(*(.text.entry)) *(.text .text.* .rodata .rodata.* .data .data.*) } > ram
    .bss (NOLOAD) : { __bss_start = .; *(.bss .bss.* .noinit .noinit.* COMMON) __bss_end = .; } > work
    .tables (NOLOAD) : { *(.tables) } > tables
}

/* Probelink: walk-only-proeven har ingen skaeerm, saa rodata og data kan
 * bo i $D040-$F7FF (VIC-registerne $D000-$D02E røres aldrig) og teksten
 * faaer $0801-$BFFF. Kun proben bruger denne fil; spillet linker med
 * link.ld (PLAN-C64 runde 28). */
__basic_zp_start = 0x0002;
__basic_zp_end = 0x0090;

MEMORY {
    ram (rw) : ORIGIN = 0x0801, LENGTH = 0xF7FF - 0x0801 + 1
    zp : ORIGIN = 0x0090, LENGTH = 0x0100 - 0x0090
}

__rc0 = __basic_zp_start;
INCLUDE imag-regs.ld

INPUT(basic-header.o)
INPUT(unmap-basic.o)

__stack = ADDR(.noinit) + SIZEOF(.noinit);

SECTIONS {
    .basic_header : { *(.basic_header) } > ram
    .text : { *(.text .text.*) } > ram
    .zp.data : { *(.zp.data) } > zp
    .zp.bss : { *(.zp.bss) } > zp
    .zp.noinit : { *(.zp.noinit) } > zp
    .rodata 0xCD20 : { *(.rodata .rodata.*) } > ram
    .data : { *(.data .data.*) } > ram
    .bss : { *(.bss .bss.*) } > ram
    .noinit : { *(.noinit*) } > ram
    dbgall 0xF640 : {
      *(.debug_abbrev*) *(.debug_info*) *(.debug_line*) *(.debug_aranges*)
      *(.debug_str*) *(.debug_rnglists*) *(.debug_loclists*) *(.debug_macro*)
    }
}

OUTPUT_FORMAT {
    SHORT(ORIGIN(ram))
    TRIM(ram)
}

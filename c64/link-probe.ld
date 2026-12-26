/* Probelink: walk-only-proeven har ingen skaeerm, saa rodata og data kan
 * bo i $D040-$F7FF (VIC-registerne $D000-$D02E røres aldrig) og teksten
 * faaer $0801-$BFFF. Kun proben bruger denne fil; spillet linker med
 * link.ld (PLAN-C64 runde 28). */
__basic_zp_start = 0x0002;
__basic_zp_end = 0x0090;

MEMORY {
    ram (rw) : ORIGIN = 0x0801, LENGTH = 0xBFFF - 0x0801 + 1
    ram2 (rw) : ORIGIN = 0xD040, LENGTH = 0xF7FF - 0xD040 + 1
    zp : ORIGIN = 0x0090, LENGTH = 0x0100 - 0x0090
}

__rc0 = __basic_zp_start;
INCLUDE imag-regs.ld

INPUT(basic-header.o)
INPUT(unmap-basic.o)

__stack = 0x8BC0;

SECTIONS {
    .basic_header : { *(.basic_header) } > ram
    .text : { *(.text .text.*) } > ram
    .zp.data : { *(.zp.data) } > zp
    .zp.bss : { *(.zp.bss) } > zp
    .zp.noinit : { *(.zp.noinit) } > zp
    .rodata : { *(.rodata .rodata.*) } > ram2
    .data : { *(.data .data.*) } > ram
    .bss : { *(.bss .bss.*) } > ram
    .noinit : { *(.noinit) } > ram2
}

OUTPUT_FORMAT {
    SHORT(ORIGIN(ram))
    TRIM(ram)
}
/* Oevebanerne: tiden loeber ikke (pc: no_clock). core_pass traekker fire
 * billeder fra pr. trin; de laegges tilbage her. ovl.py tager filen med paa
 * bane 121-124. */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.init", "a", @progbits
    .word hold_clock
.section ".ovl.tick", "a", @progbits
    .word hold_clock

.section ".text", "ax", @progbits
hold_clock:
    lda #50                  /* core.s: SECOND */
    sta core_state           /* ST_REFRESHES */
    rts

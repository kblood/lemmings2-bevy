/* Filler ($51d4): haelderen og dens draaber, lib/pour. */
/* needs: lib/pour */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x03
    .word step_pour, enter

.section ".text", "ax", @progbits
enter:
    lda #0
    ldx #0x03
    jmp enter_pour

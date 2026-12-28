/* Gluepourer ($51d4): haelderen og dens draaber, lib/pour. */
/* needs: lib/pour */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x30
    .word step_pour, enter

.section ".text", "ax", @progbits
enter:
    lda #128
    ldx #0x30
    jmp enter_pour

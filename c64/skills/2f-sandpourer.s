/* Sandpourer ($51d4): haelderen og dens draaber, lib/pour. */
/* needs: lib/pour */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x2f
    .word step_pour, enter

.section ".text", "ax", @progbits
enter:
    lda #64
    ldx #0x2f
    jmp enter_pour

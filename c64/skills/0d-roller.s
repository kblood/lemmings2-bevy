/* Rulleskoejter (states_b.rs 0x0d og 0x88, enter.rs); loebet er lib/ride.s. */
/* needs: lib/ride */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x0d
    .word step0d, enter0d
    .byte 0x88
    .word step88, enter88

.section ".text", "ax", @progbits
step0d:
    lda #0
    jmp ride
step88:
    lda #0
    jmp ride_fall
enter0d:
    lda #0x0d
    ldx #0x88
    ldy #64            /* startfarten i sekstendedele */
    jmp enter_ride_ground
enter88:
    lda #0x88
    jmp enter_ride_air

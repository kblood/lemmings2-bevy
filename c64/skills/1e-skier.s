/* Skiloeber (states_b.rs 0x1e og 0x87, enter.rs); loebet er lib/ride.s. */
/* needs: lib/ride */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x1e
    .word step1e, enter1e
    .byte 0x87
    .word step87, enter87

.section ".text", "ax", @progbits
step1e:
    lda #1
    jmp ride
step87:
    lda #1
    jmp ride_fall
enter1e:
    lda #0x1e
    ldx #0x87
    ldy #32            /* startfarten i sekstendedele */
    jmp enter_ride_ground
enter87:
    lda #0x87
    jmp enter_ride_air

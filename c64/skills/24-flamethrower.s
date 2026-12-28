/* Flame thrower ($5f9c, states_a.rs 0x24): graver fremad med maske 12 i 15
 * trin. v28 = taelleren. */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x24
    .word step24, enter24

.section ".text", "ax", @progbits
enter24:
    jsr load_anim
    lda #0
    sta v28
    sta v28+1
    rts

step24:
    jsr probe
    bne 1f
    lda #0x40
    jmp enter_state
1:  inc v28
    lda v28
    and #15
    sta v28
    bne 2f
    jmp enter_walk
2:  ldx #0                  /* billede 0 til hoejre, 1 til venstre ... */
    lda #0
    bit dir+1
    bpl 3f
    inx
    lda #(-32 & 0xff)       /* ... og 32 punkter bagud */
3:  stx flame_side
    ldy #(-12 & 0xff)
    jsr point
    lda #12
    ldy flame_side
    jmp queue_stamp

.section ".data", "aw", @progbits
flame_side: .byte 0

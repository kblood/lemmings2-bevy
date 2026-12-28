/* Planter ($6074, states_a.rs 0x27): planten vokser frem foran figuren. */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x27
    .word step27, load_anim

.section ".text", "ax", @progbits
step27:
    lda frame
    cmp #0x1d
    bne 1f
    lda #0
    jmp enter_state
1:  inc frame
    lda frame
    cmp #0x16
    bcc 2f
    /* (x - 16 + 3 * retning, y - 8) */
    lda #(-13 & 0xff)
    bit dir+1
    bpl 3f
    lda #(-19 & 0xff)
3:  ldy #(-8 & 0xff)
    jsr point
    lda frame
    sec
    sbc #0x16
    tay
    lda #MASK_PLANT
    jmp queue_stamp
2:  rts

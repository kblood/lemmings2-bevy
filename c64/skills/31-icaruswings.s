/* Ikaros' vinger (states_a.rs 0x31, motion.rs wind_glide): stiger otte trin og
 * glider saa vandret; viften skubber. */
/* needs: lib/wind lib/drift */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x31
    .word step31, enter31

.section ".text", "ax", @progbits
enter31:
    lda #0x31
    jsr load_anim
    lda #0
    sta v28
    sta v28+1
    sta v2a
    sta v2a+1
    sta v2c+1
    lda #8
    sta v2c
    rts

step31:
    inc frame
    lda frame
    and #15
    sta frame
    jsr plan_begin
    ldy #6
    lda #1
    jsr wind_push
    cmp #0
    beq 2f
    ldx #1
    ldy #0
    asl
    bcc 1f
    ldx #0xff
    dey
1:  stx dir
    sty dir+1
2:  jsr beside
    lda v2c
    bne 3f
    dec v2c+1
3:  dec v2c
    lda v2c+1
    bmi 4f
    jsr up
4:  jsr plan_end
    jsr die_above
    bcs 9f
    lda #12
    sta head
    jsr travel
    bcc 9f
    jsr back_one
    lda #0x40
    jmp enter_state
9:  rts

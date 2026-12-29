/* Stacker ($895c, states_b.rs 0x1f): trin paa trin, skiftevis til hver side.
 * v2e: trin tilbage. */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x1f
    .word step1f, enter1f

.section ".text", "ax", @progbits
enter1f:
    jsr load_anim
    jsr hot1f
    bit dir+1
    bpl 1f
    lda #0x10
    sta frame
1:  lda #(-11 & 0xff)
    sta hot_y
    lda #12
    sta v2e
    lda #0
    sta v2e+1
    rts

/* hot_x = -8 til venstre, -7 til hoejre */
hot1f:
    lda #(-7 & 0xff)
    bit dir+1
    bpl 1f
    lda #(-8 & 0xff)
1:  sta hot_x
    rts

step1f:
    ldx frame
    inx
    cpx #0x20
    bcc 1f
    ldx #0
1:  stx frame
    txa
    and #15
    beq turn0
    cmp #7
    beq lay
    cmp #11
    beq rise
    cmp #12
    beq flip
    rts
lay:
    lda v2e+1
    bne 1f
    lda v2e
    cmp #4
    bcs 1f
    lda #0x10
    jsr snd
1:
    lda #(-7 & 0xff)
    bit dir+1
    bpl 2f
    lda #(-8 & 0xff)
2:  ldy #(-6 & 0xff)
    jsr point
    ldy #0
    lda frame
    cmp #0x10
    bcc 3f
    iny
3:  lda #MASK_STACK
    jmp queue_stamp
turn0:
    lda v2e
    bne 4f
    dec v2e+1
4:  dec v2e
    lda v2e
    ora v2e+1
    bne 5f
    /* 0x7b: som pc'en, x + 1 til venstre */
    lda #0x7b
    jsr enter_state
    bit dir+1
    bpl 6f
    inc px
    bne 6f
    inc px+1
6:  rts
5:  lda #0
    ldy #(-10 & 0xff)
    jsr point
    jsr solid_at
    beq 7f
    lda #0
    jmp enter_state
7:  lda #(-11 & 0xff)
    sta hot_y
    rts
rise:
    jsr up
    jsr up
    lda #(-9 & 0xff)
    sta hot_y
    rts
flip:
    jsr beside          /* x -= den nye retning */
    jsr reverse
    jmp hot1f

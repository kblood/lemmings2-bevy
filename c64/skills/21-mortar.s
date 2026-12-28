/* Mortar ($79f6, states_b.rs 0x21): vipper frem og tilbage, til den har
 * skudt. v28: retningen i vippet (1 eller -1). */
/* needs: lib/bomb */
.include "layout.inc"
.include "tribe.inc"
.include "lib/shot.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x21
    .word step21, enter21

.section ".text", "ax", @progbits
enter21:
    pha
    lda #1
    sta v28
    lda #0
    sta v28+1
    pla
    jmp load_anim

step21:
    jsr probe
    bne 1f
    lda #0x40
    jmp enter_state
1:  lda v28+1
    bmi 2f
    inc frame
    bne 3f
    inc frame+1
    jmp 3f
2:  lda frame
    bne 4f
    dec frame+1
4:  dec frame
3:  lda frame+1
    bpl 5f
    lda #0
    jmp enter_state
5:  lda frame
    cmp #13
    bne 6f
    lda #9
    sta frame
    sec                 /* v28 = -v28 */
    lda #0
    sbc v28
    sta v28
    lda #0
    sbc v28+1
    sta v28+1
6:  lda frame
    cmp #12
    bne 9f
    /* x = figuren + (-2 eller 1), y - 1, fart (5*dir, -5) */
    lda #1
    bit dir+1
    bpl 7f
    lda #(-2 & 0xff)
7:  ldy #(-1 & 0xff)
    jsr point
    jsr hand
    lda #5
    bit dir+1
    bpl 8f
    lda #(-5 & 0xff)
8:  ldx #(-5 & 0xff)
    jsr throw_speed
    jsr throw_bomb
    bcc 9f
    lda #0
    jmp enter_state
9:  rts

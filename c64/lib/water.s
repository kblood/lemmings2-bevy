/* Faelles for svoemmeren og kajakroeren (states_b.rs 0x83, enter.rs 0x83):
 * op af vandet. v28 != 0: paa en lav kant, ellers op paa kanten 9 punkter over
 * vandet; kalderen saetter v28 foer enter_state(0x83). */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x83
    .word step83, enter83

.section ".text", "ax", @progbits
enter83:
    lda #0x83
    jsr load_anim
    lda v28
    ora v28+1
    beq 1f
    lda #(-11 & 0xff)
    sta hot_y
    ldx #(-8 & 0xff)
    lda #(-7 & 0xff)
    bne 2f
1:  lda #(-3 & 0xff)
    sta hot_y
    ldx #(-10 & 0xff)
    lda #(-5 & 0xff)
2:  bit dir+1
    bmi 3f
    txa
3:  sta hot_x
    rts

step83:
    inc frame
    lda v28
    ora v28+1
    beq 1f
    lda frame
    cmp #3
    beq 2f
1:  lda frame
    cmp #13
    bcc 3f
2:  lda #0
    jmp enter_state
3:  /* hot_y efter billedet: $7b98[frame - 1] */
    clc
    adc #<(0x7b98 - 1)
    ldx #>(0x7b98 - 1)
    bcc 4f
    inx
4:  ldy #1
    jsr prog_fetch
    lda v28
    ora v28+1
    beq 5f
    lda prog_buf
    sec
    sbc #8
    sta hot_y
    rts
5:  lda prog_buf
    sta hot_y
    rts

/* px += A (fortegnsbyte). */
.globl shift_x
shift_x:
    ldy #0
    jsr point
    lda t_x
    sta px
    lda t_x+1
    sta px+1
    rts

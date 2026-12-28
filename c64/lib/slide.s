/* Ned ad en vaeg (pc 0x84, $9298) og op over kanten (0x85, $925c), samt
 * deres indgange: klippeklatreren, rutschebanen og klatrehaenderen. */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x84
    .word step84, enter84
    .byte 0x85
    .word step85, enter85

.section ".text.slide", "ax", @progbits
/* plads til at klatre op? ($af80) */
enter85:
    lda #0
    sta step_k
1:  lda step_k
    ldy #(-9 & 0xff)
    jsr point_dir
    jsr solid_at
    beq 2f
    inc step_k
    lda step_k
    cmp #5
    bne 1b
    lda py
    bne 3f
    dec py+1
3:  dec py
    jmp enter84
    /* x = x + k*dir - dir */
2:  lda step_k
    ldy #0
    jsr point_dir
    lda t_x
    sta px
    lda t_x+1
    sta px+1
    jsr back_one
    lda #0x85
    jsr load_anim
    lda #(-7 & 0xff)
    bit dir+1
    bpl 4f
    lda #(-8 & 0xff)
4:  sta hot_x
    rts

enter84:
    jsr probe
    bne 2f
    lda #0
    ldy #1
    jsr point
    jsr solid_at
    beq 3f
    jmp 4f
2:  lda py
    bne 1f
    dec py+1
1:  dec py
4:  jsr reverse
    jmp enter_walk
3:  lda #0x84
    jsr load_anim
    lda #2
    sta v28
    lda #0
    sta v28+1
    lda #(-8 & 0xff)
    bit dir+1
    bpl 5f
    lda #(-7 & 0xff)
5:  sta hot_x
    rts

/* NE = jord i (px, py + A - i), i < 4 */
up4:
    tay
    lda #0
    ldx #4
    jmp column

step84:
    lda #0
    jsr up4
    bne landed
    lda #(-4 & 0xff)
    jsr up4
    bne lets_go
    lda #0
    ldy #(-10 & 0xff)
    jsr point
    jsr solid_at
    beq lets_go
    inc frame
    lda frame
    cmp #8
    bcc 2f
    /* f >= 8: v28 taeller ned */
    lda v28
    bne 1f
    dec v28+1
1:  dec v28
    lda v28
    ora v28+1
    beq lets_go_frame
    lda #1
    sta frame
2:  rts
lets_go_frame:
    dec frame           /* det sidste billede gemmes ikke */
lets_go:
    jsr beside
    jsr reverse
    clc
    lda py
    adc #3
    sta py
    bcc 1f
    inc py+1
1:  lda #0
    jsr up4
    bne landed
    lda #0x40
    jmp enter_state
landed:
    lda py
    bne 1f
    dec py+1
1:  dec py
    jsr reverse
    lda #0
    jmp enter_state

step85:
    lda #0
    ldy #(-9 & 0xff)
    jsr point
    jsr solid_at
    bne 1f
    lda #0x40
    jmp enter_state
1:  inc frame
    lda frame
    cmp #5
    bcc 9f
    dec frame
    jsr reverse
    lda #0x20           /* $2a */
    jsr skilled
    bcs 9f
    lda py
    bne 2f
    dec py+1
2:  dec py
    lda #8              /* $12 */
    jsr skilled
9:  rts

.section ".data", "aw", @progbits
step_k: .byte 0

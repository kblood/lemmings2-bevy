/* Ballonen (states_a.rs 4, enter.rs 4): efter ni billeder stiger den en pixel
 * pr. trin og skubbes af viften. Et skuds spids eller en superlems arm prikker
 * hul i den (pc pricked). Ballonen selv tegner fx.c. */
/* needs: lib/wind lib/drift */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x04
    .word step04, enter04

.section ".text", "ax", @progbits
enter04:
    lda #0x04
    jsr load_anim
    lda #0
    sta v28
    sta v28+1
    sta v2a
    sta v2a+1
    rts

step04:
    inc frame
    lda frame
    cmp #0x11
    bne 1f
    lda #9
    sta frame
1:  lda frame
    cmp #8
    bcs 3f
    rts
3:  jsr plan_begin
    ldy #0x14
    lda #0
    jsr wind_push
    jsr up
    jsr plan_end
    jsr die_above
    bcc 3f
    rts
3:
    lda #0
    jsr drift
    lda #<0x61d8            /* ramt: jorden ved et af punkterne i listen */
    sta list
    lda #>0x61d8
    sta list+1
2:  lda list
    ldx list+1
    ldy #4
    jsr prog_fetch
    lda prog_buf
    ora prog_buf+1
    ora prog_buf+2
    ora prog_buf+3
    beq 9f
    clc
    lda px
    adc prog_buf+1
    sta t_x
    lda px+1
    adc prog_buf
    sta t_x+1
    bmi 4f
    clc
    lda py
    adc prog_buf+3
    sta t_y
    lda py+1
    adc prog_buf+2
    sta t_y+1
    bmi 4f
    lda t_x
    cmp level_header+16
    lda t_x+1
    sbc level_header+17
    bpl 4f
    lda t_y
    cmp level_header+18
    lda t_y+1
    sbc level_header+19
    bpl 4f
    jsr solid_at
    beq 4f
    lda #0x40
    jmp enter_state
4:  clc
    lda list
    adc #4
    sta list
    bcc 2b
    inc list+1
    bne 2b
9:  jsr pricked            /* et skuds spids i ballonen ($fd52) */
    bcc 1f
    lda #0x40
    jmp enter_state
1:  rts

/* C=1: et skud undervejs eller en flyvende superlem har spidsen i x-5..x+9,
 * y-30..y-14. Skudposterne (lib/shot) og superlemmen (skills/25) er der kun
 * paa baner med dem; ellers er adressen 0. */
.weak shots, airborne, s_how, s_tx, s_ty
pricked:
    lda #>s_how
    beq 2f
    lda s_how
    beq 2f
    jsr airborne            /* C=1: s_how gaelder stadig */
    bcc 2f
    ldx #3
1:  lda s_tx,x
    sta tip,x
    dex
    bpl 1b
    jsr inside
    bcs 9f
2:  lda #>shots
    beq 8f
    lda #0
3:  sta slot
    tax
    lda shots+26,x
    beq 5f
    lda shots+30,x          /* superlemmens plads: ovenfor */
    cmp #5
    beq 5f
    ldy #0
4:  lda shots+16,x
    sta tip,y
    inx
    iny
    cpy #4
    bne 4b
    jsr inside
    bcs 9f
5:  lda slot
    clc
    adc #32
    cmp #6*32
    bne 3b
8:  clc
9:  rts
inside:
    ldx #0
    lda #5
    ldy #15
    jsr near
    bcc 9b
    ldx #2
    lda #30
    ldy #17
/* C=1: 0 <= tip - p + A < Y paa aksen X */
near:
    sty span
    clc
    adc tip,x
    tay
    lda tip+1,x
    adc #0
    sta tip+1,x
    tya
    sec
    sbc px,x
    tay
    lda tip+1,x
    sbc px+1,x
    bne 8b
    cpy span
    bcs 8b
    sec
    rts

.section ".data", "aw", @progbits
list: .word 0
tip: .space 4, 0
slot: .byte 0
span: .byte 0

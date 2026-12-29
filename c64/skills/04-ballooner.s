/* Ballonen (states_a.rs 4, enter.rs 4): efter ni billeder stiger den en pixel
 * pr. trin og skubbes af viften. Ikke flyttet: pile og skud prikker ikke hul
 * (pc pricked); ballonen selv tegner fx.c. */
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

/* C=1: et skud undervejs har spidsen i x-5..x+9, y-30..y-14. Skudposterne
 * (lib/shot) er der kun paa baner med skud; ellers er adressen 0. */
.weak shots
pricked:
    lda #>shots
    beq 8f
    ldx #0
1:  lda shots+26,x
    ora shots+27,x
    beq 3f
    sec
    lda shots+16,x
    sbc px
    tay
    lda shots+17,x
    sbc px+1
    sta list+1              /* skraldeplads: listen er faerdig */
    tya
    clc
    adc #5
    tay
    lda list+1
    adc #0
    bne 3f
    cpy #15
    bcs 3f
    sec
    lda shots+18,x
    sbc py
    tay
    lda shots+19,x
    sbc py+1
    sta list+1
    tya
    clc
    adc #30
    tay
    lda list+1
    adc #0
    bne 3f
    cpy #17
    bcs 3f
    sec
    rts
3:  txa
    clc
    adc #32
    tax
    cpx #6*32
    bne 1b
8:  clc
    rts

.section ".data", "aw", @progbits
list: .word 0

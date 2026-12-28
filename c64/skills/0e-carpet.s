/* Det flyvende taeppe (states_a.rs 0x0e, motion.rs wind_lift): ruller sig ud i
 * 16 trin og flyver saa frem, hoejst 8 punkter over jorden uden vifte. */
/* needs: lib/wind lib/drift */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x0e
    .word step0e, enter0e

.section ".text", "ax", @progbits
enter0e:
    lda #0x0e
    jsr load_anim
    lda #0
    sta v28
    sta v28+1
    sta v2a
    sta v2a+1
    rts

step0e:
    lda frame
    cmp #0x10
    bcs 1f
    inc frame
    lda frame
    cmp #0x10
    bne 7f
    jmp up
7:  rts
1:  inc frame
    lda frame
    cmp #0x1c
    bne 2f
    lda #0x10
    sta frame
2:  lda #8
    jsr height
    /* lift = h < 0 ? -150 : (8 - h) << 6 */
    cmp #0xff
    bne 3f
    lda #<(-150)
    ldx #>(-150 & 0xffff)
    bne 4f
3:  eor #0xff
    sec
    adc #8              /* 8 - h, 1..8 */
    ldx #0
    stx lift+1
    asl
    asl
    asl
    asl
    asl
    rol lift+1
    asl
    rol lift+1
    ldx lift+1
4:  sta lift
    stx lift+1
    jsr plan_begin
    lda #2              /* wind_lift */
    jsr wind
    lda #1
    jsr wind_scaled
    clc
    lda s_y
    adc v2a
    sta wv
    lda s_y+1
    adc v2a+1
    sta wv+1
    sec
    lda wv
    sbc lift
    sta wv
    lda wv+1
    sbc lift+1
    sta wv+1
    jsr wind_rise
    jsr beside
    jsr beside
    jsr plan_end
    jsr die_above
    bcs 9f
    ldx #3
5:  lda px,x
    sta was,x
    dex
    bpl 5b
    lda #10
    jsr drift
    ldx #3
6:  lda px,x
    cmp was,x
    bne 9f
    dex
    bpl 6b
    lda #0x40
    jmp enter_state
9:  rts

.section ".data", "aw", @progbits
lift: .word 0
was: .space 4

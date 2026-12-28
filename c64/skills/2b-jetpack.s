/* Raketrygsaekken (states_a.rs 0x2b, motion.rs wind_float): flyver 150 trin,
 * holdes svaevende over jorden og styres med viften. Roegen tegnes ikke. */
/* needs: lib/wind lib/drift */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x2b
    .word step2b, enter2b

.section ".text", "ax", @progbits
enter2b:
    lda #0x2b
    jsr load_anim
    ldx #5
    lda #0
1:  sta v28,x           /* v28, v2a, v2c (ligger efter hinanden) */
    dex
    bpl 1b
    sta v2e
    sta v2e+1
    lda #0x96
    sta v2c
    rts

step2b:
    lda #12
    jsr height
    /* lift = h < 0 ? -300 : (17 - h) << 6 */
    cmp #0xff
    bne 1f
    lda #<(-300)
    ldx #>(-300 & 0xffff)
    bne 2f
1:  eor #0xff
    sec
    adc #17             /* 6..17 */
    ldx #0
    stx lift+1
    ldx #6
3:  asl
    rol lift+1
    dex
    bne 3b
    ldx lift+1
2:  sta lift
    stx lift+1
    jsr plan_begin
    lda #5              /* wind_float */
    jsr wind
    lda #2
    jsr wind_scaled
    clc
    lda s_x
    adc v28
    sta wv
    lda s_x+1
    adc v28+1
    sta wv+1
    jsr wv_bias
    jsr wv_decay
    lda wv
    sta v28
    lda wv+1
    sta v28+1
    jsr add_px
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
    jsr plan_end
    jsr die_above
    bcs 9f
    /* billedet efter retningen vandret */
    lda target_x
    cmp px
    bne 4f
    lda target_x+1
    cmp px+1
    bne 4f
    lda #4
    bne 8f
4:  lda target_x
    cmp px
    lda target_x+1
    sbc px+1
    bvc 5f
    eor #0x80
5:  bmi 6f
    lda frame           /* til hoejre */
    cmp #3
    bcc 7f
    lda #1
    bne 8f
7:  cmp #2
    beq 8f
    adc #1              /* C = 0 */
    bne 8f
6:  lda frame           /* til venstre */
    cmp #6
    beq 8f
    cmp #3
    bcc 1f
    adc #0              /* C = 1 */
    bne 8f
1:  lda #4
8:  sta frame
    lda #10
    jsr drift
    lda v2c
    bne 2f
    dec v2c+1
2:  dec v2c
    lda v2c
    ora v2c+1
    bne 3f
    lda #0x40
    jmp enter_state
3:  inc v2e
    lda v2e
    and #7
    sta v2e
9:  rts

.section ".data", "aw", @progbits
lift: .word 0

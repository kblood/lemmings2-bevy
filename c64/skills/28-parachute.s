/* Faldskaermen (states_a.rs 0x28, enter.rs 0x28, motion.rs wind_drop). Evnen
 * er varig (abilities $40); kernens fald og kast aabner skaermen. Skaermen
 * tegner fx.c. */
/* needs: lib/wind lib/drift */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x28
    .word step28, enter28

.section ".text", "ax", @progbits
enter28:
    ldx assigned
    beq 1f
    ldy #0x40
    jmp grant
1:  lda #0x28
    jsr load_anim
    lda #0
    sta v28
    sta v2a
    sta v2a+1
    lda dir
    asl
    asl
    sta v28+1
    rts

step28:
    inc frame
    lda frame
    and #15
    sta frame
    jsr plan_begin
    lda #0x10
    jsr wind
    /* x = (w_x & $3ff) >> 1, ikke wind_scaled: fortegnet laegges paa bagefter */
    lda w_x+1
    and #3
    lsr
    sta wv+1
    lda w_x
    ror
    sta wv
    bit w_left
    bpl 1f
    sec
    lda #0
    sbc wv
    sta wv
    lda #0
    sbc wv+1
    sta wv+1
1:  clc
    lda wv
    adc v28
    sta wv
    lda wv+1
    adc v28+1
    sta wv+1
    jsr wv_decay
    lda wv
    sta v28
    lda wv+1
    sta v28+1
    jsr wv_step
    jsr add_px
    lda v2a
    sta wv
    lda v2a+1
    sta wv+1
    jsr wv_decay
    lda wv
    sta v2a
    lda wv+1
    sta v2a+1
    jsr wv_step
    clc
    adc #1
    jsr add_py
    jsr plan_end
    lda #0
    sta head
    jsr travel
    bcc 9f
    ldx #3
2:  lda free_x,x
    sta px,x
    dex
    bpl 2b
    lda #0
    jmp enter_state
9:  rts

/* Glideren (states_a.rs 0x32, motion.rs wind_sink): synker og flyver to
 * punkter frem; viften loefter. */
/* needs: lib/wind lib/drift */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x32
    .word step32, enter32

.section ".text", "ax", @progbits
enter32:
    lda #0x32
    jsr load_anim
    lda #0
    sta v28
    lda dir
    sta v28+1
    lda #<(-1500)
    sta v2a
    lda #>(-1500 & 0xffff)
    sta v2a+1
    rts

step32:
    jsr plan_begin
    lda #2
    jsr wind
    lda #3
    jsr wind_scaled
    clc
    lda s_y
    adc v2a
    sta wv
    lda s_y+1
    adc v2a+1
    sta wv+1
    clc
    lda wv
    adc #0x96
    sta wv
    bcc 1f
    inc wv+1
1:  jsr wind_rise
    jsr beside
    jsr beside
    jsr plan_end
    lda #7
    sta head
    jsr travel
    bcc 9f
    cmp #0xff
    beq 2f
    jsr back_one
    lda #0
    jmp enter_state
2:  lda #0x40
    jmp enter_state
9:  rts

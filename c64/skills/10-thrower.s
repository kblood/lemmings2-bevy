/* Kasteren ($7664, lib/throws) og hans bold (pc run_ball, sweep_wide). */
/* needs: lib/throws, lib/strike */
.include "layout.inc"
.include "tribe.inc"
.include "lib/shot.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x10
    .word step10, enter10
.section ".ovl.init", "a", @progbits
    .word ball_init

.section ".text", "ax", @progbits
enter10:
    ldx #1
    jmp enter_throw
step10:
    lda #1
    jmp throws
ball_init:
    lda #<throw_ball
    sta ball_vec
    lda #>throw_ball
    sta ball_vec+1
    lda #<run_ball
    sta shot_run+2
    lda #>run_ball
    sta shot_run+3
    rts

/* A = post: kast en bold (pc throw_ball) */
.section ".text.throwball", "ax", @progbits
throw_ball:
    jsr load_shot
    lda #9
    sta seg
    jsr throw_s
    lda #4
    sta sv+S_MOV
    jmp store_shot

.section ".text.ball", "ax", @progbits
run_ball:
    clc
    lda sv+S_DIR
    adc sv+S_SPD
    and #3
    sta sv+S_DIR
    lda #0
    sta sv+S_DIR+1
    MOV LX, S_X
    MOV LY, S_Y
    lda #9
    sta seg
    jsr fall_shot
    jsr alive
    bcc 9f
    jsr sinks
    bcs 9f
    MOV LTX, S_X
    MOV LTY, S_Y
    jsr sweep_wide
    bcc 9f
    lda #0
    sta sv+S_MOV
    lda sv+S_DIR
    clc
    adc #IMG_BALL
    jmp plant
9:  rts

/* En rude med radius 2 langs linjen; C=1: (LFX, LFY) = sidste frie punkt. */
.section ".text.wide", "ax", @progbits
sweep_wide:
    jsr line_init
1:  jsr line_step
    bcc 9f
    lda #3
    sta corner
2:  ldx corner
    ldy diamond_y,x
    lda diamond_x,x
    jsr at_line
    bne 3f
    dec corner
    bpl 2b
    bmi 1b
3:  /* som var linjen flad: x - sx, og y - sy naar e - dx + dy >= 0 */
    MOV T0, L_E
    SUB T0, L_DX
    ADD T0, L_DY
    MOV LFX, LX
    SUB LFX, L_SX
    MOV LFY, LY
    lda sv+T0+1
    bmi 4f
    SUB LFY, L_SY
4:  sec
    rts
9:  clc
    rts
.section ".data", "aw", @progbits
corner: .byte 0
diamond_x: .byte 2, 4, 2, 0
diamond_y: .byte 0, 2, 4, 2

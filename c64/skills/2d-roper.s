/* Rebkasteren ($8dbe, states_b.rs 0x2d). v28: 0 pakker ud, 1 sigter, 2 kaster,
 * 3 venter, til rebet holder; v2a: figuren vender tilbage; v2c: klik tilbage. */
/* needs: lib/aim, lib/rope */
.include "layout.inc"
.include "tribe.inc"
.include "lib/shot.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x2d
    .word step2d, enter2d

.section ".text", "ax", @progbits
enter2d:
    jsr load_anim
    lda #0
    sta v28
    sta v28+1
    sta v2a
    sta v2a+1
    sta v2c+1
    lda #6
    sta v2c
    lda #(-8 & 0xff)
    sta hot_x
    jmp aim_begin

step2d:
    lda v28
    cmp #1
    bne 5f
    jsr aim_none
    bcc 2f
    lda #2
    sta v28
    jsr snd
    lda #0
    sta aim_lock
    jsr aim_off
    jmp add11
2:  lda v2c
    ora v2c+1
    bne 3f
    jsr aim_done
    jsr back_one
    lda #0
    jmp enter_state
3:  jsr probe
    beq 4f
    jmp aim2d
4:  jsr aim_done
    lda #0x40
    jmp enter_state
5:  cmp #2
    bne 7f
    lda frame
    clc
    adc #11
    cmp #0x3e
    bcc add11
    lda #3
    sta v28
    ldx #0
    lda v2a
    ora v2a+1
    beq 6f
    ldx #9
6:  stx frame
    rts
add11:
    clc
    lda frame
    adc #11
    sta frame
    rts
7:  cmp #3
    bne 8f
    lda v26
    asl
    asl
    asl
    asl
    asl
    tax
    lda shots+S_SHOWN,x
    beq 71f
    cmp #5
    beq 71f
    rts
71: jsr back_one
    lda #0
    jmp enter_state
8:  inc frame
    lda frame
    cmp #9
    bne 9f
    /* den udpakkede saettes i jorden ved (x - 2, y - 3) */
    lda #(-2 & 0xff)
    ldy #(-3 & 0xff)
    jsr point
    lda t_x
    sta sv+LFX
    lda t_x+1
    sta sv+LFX+1
    lda t_y
    sta sv+LFY
    lda t_y+1
    sta sv+LFY+1
    lda #IMG_UNPACKED
    jsr plant
    lda #0x12
    sta frame
    rts
9:  cmp #0x1d
    bcc 10f
    lda #1
    sta v28
    lda tick_index
    sta aiming
    jsr aim2d
    lda #(-8 & 0xff)
    sta hot_x
10: rts
aim2d:
    lda #<0x8f6c
    ldx #>0x8f6c
    ldy #0x1d
    jsr aim_frame
    lda #(-10 & 0xff)
    ldx frame
    cpx #0x1d
    beq 1f
    cpx #0x27
    bne 2f
1:  lda #(-8 & 0xff)
2:  sta hot_y
    rts

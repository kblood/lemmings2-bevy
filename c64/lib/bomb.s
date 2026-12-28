/* Granaten (bazooker og mortar; pc: throw_bomb, run_bomb). */
/* needs: lib/shot, lib/strike, common/crater */
.include "layout.inc"
.include "tribe.inc"
.include "lib/shot.inc"

.section ".ovl.init", "a", @progbits
    .word bomb_init

.section ".text.bomb", "ax", @progbits
bomb_init:
    lda #<run_bomb
    sta shot_run+4
    lda #>run_bomb
    sta shot_run+5
    rts

/* Kast en granat fra (TH_X, TH_Y); C=1: ingen fri post */
.globl throw_bomb
throw_bomb:
    jsr free_shot
    bcs 9f
    jsr load_shot
    lda #4
    sta sv+S_MOV
    lda #2
    sta sv+S_TYPE
    jsr bomb_tip
    jsr throw_tip
    jsr store_shot
    clc
9:  rts
/* (TH_X, TH_Y) = (t_x, t_y) */
.globl hand
hand:
    lda t_x
    sta sv+TH_X
    lda t_x+1
    sta sv+TH_X+1
    lda t_y
    sta sv+TH_Y
    lda t_y+1
    sta sv+TH_Y+1
    rts
bomb_tip:
    lda #0xc6           /* tabellen $40c6 */
    sta t_tab
    lda #0x40
    sta t_tab+1
    rts

run_bomb:
    jsr fly_turn
    bcc 9f
    jsr bomb_tip
    jsr strike
    bcc 9f
    jsr flush_plants        /* det, der allerede sidder, foer hullet */
    PUT LFX, LFY
    ldx #LFX
    lda sv,x
    sta bx
    lda sv+1,x
    sta bx+1
    lda sv+2,x
    sta by
    lda sv+3,x
    sta by+1
    sec
    lda t_x
    sbc #11
    sta t_x
    bcs 1f
    dec t_x+1
1:  sec
    lda t_y
    sbc #13
    sta t_y
    bcs 2f
    dec t_y+1
2:  lda #2
    ldy #0
    jsr queue_stamp
    jmp blast_all
9:  rts

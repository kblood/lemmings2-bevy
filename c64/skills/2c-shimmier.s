/* Klatrehaender ($9308, states_b.rs shimmy): hopper op og haenger sig i
 * loftet. v2a/v2c = stedet, haenderne holder; v28 = skridt til at traekke sig
 * op. */
/* needs: lib/column lib/air lib/slide */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x2c
    .word step2c, enter2c

.section ".ovl2.text", "ax", @progbits
enter2c:
    lda state
    sta from
    cmp #0x84
    bne 1f
    /* fra en mur: ud i loftet til den anden side */
    lda #0x2c
    jsr load_anim
    lda #15
    sta frame
    jsr hold
    lda #(-9 & 0xff)
    sta hot_y
    jsr reverse
    lda #(-8 & 0xff)
    bit dir+1
    bpl 6f
    lda #(-7 & 0xff)
6:  sta hot_x
    rts
    /* afvist under lavt loft (10 punkter) */
1:  lda #0
    ldy #0xff
    ldx #10
    jsr column
    beq 2f
    lda #0
    sta ent_ok
    rts
    /* klippeklatreren husker pc'ens jordpeger (xrec 13/14) */
2:  lda px
    sta xrec+13
    lda py
    sta xrec+14
    lda #0x2c
    jsr load_anim
    lda #0xff
    sta v2e
    sta v2e+1
    jsr up
    lda from
    cmp #0x1f
    bne 3f
    jsr up
3:  ldy #3              /* fart 3, efter en loeber 4 */
    lda from
    cmp #2
    bne 4f
    iny
4:  lda #(-8 & 0xff)
    sta hot_x
    lda #(-10 & 0xff)
    sta hot_y
    tya
    eor #0xff
    clc
    adc #1
    tax                 /* vy = -v */
    tya
    bit dir+1
    bpl 5f
    txa
5:  jmp set_velocity

/* v2a/v2c = (px, py - 10) */
hold:
    lda px
    sta v2a
    lda px+1
    sta v2a+1
    sec
    lda py
    sbc #10
    sta v2c
    lda py+1
    sbc #0
    sta v2c+1
    rts

/* NE = fast jord i (px, py + A) */
at_y:
    tay
    lda #0
    jsr point
    jmp solid_at

step2c:
    lda frame
    cmp #5
    bcc 1f
    jmp hanging
    /* hoppet op */
1:  lda abilities
    and #1
    beq 2f
    lda #<0x95b0
    ldx #>0x95b0
    bne 3f
2:  lda #<0x95a8
    ldx #>0x95a8
3:  jsr play
    lda #9
    jsr fly_low
    bcs 4f
    jmp glide_on
4:  cmp #0xff
    beq 5f
    jmp land_or_turn
    /* loftet: haeng */
5:  lda #(-8 & 0xff)
    jsr at_y
    php
    jsr down
    plp
    beq 6f
    jsr down
6:  lda #0
    sta v28
    sta v28+1
    lda #(-9 & 0xff)
    sta hot_y
    lda #15
    sta frame
    jmp hold

hanging:
    lda v2a
    sta t_x
    lda v2a+1
    sta t_x+1
    lda v2c
    sta t_y
    lda v2c+1
    sta t_y+1
    jsr solid_at
    bne 1f
    lda #0x40
    jmp enter_state
    /* step = (frame - 5) % 10 */
1:  lda frame
    sec
    sbc #5
2:  cmp #10
    bcc 3f
    sbc #10
    bcs 2b
3:  sta step
    ldx #0
    cmp #9
    bne 4f
    inx
4:  stx hooks
    cmp #2
    bcc 5f
    cmp #6
    bcc forward
    beq pull_last
    cmp #9
    bcc pull
5:  jmp finish

/* 6 */
pull_last:
    jsr dec_v28
    bpl finish
    jsr down
    jmp hook
/* 7, 8 */
pull:
    jsr dec_v28
    bmi hook
    jsr up
    jmp finish
hook:
    inc hooks
finish:
    lda hooks
    beq 3f
    ldx #4
    lda frame
    cmp #15
    bcs 1f
    ldx #14
1:  stx frame
    lda #0xff
    sta v28
    sta v28+1
    jsr hold
3:  inc frame
    lda frame
    cmp #0x19
    bcc 4f
    lda #5
    sta frame
4:  rts

/* v28 -= 1; N = negativ */
dec_v28:
    lda v28
    bne 1f
    dec v28+1
1:  dec v28
    lda v28+1
    rts

/* 2-5: et skridt frem */
forward:
    jsr beside
    lda #0
    ldy #0
    ldx #7
    jsr column
    beq 2f
    lda #(-1 & 0xff)
    ldy #0
    jsr point_dir
    jsr solid_at
    beq 1f
    jsr back_one
    lda #0
    jmp enter_state
1:  jmp blocked
    /* det nederste frie punkt 9, 8 eller 7 over foedderne */
2:  lda #9
    sta k
3:  jsr free
    beq 4f
    dec k
    lda k
    cmp #6
    bne 3b
    jmp blocked
4:  lda step
    cmp #5
    bne finish
    lda k
    cmp #8
    bcc 8f
    bne 5f
    lda #0
    sta v28
    sta v28+1
    jmp finish
    /* 9: hvor hoejt oppe er loftet? (10-12) */
5:  lda #10
    sta k
6:  jsr free
    bne 7f
    inc k
    lda k
    cmp #13
    bne 6b
    /* aabent: op over kanten eller tilbage */
    jsr back_one
    jsr back_one
    jsr back_one
    jsr back_one
    lda abilities
    and #0x28
    beq 9f
    lda py
    bne 1f
    dec py+1
1:  dec py
    lda #0x85
    jmp enter_state
9:  jsr reverse
    lda #0x84
    jmp enter_state
7:  sec
    lda k
    sbc #9
    sta v28
    lda #0
    sta v28+1
    jmp finish
    /* 7: loftet er lavere her */
8:  jsr down
    jsr down
    jmp hook

/* Z = punktet k over figuren er frit (beq) */
free:
    sec
    lda #0
    sbc k
    jmp at_y

blocked:
    lda abilities
    and #0x10
    beq 1f
    lda #0x29
    jmp enter_state
1:  jsr back_one
    jsr back_one
    lda #0x84
    jmp enter_state

.section ".data", "aw", @progbits
from: .byte 0
step: .byte 0
hooks: .byte 0
k: .byte 0

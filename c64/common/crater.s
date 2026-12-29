/* Eksplosionen for stammerne (step.rs explode, projectile.rs blast): der
 * graves et hul, og alle inden for 48 punkter kastes, ogsaa dem, der er vaek
 * (pc'en goer det). blow_up bruges af bomberen (skills/07) og kaster ogsaa
 * figuren selv; er lunten braendt (explode), forsvinder den bagefter. */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.init", "a", @progbits
    .word crater_init

.section ".ovl3.text", "ax", @progbits
crater_init:
    lda #<explode
    sta hook_explode
    lda #>explode
    sta hook_explode+1
    rts

/* Kaldes i burn_tribe med figuren i current og xrec. */
explode:
    jsr blow_up
    inc gone
    rts

/* Figuren i current og xrec (nr. tick_index) springer; bagefter ligger den der
 * igen, kastet som de andre. */
.globl blow_up
blow_up:
    lda #0
    cmp nudge                /* C = 0: et punkt til venstre for figuren */
    lda px
    sbc #11
    sta t_x
    lda px+1
    sbc #0
    sta t_x+1
    sec
    lda py
    sbc #15
    sta t_y
    lda py+1
    sbc #0
    sta t_y+1
    lda #0
    jsr fx_add          /* lysglimtet (fx.c) */
    lda #2
    ldy #0
    jsr queue_stamp
    lda #0
    cmp nudge
    lda px
    sbc #0
    sta bx
    lda px+1
    sbc #0
    sta bx+1
    lda #0
    sta nudge
    lda py
    sta by
    lda py+1
    sta by+1
    jsr store_record
    jsr xrec_store
    lda tick_index
    sta self
    lda __rc4
    sta self_at
    lda __rc5
    sta self_at+1
    jsr blast_all
    lda self
    sta tick_index
    lda self_at
    sta __rc4
    lda self_at+1
    sta __rc5
    ldy #15
5:  lda (__rc4),y
    sta current,y
    dey
    bpl 5b
    lda #9
    jsr snd
    jmp xrec_fetch

/* Alle figurer kastes vaek fra (bx, by) (pc blast; ogsaa til granaterne i
 * lib/shot.s). Current, xrec og tick_index er oedelagt bagefter. */
.globl blast_all, bx, by
blast_all:
    jsr first_record
    lda #0
    sta tick_index
1:  lda tick_index
    cmp core_state+8    /* antal figurer */
    bcs 3f
    ldy #15
2:  lda (__rc4),y
    sta current,y
    dey
    bpl 2b
    jsr xrec_fetch
    jsr blast
    bcc 4f
    jsr store_record
    jsr xrec_store
4:  jsr next_record
    inc tick_index
    bne 1b
3:  rts

/* C=1, hvis figuren blev kastet. */
blast:
    lda state
    cmp #0x19
    beq out
    sec
    lda px
    sbc bx
    sta dx
    lda px+1
    sbc bx+1
    tax
    lda dx
    jsr inside
    bcc out
    sec
    lda py
    sbc by
    sta dy
    lda py+1
    sbc by+1
    tax
    lda dy
    jsr inside
    bcs 1f
out:
    clc
    rts
    /* vx: 6 - dx/8 eller dx'/8 - 6, mod vaek fra midten */
1:  lda dx
    beq 3f
    bmi 2f
    lsr
    lsr
    lsr
    eor #0xff
    clc
    adc #7              /* 6 - (dx >> 3) */
    pha
    lda #1
    sta dir
    lda #0
    sta dir+1
    pla
    jmp 3f
2:  eor #0xff
    clc
    adc #1
    lsr
    lsr
    lsr
    sec
    sbc #6
    pha
    lda #0xff
    sta dir
    sta dir+1
    pla
3:  /* vy: -5 lige over, ellers 1 - |vx| */
    sta vx
    ldx #0xfb
    cmp #0
    beq 5f
    bmi 4f
    eor #0xff
    clc
    adc #2
    tax
    jmp 5f
4:  clc
    adc #1
    tax
5:  lda vx
    jsr set_velocity
    lda #0x41
    jsr load_anim
    sec
    rts
/* A/X = afstand: C=1, naar -47 <= d < 48 */
inside:
    clc
    adc #47
    bcc 1f
    inx
1:  cpx #0
    bne 2f
    cmp #95
    bcs 2f
    sec
    rts
2:  clc
    rts

.section ".ovl3.data", "aw", @progbits
bx: .word 0
by: .word 0
dx: .byte 0
dy: .byte 0
vx: .byte 0
self: .byte 0
self_at: .word 0
.globl nudge
nudge: .byte 0               /* obj-katapult.s: pc'ens nx er et punkt til venstre */

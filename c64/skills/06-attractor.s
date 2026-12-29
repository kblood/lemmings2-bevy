/* Attractor og dansen til den (states_a.rs 6/0x60 og 0x43, enter.rs, contact.rs).
 * Stammens numre er 0x60 + i og 0x43 + i (i = stamme - 1).
 * pc'en maerker cellerne inden for hoerevidde; her regnes det samme ud af
 * figurernes poster, naar en gaaende eller dansende spoerger: en celle er
 * maerket, naar en figur i 0x60-0x6a (ogsaa en doed) daekker den. */
.zeropage __rc6
.zeropage __rc7
.include "layout.inc"
.include "tribe.inc"

.equ REU_MUSIC, 0x53f00     /* 11 raekker a 16 celler, hoej byte foerst */
.equ ST_COUNT, 8

.section ".ovl.init", "a", @progbits
    .word music_init
.section ".ovl.states", "a", @progbits
    .byte 0x06
    .word 0, enter6
    .byte 0x43
    .word 0, enter43

.section ".ovl2.text", "ax", @progbits
music_init:
    lda #<music_touch
    sta hook_music
    lda #>music_touch
    sta hook_music+1
    lda #<pattern
    sta reu_c64
    lda #>pattern
    sta reu_c64+1
    lda #<REU_MUSIC
    sta reu_addr
    lda #>REU_MUSIC
    sta reu_addr+1
    lda #(REU_MUSIC >> 16)
    sta reu_addr+2
    lda #23
    sta reu_len
    lda #0
    sta reu_len+1
    lda #0x91
    sta reu_cmd
    jsr reu_transfer
    ldx tribe
    dex
    stx index
    txa
    clc
    adc #0x60
    tax
    lda #<step_next
    sta step_lo,x
    lda #>step_next
    sta step_hi,x
    lda #<enter6
    sta enter_lo,x
    lda #>enter6
    sta enter_hi,x
    lda index
    clc
    adc #0x43
    tax
    lda #<step_dance
    sta step_lo,x
    lda #>step_dance
    sta step_hi,x
    lda #<enter43
    sta enter_lo,x
    lda #>enter43
    sta enter_hi,x
    rts

enter6:
    lda #1
    sta music_on
    sta fresh
    lda sound
    sta snd_own
    lda index
    clc
    adc #0x60
    jsr load_anim
    ldx #>0xc000
    lda #<0xc000
    jmp period
enter43:
    lda index
    clc
    adc #0x43
    jsr load_anim
    ldx #>0xc016
    lda #<0xc016
/* v28 = billedantallet: ordet i tabellen A/X for stammen */
period:
    clc
    adc index
    bcc 1f
    inx
1:  clc
    adc index
    bcc 2f
    inx
2:  ldy #2
    jsr prog_fetch
    lda prog_buf+1
    sta v28
    lda prog_buf
    sta v28+1
    rts

step_dance:
    jsr covered
    bcs step_next
    lda #0
    jmp enter_state
step_next:
    jsr probe
    bne 1f
    lda #0x40
    jmp enter_state
1:  inc frame
    lda frame
    cmp v28
    bne 2f
    lda #0
    sta frame
2:  lda #2              /* xrec er kun laest */
    sta xrec_in
    rts

/* kontakten for en gaaende: C=1: den begyndte at danse */
music_touch:
    lda music_on
    beq 2f
    jsr covered
    bcc 2f
    jsr xrec_need
    inc v28
    bne 1f
    inc v28+1
1:  jsr random
    and #0x7f
    sta rnd
    sec                 /* (tilfaeldigt & 0x7f) - v28 <= 0 */
    lda v28
    sbc rnd
    lda v28+1
    sbc #0
    bmi 2f
    lda #0x43
    jsr enter_state
    sec
    rts
2:  clc
    rts

/* xorshift32: A = laveste byte */
random:
    ldx #13
    jsr shifted_left
    ldx #17
    jsr shifted_right
    ldx #5
    jsr shifted_left
    lda seed
    rts
/* seed ^= seed << X */
shifted_left:
    jsr copy
1:  asl work
    rol work+1
    rol work+2
    rol work+3
    dex
    bne 1b
    beq mix
shifted_right:
    jsr copy
1:  lsr work+3
    ror work+2
    ror work+1
    ror work
    dex
    bne 1b
mix:
    ldx #3
2:  lda seed,x
    eor work,x
    sta seed,x
    dex
    bpl 2b
    rts
copy:
    ldy #3
1:  lda seed,y
    sta work,y
    dey
    bpl 1b
    rts

/* C=1: cellen ved figuren er inden for en attractors hoerevidde. Kun enter6
 * kan goere en figur til attractor, saa listen over dem samles foerst, naar
 * der er kommet en ny; tilstand og sted laeses hver gang i posten, som den er
 * midt i trinnet. */
covered:
    lda fresh
    beq 1f
    jsr collect
1:  lda px+1            /* cellen: (x >> 4) + 8, (y >> 3) + 5 */
    asl
    asl
    asl
    asl
    sta cx
    lda px
    lsr
    lsr
    lsr
    lsr
    ora cx
    clc
    adc #8
    sta cx
    lda py
    lsr
    lsr
    lsr
    sta cy
    lda py+1
    and #7
    tax
    lda cy
    ora shl5,x
    clc
    adc #5
    sta cy
    lda #0
    sta seen
    ldy listed
    beq none
each:
    sty left
    lda list_lo-1,y
    sta __rc6
    lda list_hi-1,y
    sta __rc7
    ldy #6
    lda (__rc6),y
    cmp #0x60
    bcc next
    cmp #0x6b
    bcs next
    inc seen
    /* cy - (y >> 3), 0-10 */
    ldy #3
    lda (__rc6),y
    and #7
    tax
    dey
    lda (__rc6),y
    lsr
    lsr
    lsr
    ora shl5,x
    eor #0xff
    sec
    adc cy
    cmp #11
    bcs next
    asl
    tax
    /* cx - (x >> 4), 0-15 */
    dey
    lda (__rc6),y
    asl
    asl
    asl
    asl
    sta tmp
    dey
    lda (__rc6),y
    lsr
    lsr
    lsr
    lsr
    ora tmp
    eor #0xff
    sec
    adc cx
    cmp #16
    bcs next
    cmp #8
    bcc 1f
    inx
    sbc #8
1:  tay
    lda pattern,x
    and bit8,y
    beq next
    sec
    rts
next:
    ldy left
    dey
    bne each
    lda seen
    bne 2f
none:
    sta music_on        /* ingen attractor tilbage */
2:  clc
    rts

/* listed = adresserne paa posterne i 0x60-0x6a (ogsaa doede) */
collect:
    lda #<lems
    sta __rc6
    lda #>lems
    sta __rc7
    lda #0
    sta fresh
    sta listed
    ldx core_state+ST_COUNT
    beq 3f
1:  ldy #6
    lda (__rc6),y
    cmp #0x60
    bcc 2f
    cmp #0x6b
    bcs 2f
    ldy listed
    inc listed
    lda __rc6
    sta list_lo,y
    lda __rc7
    sta list_hi,y
2:  clc
    lda __rc6
    adc #16
    sta __rc6
    bcc 4f
    inc __rc7
4:  dex
    bne 1b
3:  rts

.section ".ovl2.data", "aw", @progbits
seed: .byte 0x91, 0xf4, 0x45, 0x25
work: .space 4, 0
index: .byte 0
music_on: .byte 0
rnd: .byte 0
cx: .byte 0
cy: .byte 0
tmp: .byte 0
fresh: .byte 0       /* 1: en ny attractor siden collect */
listed: .byte 0
left: .byte 0
seen: .byte 0
pattern: .space 22, 0       /* skal staa lige foer sound */
sound: .byte 0             /* stammens lyd (image.rs) */
list_lo: .space MAX_LEMS, 0
list_hi: .space MAX_LEMS, 0

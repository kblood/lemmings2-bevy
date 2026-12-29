/* Attractor og dansen til den (states_a.rs 6/0x60 og 0x43, enter.rs, contact.rs).
 * Stammens numre er 0x60 + i og 0x43 + i (i = stamme - 1).
 * pc'en maerker cellerne inden for hoerevidde; her regnes det samme ud af
 * figurernes poster, naar en gaaende eller dansende spoerger: en celle er
 * maerket, naar en figur i 0x60-0x6a (ogsaa en doed) daekker den. */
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
2:  rts

/* kontakten for en gaaende: C=1: den begyndte at danse */
music_touch:
    lda music_on
    beq 2f
    jsr covered
    bcc 2f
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

/* C=1: cellen ved figuren er inden for en attractors hoerevidde */
covered:
    lda px+1            /* cellen: x >> 4, y >> 3 */
    sta cx+1
    lda px
    ldx #4
    jsr shift_word
    sta cx
    lda py+1
    sta cx+1
    lda py
    ldx #3
    jsr shift_word
    sta cy
    lda #<lems
    sta record+1
    lda #>lems
    sta record+2
    lda core_state+ST_COUNT
    sta left
    lda #0
    sta seen
    lda left
    bne each
    jmp none
each:
    ldy #6
    jsr record
    cmp #0x60
    bcc next
    cmp #0x6b
    bcs next
    inc seen
    /* dy = cy - (y >> 3) + 5, 0-10 */
    ldy #3
    jsr record
    sta cx+1
    dey
    jsr record
    ldx #3
    jsr shift_word
    sta tmp
    sec
    lda cy
    sbc tmp
    clc
    adc #5
    cmp #11
    bcs next
    asl
    sta row
    /* dx = cx - (x >> 4) + 8, 0-15 */
    ldy #1
    jsr record
    sta cx+1
    dey
    jsr record
    ldx #4
    jsr shift_word
    sta tmp
    sec
    lda cx
    sbc tmp
    clc
    adc #8
    cmp #16
    bcs next
    ldx row
    cmp #8
    bcc 1f
    inx
    sbc #8
1:  tay
    lda #0x80
    cpy #0
    beq 3f
2:  lsr
    dey
    bne 2b
3:  and pattern,x
    beq next
    sec
    rts
next:
    clc
    lda record+1
    adc #16
    sta record+1
    bcc 1f
    inc record+2
1:  dec left
    beq 3f
    jmp each
3:  lda seen
    bne 2f
none:
    sta music_on        /* ingen attractor tilbage */
2:  clc
    rts

/* A = lav byte af (cx+1:A) >> X */
shift_word:
    sta work
1:  lsr cx+1
    ror work
    dex
    bne 1b
    lda work
    rts

/* A = postens byte Y; adressen skrives ind i instruktionen */
.section ".ovl2.data", "aw", @progbits
record:
    lda 0xffff,y
    rts
seed: .byte 0x91, 0xf4, 0x45, 0x25
work: .space 4, 0
index: .byte 0
music_on: .byte 0
rnd: .byte 0
cx: .word 0
cy: .byte 0
tmp: .byte 0
row: .byte 0
left: .byte 0
seen: .byte 0
pattern: .space 22, 0       /* skal staa lige foer sound */
sound: .byte 0             /* stammens lyd (image.rs) */

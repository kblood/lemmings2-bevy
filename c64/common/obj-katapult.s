/* Art 2 og 5: katapulten og kanonens munding venter paa et punkt ved en del,
 * baerer figuren og slynger den af (contact.rs, states_b.rs 0x5c og 0x6e).
 * Resten af objekterne staar i objects.s. */
/* kun: 2,5 */
/* needs: common/objects */
.include "layout.inc"
.include "tribe.inc"
.equ OBJ_BASE, 0xa8fc       /* OBJECTS' lave ord */
.section ".ovl.states", "a", @progbits
    .byte 0x5c
    .word step5c, enter5c
    .byte 0x6e
    .word step6e, enter6e
.globl trigger

.section ".text", "ax", @progbits
/* art 2 og 5: venter paa et bestemt punkt ved en del af objektet */
trigger:
    ldx #0
    cmp #5
    bne 1f
    ldx #1
1:  stx kind5
    lda state
    cmp trig_state,x
    beq 1f
    cmp #0x43
    bcc 2f
    cmp #0x4e
    bcs 2f
1:  rts
2:  /* delen: antal - 1 (art 5: - 2) */
    sec
    lda orec
    sbc trig_back,x
    sta part
    lda #0
    asl part
    rol
    asl part
    rol
    asl part
    rol
    sta part+1
    clc
    lda part
    adc #0x16
    sta part
    bcc 3f
    inc part+1
3:  clc
    lda part
    adc obj
    sta part
    lda part+1
    adc obj+1
    sta part+1
    jsr fetch_part
    ldx kind5
    clc
    lda pbuf
    adc trig_dx,x
    tay
    lda pbuf+1
    adc #0
    cmp px+1
    bne 9f
    cpy px
    bne 9f
    clc
    lda pbuf+2
    adc trig_dy,x
    tay
    lda pbuf+3
    adc #0
    cmp py+1
    bne 9f
    cpy py
    bne 9f
    lda orec+12
    ora orec+13
    bne 9f
    lda trig_state,x
    jsr enter_state
    lda ent_ok
    beq 9f
    lda part
    sta v2e
    lda part+1
    sta v2e+1
    /* pc'ens nx -= 1 for art 5 virker ikke: stedet er gemt inden kontakten.
     * Kun springer figuren i samme trin, er det dér, hullet kommer. */
    ldx kind5
    beq 3f
    ldy tick_index
    lda fuses,y
    cmp #1
    bne 3f
    sta nudge
3:
    lda #0xff
    sta orec+13
    lda trig_wait,x
    sta orec+10
    lda #0
    sta orec+11
    lda #10
    ldy #4
    jmp store_obj
9:  rts

enter5c:
    jsr load_anim
    lda #1
    sta dir
    lda #0
    sta dir+1
    rts
enter6e:
    jsr load_anim
    lda #0xff
    sta dir
    sta dir+1
    rts

/* punktet fra tabellen A/X (frame*4): nx = delens x + 8 + t, ny = y + A +- t */
seat:
    sta table
    stx table+1
    lda frame
    asl
    asl
    clc
    adc table
    ldx table+1
    bcc 1f
    inx
1:  ldy #4
    jsr prog_fetch
    lda v2e
    sta part
    lda v2e+1
    sta part+1
    jsr fetch_part
    clc
    lda pbuf
    adc #8
    sta px
    lda pbuf+1
    adc #0
    sta px+1
    clc
    lda px
    adc prog_buf+1
    sta px
    lda px+1
    adc prog_buf
    sta px+1
    rts

/* Katapulten baerer figuren og slynger den af. */
step5c:
    lda frame
    cmp #0x2c
    beq 2f
    bcs 4f
    inc frame
1:  lda #<0x65b2
    ldx #>0x65b2
    jsr seat
    clc
    lda pbuf+2
    adc #0x18
    sta py
    lda pbuf+3
    adc #0
    sta py+1
    clc
    lda py
    adc prog_buf+3
    sta py
    lda py+1
    adc prog_buf+2
    sta py+1
    rts
2:  lda v2e
    sta part
    lda v2e+1
    sta part+1
    jsr fetch_part
    lda pbuf+6
    cmp #5
    bne 1b
    lda #0x2d
    sta frame
    sec
    lda py
    sbc #11
    sta py
    lda py+1
    sbc #0
    sta py+1
    clc
    lda px
    adc #2
    sta px
    bcc 3f
    inc px+1
3:  lda #0x17
    jsr snd
    lda #1
    jsr snd
    lda #0
    jmp set_throw
4:  lda #9
    jsr fly_on
    bcc 7f
    cmp #0xff
    beq 5f
    lda #0x41
    jsr enter_state
    jmp crash
5:  lda free_x
    sta px
    lda free_x+1
    sta px+1
    lda free_y
    sta py
    lda free_y+1
    sta py+1
    lda #0
    sta v28
    sta v28+1
    sta v2a
    sta v2a+1
6:  lda #0x41
    jmp enter_state
7:  lda frame
    cmp #0x2d
    bne 8f
    lda v2a+1
    bmi 9f
    bne 10f
    lda v2a
    beq 9f
10: rts
9:  lda #0x2e
    sta frame
    rts
8:  cmp #0x34
    beq 6b
    inc frame
    rts

/* Skudt ud af kanonen. */
step6e:
    inc frame
    lda #<0x66c2
    ldx #>0x66c2
    jsr seat
    clc
    lda pbuf+2
    adc #12
    sta py
    lda pbuf+3
    adc #0
    sta py+1
    sec
    lda py
    sbc prog_buf+3
    sta py
    lda py+1
    sbc prog_buf+2
    sta py+1
    lda frame
    cmp #0x39
    bne 9f
    lda #1
    jsr snd
    lda #0x41
    jsr enter_state
    lda #0
    jsr set_throw
    sec
    lda #0
    sbc v28
    sta v28
    lda #0
    sbc v28+1
    sta v28+1
9:  rts


.section ".rodata", "a", @progbits
trig_state: .byte 0x5c, 0x6e
trig_back: .byte 1, 2
trig_dx: .byte 8, 0x18
trig_dy: .byte 0x18, 8
trig_wait: .byte 0x2e, 0x34

.section ".data", "aw", @progbits
kind5: .byte 0
table: .word 0

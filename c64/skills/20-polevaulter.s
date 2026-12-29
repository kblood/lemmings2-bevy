/* Stangspringer ($5788, states_a.rs vault) og tilloeb til sidst (0x6c).
 * v28 = stillingen i tabellen $58d8 (frame, dx, dy, punktbane), v2a/v2c =
 * punktbanens udgangspunkt. Punktbanerne ($386e6) ligger paa REU $53100
 * (image.rs). */
/* needs: lib/run */
.include "layout.inc"
.include "tribe.inc"

.equ SOLID_PLANE_OFF, (4 * PLANE_SIZE)

.equ REU_PATHS, 0x53100

.section ".ovl.states", "a", @progbits
    .byte 0x20
    .word step20, enter20
    .byte 0x6c
    .word step6c, load_anim

.section ".text", "ax", @progbits
enter20:
    lda #0
    sta v28
    sta v28+1
    lda #0x20
    jmp load_anim

step6c:
    inc frame
    lda frame
    cmp #0x15
    bcc 9f
    lda #0
    jmp enter_state
9:  rts

/* vrow = raekken i $58d8 for v28 (ord med hoej byte foerst) */
row:
    clc
    lda v28
    adc #<0x58d8
    pha
    lda v28+1
    adc #>0x58d8
    tax
    pla
    ldy #8
    jsr prog_fetch
    ldx #7
1:  lda prog_buf,x
    sta vrow,x
    dex
    bpl 1b
    rts

step20:
    jsr row
    /* tilloebet: to loeberskridt, saa laenge v28 < $c0 */
    lda v28+1
    bne 2f
    lda v28
    cmp #0xc0
    bcs 2f
    jsr run_step
    bcs 1f
    jsr run_step
    bcc 3f
1:  lda #0
    jmp enter_state
3:  lda v28+1
    bne 2f
    lda v28
    cmp #0x98
    bne 2f
    lda #0x44
    ldy #0
    jsr point_dir
    jsr solid_at
    bne 2f
    lda #0x6c
    jmp enter_state
2:  clc
    lda v28
    adc #8
    sta v28
    bcc 4f
    inc v28+1
4:  lda vrow+1
    sta frame
    lda vrow
    sta frame+1
    /* travel(10) mod (px + dx*dir, py - dy): fly_on med en fart, der straks
     * gemmes vaek igen */
    ldx #3
5:  lda v28,x
    sta keep,x
    dex
    bpl 5b
    lda v2c
    sta keep+4
    lda v2c+1
    sta keep+5
    lda fall
    sta keep+6
    lda fall+1
    sta keep+7
    lda vrow+3
    ldx vrow+2
    jsr by_dir
    sta v28
    stx v28+1
    sec
    lda #0
    sbc vrow+5
    sta v2a
    lda #0
    sbc vrow+4
    sta v2a+1
    lda #10
    jsr fly_on
    lda #0
    rol
    sta flies
    ldx #3
6:  lda keep,x
    sta v28,x
    dex
    bpl 6b
    lda keep+4
    sta v2c
    lda keep+5
    sta v2c+1
    lda keep+6
    sta fall
    lda keep+7
    sta fall+1
    lda flies
    bne leap
    /* v28 < $b0: banen udgaar fra (px, py - $47) */
    lda v28+1
    bne 7f
    lda v28
    cmp #0xb0
    bcs 7f
    lda px
    sta v2a
    lda px+1
    sta v2a+1
    sec
    lda py
    sbc #0x47
    sta v2c
    lda py+1
    sbc #0
    sta v2c+1
7:  clc
    lda ticks_left          /* i hurtig fart kun i omgangens sidste trin (pc: left) */
    bne 8f
    jsr path
8:
    ldx #0
    stx flies
    bcc 2f
    /* stoppet: tidligt er det slut, sent springer den */
    sta rest
    lda v28+1
    bne 1f
    lda v28
    cmp #0xc8
    bcs 1f
    lda #0x6c
    jmp enter_state
1:  lda rest
    cmp #0x11
    bcs 3f
    lda v28
    cmp #0xb0
    bne 3f
    lda v28+1
    cmp #1
    beq 2f
3:  inc flies
    /* v28 >= $1b8 */
2:  lda v28+1
    beq 4f
    lda v28
    cmp #0xb8
    bcs leap
4:  lda flies
    bne leap
    rts

leap:
    lda #0x41
    jsr enter_state
    jsr row
    lda vrow+3
    sta vx
    lda vrow+2
    sta vx+1
    ora vx
    bne 2f
    lda v28+1
    bne 2f
    lda v28
    cmp #0xe1
    bcs 2f
    lda #2
    sta vx
2:  lda vx
    ldx vx+1
    jsr by_dir
    pha
    sec
    lda #0
    sbc vrow+5
    tax
    pla
    jmp set_velocity

/* A/X = et ord -> spejlet, naar figuren gaar til venstre */
by_dir:
    bit dir+1
    bpl 1f
    eor #0xff
    clc
    adc #1
    pha
    txa
    eor #0xff
    adc #0
    tax
    pla
1:  rts

/* pc path(): en prikket bane fra (v2a, v2c). C = 1: stoppet af jorden,
 * A = hvor mange punkter der var igen. Som paa pc'en foelger ordets plads med
 * fra punkt til punkt, saa en bane ud over banens side laeser raekken over
 * eller under. */
path:
    /* antallet: v28 >> 1 under $80, ellers banens eget (0) */
    ldx #0
    lda v28+1
    bne 1f
    lda v28
    bmi 1f
    lsr
    tax
1:  stx count
    /* a = tabellen + ordet paa (nummer * 2) */
    lda vrow+7
    asl
    sta at
    lda #0
    rol
    sta at+1
    jsr byte_next
    pha
    jsr byte_next
    sta at
    pla
    sta at+1
    jsr byte_next
    ldx count
    bne 2f
    sta count
2:  jsr byte_next       /* dx */
    ldx #0
    cmp #0x80
    bcc 3f
    dex
3:  jsr by_dir
    clc
    adc v2a
    sta t_x
    txa
    adc v2a+1
    sta t_x+1
    jsr byte_next       /* dy */
    ldx #0
    cmp #0x80
    bcc 4f
    dex
4:  clc
    adc v2c
    sta t_y
    txa
    adc v2c+1
    sta t_y+1
    lda #0
    sta low
    jsr solid_at
    beq 1f
    lda count
    sec
    rts
1:  lda t_at
    sta dot
    lda t_at+1
    sta dot+1
    lda t_x
    and #15
    sta dot_bit
next_dot:
    dec count
    bne 2f
    clc
    rts
    /* retningen 0..15: hoejre halvbyte foerst */
2:  jsr byte_next
    ldx low
    bne 3f
    lsr
    lsr
    lsr
    lsr
    /* samme byte igen naeste gang */
    pha
    lda at
    bne 1f
    dec at+1
1:  dec at
    pla
    jmp 4f
3:  and #15
4:  pha
    lda low
    eor #1
    sta low
    pla
    bit dir+1
    bpl 5f
    clc
    adc #8
    and #15
5:  cmp #8
    bcc 6f
    eor #0xff
    clc
    adc #17
    and #7
6:  tax
    lda step_x,x
    beq 8f
    bmi 7f
    inc dot_bit
    lda dot_bit
    cmp #16
    bcc 8f
    lda #0
    sta dot_bit
    lda #2
    ldy #0
    jsr dot_move
    jmp 8f
7:  dec dot_bit
    bpl 8f
    lda #15
    sta dot_bit
    lda #(-2 & 0xff)
    ldy #0xff
    jsr dot_move
8:  lda step_y,x
    beq 1f
    bmi 9f
    lda row_stride
    ldy #0
    jsr dot_move
    jmp 1f
9:  sec
    lda #0
    sbc row_stride
    ldy #0xff
    jsr dot_move
1:  lda dot+1
    bpl 2f
    jmp next_dot            /* over jorden i hukommelsen */
2:
    /* byten: ordets hoeje (plads + 1) har de otte punkter til venstre */
    lda dot_bit
    lsr
    lsr
    lsr
    eor #1
    clc
    adc dot
    sta reu_addr
    lda dot+1
    adc #>SOLID_PLANE_OFF
    sta reu_addr+1
    lda #(SOLID_PLANE_OFF >> 16)
    adc #0
    sta reu_addr+2
    jsr one_byte
    lda dot_bit
    and #7
    tax
    lda bits,x
    and one
    bne 3f
    jmp next_dot
3:  lda count
    sec
    rts
/* dot += Y:A; bevarer X */
dot_move:
    clc
    adc dot
    sta dot
    tya
    adc dot+1
    sta dot+1
    rts

/* A = byten paa punktbanernes plads "at", som taelles op */
byte_next:
    clc
    lda at
    adc #<REU_PATHS
    sta reu_addr
    lda at+1
    adc #>REU_PATHS
    sta reu_addr+1
    lda #(REU_PATHS >> 16)
    sta reu_addr+2
    inc at
    bne one_byte
    inc at+1
one_byte:
    lda #<one
    sta reu_c64
    lda #>one
    sta reu_c64+1
    lda #1
    sta reu_len
    lda #0
    sta reu_len+1
    lda #0x91
    sta reu_cmd
    jsr reu_transfer
    lda one
    rts

.section ".rodata", "a", @progbits
step_x: .byte 0, 1, 1, 1, 0, 0xff, 0xff, 0xff
step_y: .byte 0xff, 0xff, 0, 1, 1, 1, 0, 0xff
bits: .byte 0x80, 0x40, 0x20, 0x10, 8, 4, 2, 1

.section ".data", "aw", @progbits
vrow: .space 8
keep: .space 8
vx: .space 2
at: .space 2
count: .byte 0
low: .byte 0
one: .byte 0
dot: .word 0
dot_bit: .byte 0
flies: .byte 0
rest: .byte 0

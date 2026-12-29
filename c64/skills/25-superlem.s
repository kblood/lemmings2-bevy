/* Superlem (states_b.rs super_flight, enter.rs 0x25): flyver mod musen i lige
 * stykker paa 8 punkter, bremser ved den og falder ned igen; stoeder den paa
 * noget, bliver den kastet. Stadiet (pc: skudpostens +$1a) er 1 afsaet, 2/3
 * ligeud (mest vandret/lodret), 4 drejer, 5-9 landing.
 *
 * pc'en laegger posten i en af de seks skudpladser. Her er den for sig, men paa
 * baner med skud (lib/shot) optager den ogsaa en plads (v26, art 5). Der er
 * hoejst en superlem ad gangen: en figur i tilstand 0x25 spaerrer for den naeste. */
/* needs: lib/move */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x25
    .word step25, enter25

.section ".text", "ax", @progbits
.weak shots, free_shot, hold_shot, drop_shot
enter25:
    jsr airborne        /* en anden flyver allerede? */
    bcs 1f
    lda #>shots
    beq 2f
    jsr free_shot
    bcs 1f
    sta v26
    ldx #5
    jsr hold_shot
2:  lda #0x25
    jsr load_anim       /* holdt den et kast, slippes den nye plads (som pc'en) */
    lda #0x29
    sta snd_own
    lda stat
    ora #8              /* holder skud */
    sta stat
    lda #1
    ldx #>shots
    beq 3f
    jsr slot
    lda shots+26,x
3:  sta s_how
    lda px
    sta s_tx
    lda px+1
    sta s_tx+1
    lda py
    sta s_ty
    lda py+1
    sta s_ty+1
    rts
1:  lda #0
    sta ent_ok
    rts

/* X = pladsen i shots */
slot:
    lda v26
    .rept 5
    asl
    .endr
    tax
    rts

/* C=1: en figur flyver som superlem. */
.globl airborne, s_how, s_tx, s_ty
airborne:
    lda #<lems
    sta scan+1
    lda #>lems
    sta scan+2
    ldx core_state+8    /* antal figurer */
    beq 3f
1:  ldy #13             /* gone */
    jsr scan
    bne 2f
    ldy #6              /* state */
    jsr scan
    cmp #0x25
    bne 2f
    sec
    rts
2:  clc
    lda scan+1
    adc #16
    sta scan+1
    bcc 4f
    inc scan+2
4:  dex
    bne 1b
3:  clc
    rts
/* retter sig selv: i .data, saa rettelsen overlever, at koden hentes igen */
.section ".data.scan", "aw", @progbits
scan:
    lda 0xffff,y
    rts
.section ".text", "ax", @progbits

/* A = tilstanden efter flyvningen */
finish:
    pha
    jsr let_go
    pla
    jmp enter_state
let_go:
    lda stat
    and #0xf7
    sta stat
    lda #0
    sta s_how
    ldx #>shots
    beq 1f
    lda v26
    jmp drop_shot
1:  rts

step25:
    lda #(-9 & 0xff)
    sta hot_x
    lda #(-16 & 0xff)
    sta hot_y
    lda s_how
    sta how
    cmp #1
    bne 2f
    jsr probe
    bne 1f
    lda #0x40
    bne finish
1:  lda frame
    cmp #0x13
    bcs 1f
    inc frame
    rts
1:  lda #7
    jsr sub_py
2:  lda how
    beq 3f
    cmp #4
    bcs 3f
    jsr steer
3:  lda how
    cmp #4
    bne 6f
    lda frame
    cmp #0x2c
    bne 4f
    lda #5
    sta how
    sta s_how
    lda #0x33
    sta frame
    lda #8
    jsr add_y
    jmp 6f
4:  jsr turn
6:  lda how
    beq 7f
    cmp #5
    bcs 7f
    jmp arm
7:  cmp #5
    bne not5
    inc frame
    lda frame
    cmp #0x40
    bcs 9f
    /* py -= $8516[(frame - $34) * 2] */
    sec
    sbc #0x34
    asl
    clc
    adc #<0x8516
    ldx #>0x8516
    bcc 8f
    inx
8:  ldy #2
    jsr prog_fetch
    sec
    lda py
    sbc prog_buf+1
    sta py
    lda py+1
    sbc prog_buf
    sta py+1
    lda #0
    ldy #(-9 & 0xff)
    jsr point
    jsr solid_at
    beq 11f
    jmp bump
11: rts
9:  lda #6
    sta how
    lda #0x3f
    sta frame
not5:
    lda how
    cmp #6
    bne not6
    sta s_how
    ldx #3
1:  lda px,x
    sta target_x,x
    dex
    bpl 1b
    clc
    lda target_y
    adc #3
    sta target_y
    bcc 2f
    inc target_y+1
2:  jsr up
    lda #0
    sta head
    jsr travel
    bcs 4f
    inc frame
    lda frame
    cmp #0x50
    bcc 3f
    lda #0x40
    sta frame
3:  rts
4:  lda #7
    sta how
    lda #0x4f
    sta frame
not6:
    lda how
    cmp #7
    bne 1f
    sta s_how
    lda frame
    cmp #0x53
    bcc 3f
    lda #8
    sta how
    lda #11
    sta frame
1:  lda how
    cmp #8
    bne 2f
    sta s_how
    lda frame
    cmp #0x13
    bcc 3f
    lda #9
    sta how
    lda #12
    sta frame
2:  lda how
    cmp #9
    bne 9f
    sta s_how
    lda frame
    bne 4f
    jmp finish          /* A = 0: gaar */
4:  dec frame
9:  rts
3:  inc frame
    rts

/* Stadie 1-3: maalet er musen (p+8, p+$a). */
steer:
    lda px
    sta s_x0
    lda px+1
    sta s_x0+1
    lda py
    sta s_y0
    lda py+1
    sta s_y0+1
    sec
    lda kmouse_x
    sbc px
    sta s_vx
    lda kmouse_x+1
    sbc px+1
    sta s_vx+1
    sec
    lda kmouse_y
    sbc py
    sta s_vy
    lda kmouse_y+1
    sbc py+1
    sta s_vy+1
    /* a = |dx|, b = |dy| */
    ldx #0
    jsr magnitude
    ldx #2
    jsr magnitude
    lda s_a+1
    ora s_b+1
    bne far
    lda s_a
    cmp #8
    bcs far
    lda s_b
    cmp #8
    bcs far
    lda how
    cmp #1
    bne 1f
    lda #7              /* tilbage paa jorden */
    jsr add_y
    lda #9
    sta how
    sta s_how
    lda #12
    sta frame
    rts
1:  /* bremser: farten bliver den modsatte af den sidste */
    ldx #2
2:  sec
    lda #0
    sbc s_ox,x
    sta s_vx,x
    lda #0
    sbc s_ox+1,x
    sta s_vx+1,x
    dex
    dex
    bpl 2b
    ldx #1
    ldy #0
    lda s_vx+1
    bpl 3f
    ldx #0xff
    dey
3:  stx dir
    sty dir+1
    lda #4
    sta how
    sta s_how
    rts
far:
    lda s_vx+1
    jsr sign_of
    sta s_sx
    lda s_vy+1
    jsr sign_of
    sta s_sy
    /* mest vandret (a > b) eller lodret */
    lda s_b
    cmp s_a
    lda s_b+1
    sbc s_a+1
    bcs 1f
    lda #2
    ldx s_a
    ldy s_a+1
    jmp 2f
1:  lda #3
    ldx s_b
    ldy s_b+1
2:  sta s_how
    /* linjefejlen: max(a, b) >> 1 */
    tya
    lsr
    sta s_err+1
    txa
    ror
    sta s_err
    jsr angle
    clc
    adc #0x14
    sta frame
    jsr fly_straight
    /* afstanden fra det nye sted til det gamle */
    sec
    lda s_x0
    sbc px
    sta s_ox
    lda s_x0+1
    sbc px+1
    sta s_ox+1
    sec
    lda s_y0
    sbc py
    sta s_oy
    lda s_y0+1
    sbc py+1
    sta s_oy+1
    rts

/* A = hoej byte -> 1 eller -1 (fortegnsbyte) */
sign_of:
    cmp #0x80
    lda #1
    bcc 1f
    lda #0xff
1:  rts

/* s_a+X = |s_vx+X| */
magnitude:
    lda s_vx,x
    sta s_a,x
    lda s_vx+1,x
    sta s_a+1,x
    bpl 1f
    sec
    lda #0
    sbc s_a,x
    sta s_a,x
    lda #0
    sbc s_a+1,x
    sta s_a+1,x
1:  rts

/* pc fly_straight: 8 punkter langs linjen (Bresenham med s_err). */
fly_straight:
    lda #8
    sta s_n
1:  lda s_how
    cmp #2
    bne 3f
    lda s_sx
    jsr add_px
    ldx #s_b-s_a        /* e -= |vy| */
    jsr take
    bcs 4f
    lda s_sy
    jsr add_y
    ldx #0
    jsr give_back
    jmp 4f
3:  lda s_sy
    jsr add_y
    ldx #0              /* e -= |vx| */
    jsr take
    bcs 4f
    lda s_sx
    jsr add_px
    ldx #s_b-s_a
    jsr give_back
4:  dec s_n
    bne 1b
    rts
/* s_err -= s_a+X; C=0: negativ */
take:
    sec
    lda s_err
    sbc s_a,x
    sta s_err
    lda s_err+1
    sbc s_a+1,x
    sta s_err+1
    bvc 1f
    eor #0x80
1:  asl
    lda #0
    rol                 /* C = fortegnet */
    eor #1
    lsr
    rts
give_back:
    clc
    lda s_err
    adc s_a,x
    sta s_err
    lda s_err+1
    adc s_a+1,x
    sta s_err+1
    rts

add_y:
    jmp add_py
/* py -= A */
sub_py:
    eor #0xff
    clc
    adc #1
    jmp add_py

/* pc angle(dx, dy): retningen 0-31 efter tabellen paa $4034. */
angle:
    ldx #0
    jsr eighth
    sta s_qx
    ldx #2
    jsr eighth
    sta s_qy
    /* i = b*9 + a i 1. og 3. kvadrant, ellers a*9 + b */
    lda s_vx+1
    eor s_vy+1
    bmi 1f
    lda s_qy
    ldx s_qx
    jmp 2f
1:  lda s_qx
    ldx s_qy
2:  sta s_n
    asl
    asl
    asl
    clc
    adc s_n
    stx s_n
    adc s_n
    clc
    adc #<0x4034
    ldx #>0x4034
    bcc 3f
    inx
3:  ldy #1
    jsr prog_fetch
    ldy #0
    lda s_vy+1
    bpl 4f
    ldy #2
4:  lda s_vx+1
    bpl 5f
    iny
5:  lda prog_buf
    clc
    adc quadrant,y
    bcs 6f
    cmp #32
    bcc 7f
6:  lda #0
7:  rts
/* A = |q(v)|: v < 0 ? min(-(v >> 3), 8) : min((v >> 3) + 1, 8), 0 for 0 */
eighth:
    lda s_vx,x
    ora s_vx+1,x
    beq 9f
    lda s_vx+1,x
    bmi 2f
    jsr shift3
    bne 8f              /* hoej byte: over 8 */
    lda s_t
    cmp #8
    bcs 8f
    adc #1
    rts
2:  /* -(v >> 3) = (-v + 7) >> 3 */
    clc
    lda s_a,x
    adc #7
    sta s_t
    lda s_a+1,x
    adc #0
    jsr shift_t
    bne 8f
    lda s_t
    cmp #9
    bcc 9f
8:  lda #8
9:  rts
shift3:
    lda s_vx,x
    sta s_t
    lda s_vx+1,x
/* (A, s_t) >>= 3; A = hoej byte */
shift_t:
    ldy #3
1:  lsr
    ror s_t
    dey
    bne 1b
    ora #0
    rts

/* Stadie 4: en tur rundt efter tabellen paa $8496 (dx, fart i y). */
turn:
    sec
    lda frame
    sbc #0x14
    asl
    asl
    clc
    adc #<0x8496
    ldx #>0x8496
    bcc 1f
    inx
1:  ldy #4
    jsr prog_fetch
    lda frame
    cmp #0x1c
    bcc 2f
    cmp #0x2c
    bcs 2f
    inc frame
    bne 3f
2:  dec frame
3:  lda frame
    cmp #0x14
    bcs 4f
    lda #0x33
    sta frame
4:  clc
    lda px
    adc prog_buf+1
    sta px
    lda px+1
    adc prog_buf
    sta px+1
    lda prog_buf+3
    sta s_vy
    lda prog_buf+2
    sta s_vy+1
    clc
    lda py
    adc s_vy
    sta py
    lda py+1
    adc s_vy+1
    sta py+1
    rts

/* Stadie 1-4: det er den udstrakte arm, der rammer. */
arm:
    sec
    lda frame
    sbc #0x14
    sta s_n             /* retningen 0-31 */
    and #7
    asl
    asl
    clc
    adc #<0x40e6
    ldx #>0x40e6
    bcc 1f
    inx
1:  ldy #4
    jsr prog_fetch
    /* (a, b), drejet: (a, b), (-b, a), (-a, -b), (b, -a) */
    ldx #3
2:  lda prog_buf,x
    sta s_t,x
    dex
    bpl 2b
    lda s_n
    lsr
    lsr
    lsr
    and #3
    tay
    beq 5f
3:  /* en kvart drejning: (x, y) -> (-y, x); ordene har hoej byte foerst */
    lda s_t
    pha
    lda s_t+1
    pha
    sec
    lda #0
    sbc s_t+3
    sta s_t+1
    lda #0
    sbc s_t+2
    sta s_t
    pla
    sta s_t+3
    pla
    sta s_t+2
    dey
    bne 3b
5:  ldx #3
6:  lda px,x
    sta s_at,x
    dex
    bpl 6b
    /* maalet = figuren + armen; vejen gaar fra den gamle spids */
    clc
    lda s_at
    adc s_t+1
    sta target_x
    lda s_at+1
    adc s_t
    sta target_x+1
    clc
    lda s_at+2
    adc s_t+3
    sta target_y
    lda s_at+3
    adc s_t+2
    sta target_y+1
    lda s_tx
    sta px
    lda s_tx+1
    sta px+1
    lda s_ty
    sta py
    lda s_ty+1
    sta py+1
    jsr up
    ldx #3
7:  lda target_x,x
    sta s_tx,x
    dex
    bpl 7b
    lda #0
    sta head
    jsr travel
    bcs bump
    ldx #3
8:  lda s_at,x
    sta px,x
    dex
    bpl 8b
    lda #(-7 & 0xff)
    sta hot_x
    lda #(-8 & 0xff)
    sta hot_y
    rts

/* Stoedt paa noget: kastet med den fart, den havde. */
bump:
    ldx #3
1:  lda free_x,x
    sta px,x
    dex
    bpl 1b
    jsr let_go
    ldx #1
    ldy #0
    lda s_vx+1
    bpl 2f
    ldx #0xff
    dey
2:  stx dir
    sty dir+1
    lda #0
    ldy #(-1 & 0xff)
    jsr point
    jsr liquid
    cmp #1
    bne 3f
    jsr up
    lda #0x5d
    jmp enter_state
3:  lda s_vy+1
    bpl 5f
    lda #9
    sta s_n
4:  jsr down
    jsr probe
    bne 6f
    dec s_n
    bne 4b
    /* opad: rund ned (v >> 3); nedad og vandret vaek fra 0 */
5:  ldx #2
    jsr thrown
    pha
    ldx #0
    jsr thrown
    tay
    pla
    tax
    tya
    jsr set_velocity
    lda #0x41
    jmp enter_state
6:  lda #0x42
    jmp enter_state

/* A = s_vx+X / 8, vaek fra 0 naar positiv, ned naar negativ; holdt i -8..8 */
thrown:
    lda s_vx+1,x
    bmi 1f
    clc
    lda s_vx,x
    adc #7
    sta s_t
    lda s_vx+1,x
    adc #0
    jsr shift_t
    bne 8f
    lda s_t
    cmp #9
    bcc 9f
8:  lda #8
9:  rts
1:  jsr shift3          /* de tre fortegnsbit skubbes ind nedenfor */
    ora #0xe0
    cmp #0xff
    bne 3f
    lda s_t
    cmp #0xf8
    bcs 9b
3:  lda #0xf8
    rts

.section ".rodata", "a", @progbits
quadrant: .byte 0, 8, 0x18, 0x10

.section ".data", "aw", @progbits
how: .byte 0
s_how: .byte 0
s_x0: .word 0
s_y0: .word 0
s_vx: .word 0       /* p+8, p+$a */
s_vy: .word 0
s_ox: .word 0       /* p+4, p+6 */
s_oy: .word 0
s_a: .word 0        /* |vx|, |vy| */
s_b: .word 0
s_tx: .word 0       /* spidsen, p+$10, p+$12 */
s_ty: .word 0
s_err: .word 0
s_sx: .byte 0
s_sy: .byte 0
s_qx: .byte 0
s_qy: .byte 0
s_n: .byte 0
s_t: .space 4
s_at: .space 4

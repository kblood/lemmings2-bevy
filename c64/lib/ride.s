/* Faelles for skiloeber (0x1e) og rulleskoejter (0x0d): surface.rs ride,
 * show_ride, roll og ride_fall, enter.rs.
 * v28: farten i sekstendedele (hoej: hen ad, lav: op/ned), v2a-v2c: de fire
 * sidste haeldninger, v2e lav: er allerede flyttet i dette trin, v2e hoej:
 * skiens haeldning. A = 1 for ski, 0 for rulleskoejter. */
.include "layout.inc"
.include "tribe.inc"

.section ".text", "ax", @progbits

/* ---------- indgangene ---------- */
.globl enter_ride_ground, enter_ride_air
/* A = tilstanden (0x1e/0x0d), X = lufttilstanden, Y = startfart */
enter_ride_ground:
    sta rtmp
    stx air
    sty start
    lda state
    sta old
    lda rtmp
    jsr load_anim
    lda rtmp
    cmp #0x1e
    bne 1f
    jsr ride_hot
1:  lda #0
    sta v2e
    lda old
    cmp air
    beq 9f
    ldx #0
    stx v28
    stx v2a
    stx v2a+1
    stx v2c
    stx v2c+1
    lda start
    bit dir+1
    bpl 2f
    eor #0xff
    clc
    adc #1
2:  sta v28+1
9:  rts

/* A = 0x87 eller 0x88: farten begraenses til 5 og kastes. */
enter_ride_air:
    sta rtmp
    jsr load_anim
    lda rtmp
    cmp #0x87
    bne 1f
    jsr ride_hot
1:  lda #0
    sta v2e
    lda v2a
    ldx v2a+1
    jsr clamp5
    pha
    lda v28
    ldx v28+1
    jsr clamp5
    sta rtmp
    pla
    tax
    lda rtmp
    jmp set_velocity
/* A/X = ord -> A i -5..5 */
clamp5:
    cpx #0x80
    bcs 2f
    cpx #0
    bne 1f
    cmp #6
    bcc 9f
1:  lda #5
    rts
2:  cpx #0xff
    bne 3f
    cmp #0xfb
    bcs 9f
3:  lda #0xfb
9:  rts

ride_hot:
    ldx #(-7 & 0xff)
    bit dir+1
    bpl 1f
    ldx #(-8 & 0xff)
1:  stx hot_x
    rts

set_kind:
    sta skis
    tax
    lda #0x0d
    cpx #0
    beq 1f
    lda #0x1e
1:  sta me
    rts

/* Farten: hen ad 2-5 punkter, hoejst 5 op eller ned. */
limit_speed:
    lda v28+1
    bmi 3f
    cmp #0x20
    bcs 1f
    lda #0x20
1:  cmp #0x51
    bcc 5f
    lda #0x50
    bne 5f
3:  cmp #0xb0
    bcs 4f
    lda #0xb0
4:  cmp #0xe1
    bcc 5f
    lda #0xe0
5:  sta v28+1
    lda v28
    bmi 6f
    cmp #0x51
    bcc 9f
    lda #0x50
    sta v28
    rts
6:  cmp #0xb0
    bcs 9f
    lda #0xb0
    sta v28
9:  rts

/* A = |v28 hoej| >> 4 */
speed_of:
    lda v28+1
    jsr abs8
    lsr
    lsr
    lsr
    lsr
    rts
abs8:
    cmp #0x80
    bcc 1f
    eor #0xff
    clc
    adc #1
1:  rts
/* A / 16 mod nul */
sixteenth:
    cmp #0x80
    php
    jsr abs8
    lsr
    lsr
    lsr
    lsr
    plp
    bcc 9f
    eor #0xff
    clc
    adc #1
9:  rts

/* afstanden til jorden under/over figuren: op negativ, ned positiv */
slope:
    lda #0
    tay
    jsr point
    jsr solid_at
    beq 3f
    lda #1
    sta k
1:  lda #0
    sec
    sbc k
    tay
    lda #0
    jsr point
    jsr solid_at
    beq 2f
    inc k
    lda k
    cmp #11
    bne 1b
2:  lda #0
    sec
    sbc k
    rts
3:  lda #1
    sta k
4:  ldy k
    lda #0
    jsr point
    jsr solid_at
    bne 5f
    inc k
    lda k
    cmp #12
    bne 4b
5:  lda k
    sec
    sbc #1
    rts

/* billedet efter farten: A = |vx|, X = |vy| */
roll:
    stx rtmp
    cmp rtmp
    bcs 1f
    lda rtmp
1:  asl
    clc
    adc #<0x43cc
    ldx #>0x43cc
    bcc 2f
    inx
2:  ldy #2
    jsr prog_fetch
    clc
    lda frame
    adc prog_buf+1
    sta frame
    lda frame+1
    adc prog_buf
    sta frame+1
    bne 9f
    lda frame
    cmp #0x13
    bcc 9f
    sbc #0x10
    sta frame
9:  rts
roll_v:
    lda v2a
    jsr abs8
    tax
    lda v28
    jsr abs8
    jmp roll

save_pos:
    ldx #3
1:  lda px,x
    sta before,x
    dex
    bpl 1b
    rts
restore_pos:
    ldx #3
1:  lda before,x
    sta px,x
    dex
    bpl 1b
    rts

/* ---------- et trin paa jorden ---------- */
.globl ride
ride:
    jsr set_kind
    jsr up
    lda py
    sta start_y
    jsr limit_speed
    jsr speed_of
    sta speed
    sta left
    lda v28
    jsr sixteenth
    sec
    sbc #5
    sta lim
each_pixel:
    lda left
    bne 1f
    jmp ridden
1:  dec left
    jsr save_pos
    jsr beside
    jsr slope
    sta d
    ldx #0
    cmp #0x80
    bcc 2f
    dex
2:  clc
    adc py
    sta py
    txa
    adc py+1
    sta py+1
    /* de fire sidste haeldninger, nyeste foerst */
    lda d
    sta past
    lda v2a+1
    sta past+1
    lda v2a
    sta past+2
    lda v2c+1
    sta past+3
    ldx #1
3:  lda past,x
    sta v2a,x
    lda past+2,x
    sta v2c,x
    dex
    bpl 3b
    /* stod figuren mod en vaeg (op mere end farten op/ned tillader)? */
    lda past
    sta v2a+1
    lda past+1
    sta v2a
    lda past+2
    sta v2c+1
    lda past+3
    sta v2c
    ldx #0
4:  inx
    cpx speed
    bcs 6f
    sec
    lda past-1,x
    sbc lim
    bvc 5f
    eor #0x80
5:  bpl 4b
    jmp wall
    /* gaar det nedad? */
6:  lda speed
    cmp #4              /* C = fart >= 4: +1, ellers +2 */
    lda #2
    bcc 7f
    lda #1
7:  clc
    adc past+2
    clc
    adc past+3
    sta rtmp
    lda past
    clc
    adc past+1
    sta k
    sec
    lda rtmp
    sbc k
    bpl 8f
    jmp drops
8:  ldx #3
9:  lda px,x
    sta at,x
    dex
    bpl 9b
    lda skis
    beq 10f
    jsr down
10: ldx #0
    lda d
    bne 11f
    inx
11: stx assigned
    jsr contact
    lda #0
    sta assigned
    ldx #3
12: lda at,x
    sta px,x
    dex
    bpl 12b
    lda gone
    bne 13f
    lda state
    cmp me
    bne 13f
    jmp each_pixel
13: lda skis
    beq 14f
    jsr down
14: lda #0
    sta v2e
    rts

wall:
    jsr restore_pos
    lda skis            /* C = fart >= 3 (ski) eller 4 */
    eor #1
    clc
    adc #3
    sta rtmp
    lda speed
    cmp rtmp
    bcc 1f
    jsr down
    lda #0x42
    jsr enter_state
    jmp stop_ride
1:  lda #0
    sta v2a
    sta v2a+1
    sta v2c
    sta v2c+1
    jsr reverse
    lda #0
    sec
    sbc v28+1
    sta v28+1
    lda #0
    sec
    sbc v28
    sta v28
    jsr show_ride
stop_ride:
    lda #0
    sta v2e
    rts

drops:
    jsr restore_pos
    lda v28+1
    jsr sixteenth
    sta vx16
    lda v28
    jsr sixteenth
    sta vy16
    lda left
    bit dir+1
    bpl 1f
    eor #0xff
    clc
    adc #1
1:  ldx #0
    jsr set_velocity
    lda v2e
    bne 2f
    lda #0xff
    sta v2e
    jsr up
    lda skis
    jsr ride_fall
2:
    /* pc: v28 = hvis (dir<0) != (vx<0) saa -vx ellers vx */
    lda dir+1
    eor vx16
    bmi 5f
    lda vx16
    jmp 6f
5:  lda #0
    sec
    sbc vx16
6:  ldx #X_V28
    jsr put_word
    lda vy16
    ldx #X_V2A
    jsr put_word
    lda skis
    beq 7f
    lda #0x87
    jsr enter_state
    jmp stop_ride
7:  lda #0x88
    jsr enter_state
    jsr roll_v
    jsr down
    jmp stop_ride

/* xrec-ordet ved X = A med fortegn */
put_word:
    sta xrec,x
    ldy #0
    cmp #0x80
    bcc 1f
    dey
1:  tya
    sta xrec+1,x
    rts

/* punkterne er koert: farten mod marchfarten, eller efter haeldningen */
ridden:
    sec
    lda py
    sbc start_y
    bmi 1f
    cmp #6
    bcc 2f
    lda #5
    bne 2f
1:  cmp #(-5 & 0xff)
    bcs 2f
    lda #(-5 & 0xff)
2:  sta d               /* dy */
    cmp #0
    beq cruise
    cmp #0xff
    bne hill
    ldx skis
    beq cruise
hill:
    lda d
    bpl 3f
    clc
    adc #2
    sec
    sbc skis
3:  bit dir+1
    bpl 4f
    eor #0xff
    clc
    adc #1
4:  clc
    adc v28+1
    sta v28+1
    jmp speeded
cruise:
    ldx #2              /* skridt op */
    ldy #0x30           /* marchfarten */
    lda skis
    beq 1f
    ldx #1
    ldy #0x20
1:  stx rtmp
    tya
    bit v28+1
    bpl 2f
    eor #0xff
    clc
    adc #1
2:  sta k               /* maalet */
    lda v28+1
    cmp k
    beq speeded
    sec
    sbc k
    bvc 3f
    eor #0x80
3:  bmi under
    /* over maalet: mod hoejre -1, mod venstre -skridt */
    lda v28+1
    bmi 4f
    dec v28+1
    jmp speeded
4:  sec
    sbc rtmp
    sta v28+1
    jmp speeded
under:
    lda v28+1
    bmi 5f
    clc
    adc rtmp
    sta v28+1
    jmp speeded
5:  inc v28+1
speeded:
    lda d
    asl
    asl
    asl
    asl
    sta v28
    lda v28+1
    jsr abs8
    cmp #0x20
    bcs 1f
    jsr down
    lda #0
    jsr enter_state
    jmp stop_ride
1:  jsr show_ride
    jmp stop_ride

/* billedet efter farten og haeldningen (skiloeberens stiplede spor tegner fx.c) */
show_ride:
    jsr limit_speed
    jsr down
    jsr speed_of
    sta k
    lda v28
    jsr sixteenth
    sta vy16
    lda skis
    bne 3f
    lda frame
    cmp #3
    bcs 2f
    inc frame
    rts
2:  lda vy16
    jsr abs8
    tax
    lda k
    jmp roll
3:  lda k
    cmp #3
    bcs 5f
    lda v2e+1
    bne 4f
    inc frame
    lda frame
    cmp #16
    bcc 9f
    lda #0
    sta frame
9:  rts
4:  lda #0              /* langsom med haeldning: kun nulstil den */
    sta v2e+1
    lda #3
    sta k
5:  sec                 /* grundbilledet (fart - 3) * 3 + 0x11 */
    lda k
    sbc #3
    sta rtmp
    asl
    clc
    adc rtmp
    adc #0x11
    sta rtmp
    ldx #0              /* ny haeldning */
    lda v2e+1
    bne 7f
    ldx vy16
    beq 6f
    ldx #(-1 & 0xff)
    lda vy16
    bpl 6f
    ldx #1
6:  txa
7:  stx k
    clc
    adc rtmp
    sta frame
    lda #0
    sta frame+1
    lda k
    sta v2e+1
    rts

/* ---------- i luften ---------- */
.globl ride_fall
ride_fall:
    jsr set_kind
    lda #9
    jsr fly_low
    bcc airborne
    cmp #0xff
    bne 1f
    jsr bump_head
    jmp fallen
1:  jsr finds_ground
    bcs ground_hit
    jsr back_one
    lda #1
    jsr bounce
airborne:
    lda skis
    beq 3f
    lda v28
    jsr abs8
    cmp #3
    bcs 1f
    lda #3
1:  sec
    sbc #3
    sta rtmp
    asl
    clc
    adc rtmp
    adc #0x10
    sta frame
    lda #0
    sta frame+1
    beq 4f
3:  jsr roll_v
4:  jsr down
    jmp fallen
ground_hit:
    lda free_x
    sta px
    lda free_x+1
    sta px+1
    lda free_y
    sta py
    lda free_y+1
    sta py+1
    jsr down
    lda fall+1
    bne 1f
    lda fall
    cmp #0x41
    bcc soft
    cmp #0x64
    lda #0x42
    bcc 2f
1:  lda #0x5e
2:  jsr enter_state
    jmp fallen
soft:
    lda #1
    bit dir+1
    bpl 1f
    lda #0xff
1:  ldx #0
    cmp #0x80
    bcc 2f
    dex
2:  clc
    adc v28
    sta rf_vx
    sta v28
    txa
    adc v28+1
    sta rf_vx+1
    sta v28+1
    ldx #4              /* vx = v28 << 4 */
3:  asl rf_vx
    rol rf_vx+1
    dex
    bne 3b
    lda target_x        /* v28 = (maal - fri) << 12 */
    sec
    sbc free_x
    asl
    asl
    asl
    asl
    sta v28+1
    lda #0
    sta v28
    lda v2e
    bne 4f
    lda #0xff
    sta v2e
    lda #0
    sta v2a
    sta v2a+1
    sta v2c
    sta v2c+1
    lda skis
    jsr ride
4:  lda dir+1
    eor rf_vx+1
    bmi 5f
    lda rf_vx
    jmp 6f
5:  lda #0
    sec
    sbc rf_vx
6:  sta v28+1
    lda #0
    sta v28
    lda me
    jsr enter_state
fallen:
    lda #0
    sta v2e
    rts

.section ".data", "aw", @progbits
skis: .byte 0
me: .byte 0
air: .byte 0
start: .byte 0
old: .byte 0
rtmp: .byte 0
speed: .byte 0
left: .byte 0
lim: .byte 0
d: .byte 0
k: .byte 0
start_y: .byte 0
vx16: .byte 0
vy16: .byte 0
rf_vx: .word 0
past: .space 4, 0
before: .space 4, 0
at: .space 4, 0

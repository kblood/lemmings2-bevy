/* Faelder og andre objekter (contact.rs touch_kind, objects.rs run_objects og
 * animate, states_b.rs). Posterne og de 64 links ligger i banebilledets
 * REU-blok ($40000: OBJECTS, $41000: LINKS) og aendres dér; en post kendes paa
 * sin afstand fra OBJECTS. Link-arter:
 *   1, 4 kanon (dens billeder efter skuddet)   2, 5 katapult/kanonens munding
 *   6 faelde, der sluger   7 faelde med vent og slag   8 faelde paa bestemte
 *   billeder   9 afsaet (kast)   11 trampolin   12 teleporter
 * Ikke flyttet (meldes som F1): 10 kontakt, 13 haelder, 14 gynger. Kanoner,
 * der flyttes med musen (0, 1, 3, 4), og lyden er heller ikke med; animationen
 * aendrer kun billedtaellerne, ikke banens billede. */
/* trampolinen saetter figuren i jumperens tilstand */
/* needs: skills/01-jumper */
/* kun: 1,2,4,5,6,7,8,9,11,12 */
.include "layout.inc"
.include "tribe.inc"

.equ LINKS_AT, 0x1000       /* LINKS - OBJECTS */
.equ OBJ_BASE, 0xa8fc       /* OBJECTS' lave ord */

.section ".ovl.init", "a", @progbits
    .word objects_init
.section ".ovl.tick", "a", @progbits
    .word objects_tick

.macro state id, step, enter
    .byte \id
    .word \step, \enter
.endm
.section ".ovl.states", "a", @progbits
    state 0x5c, step5c, enter5c
    state 0x6e, step6e, enter6e
    state 0x5f, step5f, load_anim
    state 0x7e, step7e, load_anim
    state 0x7f, step7f, load_anim
    state 0x80, step80, load_anim
    state 0x81, step81, enter81

.section ".ovl3.text", "ax", @progbits
/* ---------- REU: posterne ---------- */
/* reu_addr = objekterne + obj_at; Y = antal. A = kommando. */
obj_dma:
    sta reu_cmd
    sty reu_len
    lda #0
    sta reu_len+1
    lda obj_at
    sta reu_addr
    lda obj_at+1
    sta reu_addr+1
    lda #(REU_OBJECTS >> 16)
    sta reu_addr+2
    jmp reu_transfer

/* orec = 32 byte fra posten obj (antal, stoerrelse, art, data, foerste del) */
fetch_obj:
    lda obj
    sta obj_at
    lda obj+1
    sta obj_at+1
    lda #<orec
    sta reu_c64
    lda #>orec
    sta reu_c64+1
    ldy #32
    lda #0x91
    jmp obj_dma

/* gem Y byte af orec fra plads A */
store_obj:
    pha
    clc
    adc obj
    sta obj_at
    lda obj+1
    adc #0
    sta obj_at+1
    pla
    clc
    adc #<orec
    sta reu_c64
    lda #>orec
    adc #0
    sta reu_c64+1
    lda #0x90
    jmp obj_dma

/* pbuf = 8 byte (x, y, billede, nummer) af delen ved part */
fetch_part:
    lda part
    sta obj_at
    lda part+1
    sta obj_at+1
    lda #<pbuf
    sta reu_c64
    lda #>pbuf
    sta reu_c64+1
    ldy #8
    lda #0x91
    jmp obj_dma

/* gem delens billednummer (pbuf+6) */
store_frame:
    clc
    lda part
    adc #6
    sta obj_at
    lda part+1
    adc #0
    sta obj_at+1
    lda #<(pbuf+6)
    sta reu_c64
    lda #>(pbuf+6)
    sta reu_c64+1
    ldy #2
    lda #0x90
    jmp obj_dma

/* A = antal billeder i delens animation */
part_length:
    lda part+1
    lsr
    sta reu_addr+1
    lda part
    ror
    sta reu_addr
    clc
    lda reu_addr+1
    adc #>REU_PARTFRAMES
    sta reu_addr+1
    lda #(REU_PARTFRAMES >> 16)
    sta reu_addr+2
    lda #<pframes
    sta reu_c64
    lda #>pframes
    sta reu_c64+1
    lda #1
    sta reu_len
    lda #0
    sta reu_len+1
    lda #0x91
    sta reu_cmd
    jsr reu_transfer
    lda pframes
    rts

first_part:
    clc
    lda obj
    adc #0x16
    sta part
    lda obj+1
    adc #0
    sta part+1
    rts
next_part:
    clc
    lda part
    adc #8
    sta part
    bcc 1f
    inc part+1
1:  rts

/* A = link: lbuf = post og art. C=0: tomt link. obj = posten. */
fetch_link:
    sta link
    asl
    adc link
    asl                 /* *6 (op til 378) */
    sta obj_at
    lda #0
    rol
    adc #>LINKS_AT
    sta obj_at+1
    lda #<lbuf
    sta reu_c64
    lda #>lbuf
    sta reu_c64+1
    ldy #6
    lda #0x91
    jsr obj_dma
    lda lbuf
    ora lbuf+1
    ora lbuf+2
    ora lbuf+3
    beq 1f
    sec
    lda lbuf+2
    sbc #<OBJ_BASE
    sta obj
    lda lbuf+3
    sbc #>OBJ_BASE
    sta obj+1
    sec
    rts
1:  clc
    rts

/* ---------- ved banestart ---------- */
objects_init:
    lda #<touch
    sta hook_object
    lda #>touch
    sta hook_object+1
    lda #63
    sta index
1:  lda index
    jsr fetch_link
    bcc 5f
    lda lbuf+4
    cmp #10
    beq 2f
    cmp #13
    beq 2f
    cmp #14
    bne 3f
2:  cmp #10             /* kontakten meldes foerst, naar den roeres */
    beq 3f
    lda #MISSING_OBJECT
    jsr missing
3:  /* skal den passes hvert trin? */
    ldx lbuf+4
    cpx #16
    bcs 4f
    lda runs,x
    beq 4f
    ldx run_count
    lda obj
    sta run_lo,x
    lda obj+1
    sta run_hi,x
    lda lbuf+4
    sta run_kind,x
    inc run_count
4:  /* og een gang pr. post til animationen */
    ldx anim_count
6:  dex
    bmi 7f
    lda anim_lo,x
    cmp obj
    bne 6b
    lda anim_hi,x
    cmp obj+1
    bne 6b
    beq 5f
7:  ldx anim_count
    lda obj
    sta anim_lo,x
    lda obj+1
    sta anim_hi,x
    inc anim_count
5:  dec index
    bpl 1b
    rts

.section ".ovl2.text", "ax", @progbits
/* ---------- kontakten: figuren staar i et objekts celle ---------- */
touch:
    jsr cell_link
    jsr fetch_link
    bcs 1f
    rts
1:  jsr fetch_obj
    lda lbuf+4
    cmp #2
    beq 0f
    cmp #5
    bne 1f
0:  jmp trigger
1:
    cmp #6
    beq eat
    cmp #7
    beq trap7
    cmp #8
    bne 2f
    jmp trap8
2:  cmp #9
    bne 3f
    jmp push
3:  cmp #10
    bne 4f
    lda #MISSING_OBJECT
    jmp missing
4:  cmp #11
    bne 5f
    jmp trampoline
5:  cmp #12
    bne 6f
    jmp teleport
6:  rts

/* art 6: sluger figuren (vaek uden at skifte tilstand) */
eat:
    lda orec+6
    ora orec+7
    bne 9f
    lda #0xff
    sta orec+7
    lda #7
    ldy #1
    jsr store_obj
    inc gone
9:  rts

/* art 7: vent og slag */
trap7:
    lda orec+6
    cmp #4
    bne 1f
    lda #5
    bne 2f
1:  cmp #1
    bne 3f
    lda #2
2:  sta orec+6
    lda #6
    ldy #1
    jmp store_obj
3:  cmp #3
    bne 9f
    lda #0x14
    sta orec+8
    lda #0
    sta orec+9
    lda #8
    ldy #2
    jsr store_obj
    lda orec+14
    jmp enter_state
9:  rts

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
    /* pc'ens nx -= 1 for art 5 virker ikke: stedet er gemt inden kontakten */
    ldx kind5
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

/* art 8: kun paa billederne fra..til */
trap8:
    lda orec+10
    cmp state
    beq 9f
    /* f = foerste dels billednummer */
    lda orec+0x1c
    cmp orec+6
    bcc 9f
    lda orec+8
    cmp orec+0x1c
    bcc 9f
    lda orec+10
    jmp enter_state
9:  rts

/* art 9: kaster figuren med fart fra posten */
push:
    lda state
    cmp #0x19
    beq 9f
    lda orec+12
    and #2
    beq 1f
    lda orec+6
    ora orec+7
    bne 9f
    lda #0xff
    sta orec+7
    lda #7
    ldy #1
    jsr store_obj
    jmp 2f
1:  lda orec+6
    ora orec+7
    beq 9f
2:  ldx orec+8
    lda orec+12
    and #1
    bne 3f
    bit dir+1
    bpl 3f
    txa
    eor #0xff
    tax
    inx
3:  txa
    ldx orec+10
    jsr set_velocity
    lda #0x41
    jmp enter_state
9:  rts

/* art 11: trampolin */
trampoline:
    lda orec+6
    ora orec+7
    bne 9f
    lda state
    cmp #1
    beq 2f
    cmp #9
    beq 2f
    cmp #0x41
    beq 2f
    cmp #0x40
    bne 9f
    lda #1
    jsr enter_state
    lda dir
    asl
    ldx #3
    jsr set_velocity
2:  lda #0xff
    sta orec+7
    lda #7
    ldy #1
    jsr store_obj
    /* farten efter hvor paa trampolinen: n og vy */
    lda px
    and #15
    ldx #1
    ldy #0xfc
    cmp #2
    bcc 4f
    cmp #14
    bcs 4f
    ldx #2
    ldy #0xfb
    cmp #5
    bcc 4f
    cmp #11
    bcs 4f
    ldy #0xfa
4:  sty kind5           /* vy */
    txa
    bit dir+1
    bpl 5f
    eor #0xff
    clc
    adc #1
5:  clc
    adc v28
    ldx kind5
    jmp set_velocity
9:  rts

/* art 12: teleporter til den parrede post */
teleport:
    lda state
    cmp #0x81
    beq 9f
    lda orec+6
    ora orec+7
    bne 9f
    lda #0x81
    jsr enter_state
    lda ent_ok
    beq 9f
    lda #0xff
    sta orec+7
    lda #7
    ldy #1
    jsr store_obj
    /* den anden: l(a+6) + 6 */
    sec
    lda orec+14
    sbc #<OBJ_BASE
    sta obj
    lda orec+15
    sbc #>OBJ_BASE
    sta obj+1
    jsr fetch_obj
    lda #0xff
    sta orec+7
    lda #7
    ldy #1
    jsr store_obj
    lda orec+8
    sta v28
    lda orec+9
    sta v28+1
    lda orec+10
    sta v2a
    lda orec+11
    sta v2a+1
9:  rts

enter81:
    lda state
    sta v2e
    lda state+1
    sta v2e+1
    lda #0x81
    jsr load_anim
    lda #0
    sta v2c+1
    rts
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

/* ---------- tilstandene ---------- */
step5f:
    jsr advance_frame
    beq die
    rts
die:
    inc gone
    rts
step7e:
    lda #0x11
    bne once_die
step7f:
    lda #15
    bne once_die
step80:
    lda #11
once_die:
    sta count
    inc frame
    lda frame
    cmp count
    bcs die
    rts

step81:
    lda v2c+1
    bne 2f
    lda frame
    cmp #0x17
    bne 1f
    lda v28
    sta px
    lda v28+1
    sta px+1
    lda v2a
    sta py
    lda v2a+1
    sta py+1
    lda #0xff
    sta v2c+1
    rts
1:  inc frame
    rts
2:  lda frame
    cmp #10
    beq 3f
    dec frame
    rts
3:  jsr beside
    lda v2e
    jmp enter_state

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
3:  lda #0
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

/* ---------- hvert trin: run_objects og animate ---------- */
.section ".ovl3.text", "ax", @progbits
objects_tick:
    lda #0
    sta index
1:  ldx index
    cpx run_count
    bcs 2f
    lda run_lo,x
    sta obj
    lda run_hi,x
    sta obj+1
    lda run_kind,x
    sta kind
    jsr fetch_obj
    jsr run_one
    inc index
    bne 1b
2:  lda #0
    sta index
3:  ldx index
    cpx anim_count
    bcs 9f
    lda anim_lo,x
    sta obj
    lda anim_hi,x
    sta obj+1
    jsr animate
    inc index
    bne 3b
9:  rts

run_one:
    lda kind
    cmp #7
    beq swinger
    cmp #6
    beq plain
    cmp #9
    beq plain
    cmp #11
    beq plain
    cmp #12
    beq plain
    /* 1 og 4: efter skuddet (obj+12), naar ventetiden (obj+10) er gaaet */
    lda orec+12
    ora orec+13
    beq 9f
    lda orec+10
    ora orec+11
    bne 1f
    lda #1
    ldx #1
    jsr advance
    bne 9f
    lda #0
    sta orec+12
    sta orec+13
    lda #12
    ldy #2
    jmp store_obj
1:  lda orec+10
    bne 2f
    dec orec+11
2:  dec orec+10
    lda #10
    ldy #2
    jmp store_obj
9:  rts
/* 6, 9, 11, 12: koerer til billede 0, naar obj+6 er sat */
plain:
    lda orec+6
    ora orec+7
    beq 9b
    lda #1
    ldx #0
    jsr advance
    bne 9b
    lda kind
    cmp #9
    bne set_idle
    lda orec+12         /* art 9 nulstiller kun med flaget 2 */
    and #2
    beq 9b
set_idle:
    lda #0
    sta orec+6
    sta orec+7
    lda #6
    ldy #2
    jmp store_obj

/* art 7: op, frem og tilbage mellem to billeder i 20 trin, ned */
swinger:
    lda orec+6
    cmp #2
    bne 3f
    jsr forward
    jsr advance_one
    beq to1
    cmp orec+10         /* lav */
    bcc 9f
to3:
    lda #0x14
    sta orec+8
    lda #3
    bne set6
to1:
    lda #1
set6:
    sta orec+6
    lda #6
    ldy #12
    jmp store_obj
9:  rts
3:  cmp #3
    bne 4f
    lda orec+16         /* retningen */
    ldx #0
    jsr advance
    sta count
    dec orec+8
    bne 31f
    lda #4
    bne set6
31: lda count
    cmp orec+10
    bcc 32f
    lda orec+12         /* hoej */
    cmp count
    bcs 33f
32: sec
    lda #0
    sbc orec+16
    sta orec+16
    ldx #0
    cmp #0x80
    bcc 34f
    dex
34: stx orec+17
    ldx #0
    jsr advance
33: lda #6
    ldy #12
    jmp store_obj
4:  cmp #4
    bne 5f
    jsr forward
    jsr advance_one
    beq to1
    lda #6
    ldy #12
    jmp store_obj
5:  cmp #5
    bne 9b
    lda #0xff
    sta orec+16
    sta orec+17
    ldx #0
    jsr advance
    beq 51f
    cmp orec+10
    bcc 51f
    cmp orec+12
    beq 35f
    bcc 35f
    lda #6
    ldy #12
    jmp store_obj
35: jmp to3
51: lda #2
    jmp set6
forward:
    lda #1
    sta orec+16
    lda #0
    sta orec+17
    rts
advance_one:
    lda #1
    ldx #0
    /* falder videre */
/* A = skridt (fortegn), X != 0: kun sprites. Alle dele flytter; A = sidste
 * dels billede (Z sat, naar det er 0). */
advance:
    sta step
    stx sprites
    lda #0
    sta last
    jsr first_part
    lda orec
    sta parts
1:  lda parts
    beq 9f
    jsr fetch_part
    lda pbuf+4
    bne 2f
    lda pbuf+5
    cmp #0x80           /* kun bits: intet billede */
    beq 8f
2:  lda sprites
    beq 3f
    lda pbuf+5
    and #0x20
    beq 8f
3:  ldx #0
    lda step
    bpl 4f
    dex
4:  clc
    adc pbuf+6
    sta pbuf+6
    txa
    adc pbuf+7
    sta pbuf+7
    bmi 5f
    ora pbuf+6
    beq 5f
    jsr part_length
    cmp pbuf+6
    bne 6f
5:  lda #0
    sta pbuf+6
    sta pbuf+7
6:  jsr store_frame
    lda pbuf+6
    sta last
8:  jsr next_part
    dec parts
    bne 1b
9:  lda last
    rts

/* Dele, der selv loeber (billedordets bit 12). */
animate:
    lda obj
    sta obj_at
    lda obj+1
    sta obj_at+1
    lda #<pbuf
    sta reu_c64
    lda #>pbuf
    sta reu_c64+1
    ldy #2
    lda #0x91
    jsr obj_dma
    lda pbuf
    sta parts
    jsr first_part
1:  lda parts
    beq 9f
    jsr fetch_part
    lda pbuf+5
    and #0x10
    beq 8f
    inc pbuf+6
    bne 2f
    inc pbuf+7
2:  jsr part_length
    cmp pbuf+6
    bne 3f
    lda #0
    sta pbuf+6
    sta pbuf+7
3:  jsr store_frame
8:  jsr next_part
    dec parts
    bne 1b
9:  rts

.section ".ovl2.rodata", "a", @progbits
trig_state: .byte 0x5c, 0x6e
trig_back: .byte 1, 2
trig_dx: .byte 8, 0x18
trig_dy: .byte 0x18, 8
trig_wait: .byte 0x2e, 0x34
/* arterne 0-15, der passes hvert trin */
runs: .byte 0,1,0,0,1,0,1,1,0,1,0,1,1,0,0,0

.section ".ovl2.data", "aw", @progbits
run_count: .byte 0
anim_count: .byte 0
index: .byte 0
link: .byte 0
kind: .byte 0
kind5: .byte 0
count: .byte 0
step: .byte 0
sprites: .byte 0
last: .byte 0
parts: .byte 0
pframes: .byte 0
obj: .word 0
obj_at: .word 0
part: .word 0
table: .word 0
lbuf: .space 6, 0
pbuf: .space 8, 0
orec: .space 32, 0

.section ".ovl3.data", "aw", @progbits
run_lo: .space 64, 0
run_hi: .space 64, 0
run_kind: .space 64, 0
anim_lo: .space 64, 0
anim_hi: .space 64, 0

/* Faelder og andre objekter (contact.rs touch_kind, objects.rs run_objects og
 * animate, states_b.rs). Posterne og de 64 links ligger i banebilledets
 * REU-blok ($40000: OBJECTS, $41000: LINKS) og aendres dér; en post kendes paa
 * sin afstand fra OBJECTS. Link-arter:
 *   1, 4 kanon (dens billeder efter skuddet)   2, 5 katapult/kanonens munding
 *   6 faelde, der sluger   7 faelde med vent og slag   8 faelde paa bestemte
 *   billeder   9 afsaet (kast)   10 kontakt   11 trampolin   12 teleporter
 * Gyngerne (14) staar i swing.s, kanoner under musen (0, 1, 3, 4) i cannon.s,
 * og jordens animation i redraw.s. Haelderen (13) har ingen link paa nogen af
 * de 120 baner og meldes som F1, hvis den dukker op. */
/* kun: 1,2,4,5,6,7,8,9,10,11,12 */
.include "layout.inc"
.include "tribe.inc"
/* de arter, der har deres egen fil (obj-*.s); en bane uden arten har ikke
 * rutinen, og saa kaldes den heller ikke */
.weak trigger, trap7, swinger, press_switch, push, trampoline, teleport
.globl obj, obj_at, orec, part, pbuf, lbuf, fetch_obj, store_obj, fetch_part
.globl advance, forward, advance_one, solid_here, set_hollow, count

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
    state 0x5f, step5f, load_anim
    state 0x7e, step7e, load_anim
    state 0x7f, step7f, load_anim
    state 0x80, step80, load_anim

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

/* gem delens billedord og billednummer (pbuf+4..7) */
store_frame:
    clc
    lda part
    adc #4
    sta obj_at
    lda part+1
    adc #0
    sta obj_at+1
    lda #<(pbuf+4)
    sta reu_c64
    lda #>(pbuf+4)
    sta reu_c64+1
    ldy #4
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
    cmp #13
    bne 3f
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
    bne 0f
    jmp trap7
0:
    cmp #8
    bne 2f
    jmp trap8
2:  cmp #9
    bne 3f
    jmp push
3:  cmp #10
    bne 4f
    jmp press_switch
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
    /* lyden (ordet +0x14), naar foerste del er ved billedet +0x12 */
    lda orec+0x14
    beq 1f
    ldx orec+0x1c
    cpx orec+0x12
    bne 1f
    jsr snd
1:
    lda kind
    cmp #7
    bne 0f
    jmp swinger
0:  cmp #5              /* 6, 9, 11 og 12 (runs) */
    bcs plain
    /* 1 og 4: efter skuddet (obj+12), naar ventetiden (obj+10) er gaaet */
    lda orec+12
    ora orec+13
    beq 9f
    lda orec+10
    ora orec+11
    bne 1f
    jsr solid_here
    lda #1
    ldx #1
    jsr advance
    bne 9f
    lda #12
    bne clear_word
1:  sta fx_live         /* fx.c tegner lunten (art 1) */
    lda orec+10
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
    lda kind
    cmp #11
    bcs 0f
    jsr solid_here
0:  lda #1
    ldx #0
    jsr advance
    beq 1f
    ldx orec+0x14       /* den faelde lyder ogsaa, naar den naar billedet */
    cpx #0x25
    bne 9b
    cmp orec+0x12
    bne 9b
    txa
    jmp snd
1:  lda kind
    cmp #9
    bne set_idle
    lda orec+12         /* art 9 nulstiller kun med flaget 2 */
    and #2
    beq 9b
set_idle:
    lda #6
clear_word:             /* ordet paa plads A i posten = 0 */
    tax
    lda #0
    sta orec,x
    sta orec+1,x
    txa
    ldy #2
    jmp store_obj

/* pc hollow: linkene loebes bagfra, saa den foerste skrivning gaelder */
solid_here:
    lda #0
set_hollow:
    ldx hollow
    bpl 1f
    sta hollow
1:  rts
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
6:  lda pbuf+5          /* en del i jorden tegnes igen (redraw.s) */
    and #0x20
    bne 7f
    lda pbuf+5
    ora #0x08
    sta pbuf+5
    lda #1
    sta redraw_dirty
7:  jsr store_frame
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
/* arterne 0-15, der passes hvert trin */
runs: .byte 0,1,0,0,1,0,1,1,0,1,0,1,1,0,0,0

.section ".ovl2.data", "aw", @progbits
run_count: .byte 0
anim_count: .byte 0
index: .byte 0
link: .byte 0
kind: .byte 0
count: .byte 0
step: .byte 0
sprites: .byte 0
last: .byte 0
parts: .byte 0
pframes: .byte 0
obj: .word 0
obj_at: .word 0
part: .word 0
lbuf: .space 6, 0
pbuf: .space 8, 0
orec: .space 32, 0

.section ".ovl3.data", "aw", @progbits
run_lo: .space 64, 0
run_hi: .space 64, 0
run_kind: .space 64, 0
anim_lo: .space 64, 0
anim_hi: .space 64, 0

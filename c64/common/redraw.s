/* Objekternes animation aendrer jorden (objects.rs animate_part, terrain.rs
 * redraw): en celle, der animeres, tegnes igen af sit felt, naar den er i
 * billedudsnittet (kview_x/y), saa gravet jord gror ud, og byggeri forsvinder.
 * Delene, deres celler og felternes faste punkter laegger image.rs paa REU
 * $7B600 (se terrain_anim). En celle uden for billedet venter, til den ses.
 *
 * Koeres efter trinnets stempler (hook_draw). objects.s og cannon.s saetter
 * redraw_dirty, naar de flytter en stille del (billedordets bit $800).
 * Ikke med: pc'ens tegning af alle ventende celler, naar et krater rammer
 * staal. */
.include "layout.inc"
.include "tribe.inc"

.equ REU_TERR, 0x7b600
.equ TERR_AT, (REU_TERR & 0xffff)
.equ TERR_MASKS, 0x10
.equ TERR_PARTS, 0x210
.equ SOLID_AT_REU, (4 * PLANE_SIZE)

.section ".ovl.init", "a", @progbits
    .word redraw_init

.section ".data", "aw", @progbits
.globl redraw_dirty, hollow
redraw_dirty: .byte 0
/* pc hollow: $ff = ikke sat i dette trin; den foerste skrivning gaelder
 * (objects.s loeber linkene bagfra) */
hollow: .byte 0xff
/* hovedet: levende dele, alle dele, billedets start */
head: .space 6, 0
last: .space 4, 0
moved: .byte 0
at: .word 0                  /* delen i tabellen */
cell: .word 0                /* cellen i tabellen */
todo: .byte 0
left_c: .byte 0
/* laengde, plads, art, billeder, celler, 0 */
part: .space 8, 0
obj: .space 4, 0             /* delens billedord og billede */
entry: .space 3, 0           /* soejle, raekke, venter */
id: .byte 0
pend: .byte 0
col: .byte 0
top: .byte 0
daddr: .space 3, 0
mbuf: .space 16, 0

/* bliver i RAM, naar resten hentes (ovl.py): en bane uden dele er faerdig her */
.section ".text.res", "ax", @progbits
redraw_tick:
    jsr call_prev
    lda head+1
    beq 1f
    jmp redraw_go
1:  sta redraw_dirty
    lda #0xff
    sta hollow
    rts
call_prev:
    .byte 0x4c           /* jmp; en (vektor) paa $xxff laeser forkert */
prev: .word 0

.section ".text", "ax", @progbits
redraw_init:
    lda #0
    ldx #6
    jsr tab_fetch_head
    ldx #3
1:  lda head+2,x
    sta kview_x,x
    sta last,x
    dex
    bpl 1b
    lda hook_draw
    sta prev
    lda hook_draw+1
    sta prev+1
    lda #<redraw_tick
    sta hook_draw
    lda #>redraw_tick
    sta hook_draw+1
    rts
tab_fetch_head:
    lda #<head
    sta reu_c64
    lda #>head
    sta reu_c64+1
    lda #0
    tay
    jmp tab_fetch

/* Y/A = plads i tabellen (hoej, lav), X = antal; reu_c64 er sat */
tab_fetch:
    clc
    adc #<TERR_AT
    sta reu_addr
    tya
    adc #>TERR_AT
    sta reu_addr+1
    lda #(REU_TERR >> 16)
    sta reu_addr+2
    stx reu_len
    lda #0
    sta reu_len+1
    lda #0x91
    sta reu_cmd
    jmp reu_transfer

/* delens billedord og billede: A = kommandoen */
obj_dma:
    pha
    lda #<obj
    sta reu_c64
    lda #>obj
    sta reu_c64+1
    clc
    lda part+2
    adc #4
    sta reu_addr
    lda part+3
    adc #0
    sta reu_addr+1
    lda #(REU_OBJECTS >> 16)
    sta reu_addr+2
    lda #4
    sta reu_len
    lda #0
    sta reu_len+1
    pla
    sta reu_cmd
    jmp reu_transfer

redraw_go:
    lda #0
    sta moved
    ldx #3
1:  lda kview_x,x
    cmp last,x
    beq 2f
    sta last,x
    lda #1
    sta moved
2:  dex
    bpl 1b
    /* billedet: soejle = x >> 4, raekke = y >> 3 */
    lda kview_x+1
    sta id
    lda kview_x
    ldx #4
3:  lsr id
    ror
    dex
    bne 3b
    sta col
    lda kview_y+1
    sta id
    lda kview_y
    ldx #3
4:  lsr id
    ror
    dex
    bne 4b
    sta top
    /* de stille dele proeves kun, naar noget er flyttet */
    ldx head
    lda moved
    ora redraw_dirty
    beq 5f
    ldx head+1
5:  stx todo
    lda #0
    sta redraw_dirty
    lda #<TERR_PARTS
    sta at
    lda #>TERR_PARTS
    sta at+1
next_part:
    lda todo
    beq done
    dec todo
    jsr do_part
    clc
    lda at
    adc part
    sta at
    lda at+1
    adc part+1
    sta at+1
    jmp next_part
done:
    lda #0xff
    sta hollow
    rts

do_part:
    lda #<part
    sta reu_c64
    lda #>part
    sta reu_c64+1
    ldy at+1
    lda at
    ldx #8
    jsr tab_fetch
    lda #0x91
    jsr obj_dma
    lda part+4
    bne active
    lda obj+1
    and #0x08
    bne shown
    lda moved
    beq 9f
    jmp cells
9:  rts
active:
    cmp #1
    bne 3f
    /* loeber uden objects.s: et billede frem */
    inc obj+2
    bne 1f
    inc obj+3
1:  lda obj+2
    cmp part+5
    bne 2f
    lda #0
    sta obj+2
    sta obj+3
2:  jmp store
3:  lda obj+1
    and #0x08
    beq cells
shown:
    /* SHOW: ryddes, og et billede forbi enden bliver 0 */
    lda obj+1
    and #0xf7
    sta obj+1
    lda part+4
    bne 4f
    lda #0x80           /* stille, men flyttet: tegnes i dette trin */
    sta part+4
4:  lda obj+2
    cmp part+5
    bne store
    lda #0
    sta obj+2
    sta obj+3
store:
    lda #0x90
    jsr obj_dma
cells:
    clc
    lda at
    adc #8
    sta cell
    lda at+1
    adc #0
    sta cell+1
    lda part+6
    sta left_c
next_cell:
    lda left_c
    bne 1f
    rts
1:  lda #<entry
    sta reu_c64
    lda #>entry
    sta reu_c64+1
    ldy cell+1
    lda cell
    ldx #3
    jsr tab_fetch
    lda entry+2
    sta pend
    lda part+4
    beq waiting
    /* cellens maske i delens billede */
    lda #<id
    sta reu_c64
    lda #>id
    sta reu_c64+1
    clc
    lda cell
    adc #3
    tax
    lda cell+1
    adc #0
    tay
    txa
    clc
    adc obj+2
    bcc 2f
    iny
2:  ldx #1
    jsr tab_fetch
    jsr visible
    bcc 3f
    lda id
    jsr draw
    lda #0
    sta pend
    beq keep
3:  ldx id
    inx
    stx pend
    bne keep
waiting:
    lda pend
    beq keep
    jsr visible
    bcc keep
    ldx pend
    dex
    txa
    jsr draw
    lda #0
    sta pend
keep:
    lda pend
    cmp entry+2
    beq 4f
    clc
    lda cell
    adc #2
    sta reu_addr
    lda cell+1
    adc #0
    clc
    adc #>TERR_AT
    sta reu_addr+1
    lda reu_addr
    clc
    adc #<TERR_AT
    sta reu_addr
    bcc 5f
    inc reu_addr+1
5:  lda #(REU_TERR >> 16)
    sta reu_addr+2
    lda #<pend
    sta reu_c64
    lda #>pend
    sta reu_c64+1
    lda #1
    sta reu_len
    lda #0
    sta reu_len+1
    lda #0x90
    sta reu_cmd
    jsr reu_transfer
4:  clc
    lda cell
    adc #3
    bcc 6f
    inc cell+1
6:  clc
    adc part+5
    sta cell
    bcc 7f
    inc cell+1
7:  dec left_c
    jmp next_cell

.section ".text.draw", "ax", @progbits
/* C sat, hvis cellen er i billedet (22 soejler, 24 raekker) */
visible:
    sec
    lda entry
    sbc col
    cmp #22
    bcs 1f
    sec
    lda entry+1
    sbc top
    cmp #24
    bcs 1f
    sec
    rts
1:  clc
    rts

/* A = maske: skriv cellens 8 raekker i det faste plan */
draw:
    ldx hollow
    cpx #1
    bne 1f
    lda #0
1:  /* masken paa $10 + A*16 */
    sta daddr
    lda #0
    ldx #4
2:  asl daddr
    rol
    dex
    bne 2b
    tay
    lda #<mbuf
    sta reu_c64
    lda #>mbuf
    sta reu_c64+1
    lda daddr
    clc
    adc #TERR_MASKS
    bcc 3f
    iny
3:  ldx #16
    jsr tab_fetch
    /* raekke*8 punktraekker a row_stride byte: rowlo/rowhi + 256 ad gangen */
    lda entry+1
    sta daddr+1
    lda #0
    ldx #3
4:  asl daddr+1
    rol
    dex
    bne 4b
    sta daddr+2          /* punktraekkens hoeje byte */
    ldx daddr+1
    lda rowlo,x
    sta daddr
    lda rowhi,x
    sta daddr+1
    ldx daddr+2
    lda #0
    sta daddr+2
    cpx #0
    beq 6f
5:  clc
    lda daddr+1
    adc row_stride
    sta daddr+1
    bcc 51f
    inc daddr+2
51: dex
    bne 5b
6:  /* + soejle*2 + planet */
    lda entry
    asl
    bcc 7f
    inc daddr+1
    bne 7f
    inc daddr+2
7:  clc
    adc daddr
    sta daddr
    bcc 8f
    inc daddr+1
    bne 8f
    inc daddr+2
8:  clc
    lda daddr
    adc #<SOLID_AT_REU
    sta daddr
    lda daddr+1
    adc #>SOLID_AT_REU
    sta daddr+1
    lda daddr+2
    adc #(SOLID_AT_REU >> 16)
    sta daddr+2
    ldx #0
9:  txa
    clc
    adc #<mbuf
    sta reu_c64
    lda #>mbuf
    adc #0
    sta reu_c64+1
    lda daddr
    sta reu_addr
    lda daddr+1
    sta reu_addr+1
    lda daddr+2
    sta reu_addr+2
    lda #2
    sta reu_len
    lda #0
    sta reu_len+1
    lda #0x90
    sta reu_cmd
    jsr reu_transfer
    clc
    lda daddr
    adc row_stride
    sta daddr
    bcc 91f
    inc daddr+1
    bne 91f
    inc daddr+2
91: inx
    inx
    cpx #16
    bne 9b
    lda #0xff
    sta so_cache_at      /* solid_at's ord kan vaere aendret (ulige: passer aldrig) */
    lda #0
    sta dig_past         /* og gamle stempler gaelder ikke laengere (terrain.s) */
    rts

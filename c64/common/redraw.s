/* Objekternes animation aendrer jorden (objects.rs animate_part, terrain.rs
 * redraw): en celle, der animeres, tegnes igen af sit felt, naar den er i
 * billedudsnittet (kview_x/y), saa gravet jord gror ud, og byggeri forsvinder.
 * Delene, deres celler og felternes faste punkter laegger image.rs paa REU
 * $7B600 (se terrain_anim). En celle uden for billedet venter, til den ses.
 *
 * Koeres efter trinnets stempler (hook_draw). objects.s og cannon.s saetter
 * redraw_dirty, naar de flytter en stille del (billedordets bit $800).
 *
 * Rammer et stempel, der sletter, staal eller baggrund (pc restore_steel),
 * tegnes alle ventende celler i hele banen i samme trin, og staalcellerne
 * faar deres billede igen. Kernen graver ikke i staal, saa det sidste ses kun
 * i de faa staalceller med huller i billedet, naar noget er bygget i dem
 * (marks). Feltflagene staar i REU_TILES' andre halvdel (skills.rs).
 * Classic har ogsaa denne fil. */
.include "layout.inc"
.include "tribe.inc"

.equ REU_TERR, 0x7b600
.equ TERR_AT, (REU_TERR & 0xffff)
.equ TERR_MASKS, 0x10
.equ TERR_PARTS, 0x210
.equ SOLID_AT_REU, (4 * PLANE_SIZE)
.equ NMARKS, 8               /* ingen bane har flere (image.rs) */

.section ".ovl.init", "a", @progbits
    .word redraw_init

.section ".data", "aw", @progbits
.globl redraw_dirty, hollow
redraw_dirty: .byte 0
/* pc hollow: $ff = ikke sat i dette trin; den foerste skrivning gaelder
 * (objects.s loeber linkene bagfra) */
hollow: .byte 0xff
/* hovedet: levende dele, alle dele, billedets start, staalceller med huller */
head: .space 7, 0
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

n_marks: .byte 0
mark_col: .space NMARKS, 0
mark_row: .space NMARKS, 0
everywhere: .byte 0          /* 1: ogsaa celler uden for billedet */
/* 0: ingen celle i en stille del venter, saa de skal ikke gaas igennem, fordi
 * billedet er flyttet, eller et stempel ramte staal (det koster 30000 cyklusser) */
still_wait: .byte 1

/* bliver i RAM, naar resten hentes (ovl.py): en bane uden dele er faerdig her */
.section ".text.res", "ax", @progbits
redraw_tick:
    jsr call_prev
    lda head+1
    beq 1f
    jsr steel_scan
    jmp redraw_go
1:  sta redraw_dirty
    lda #0xff
    sta hollow
    rts
call_prev:
    .byte 0x4c           /* jmp; en (vektor) paa $xxff laeser forkert */
prev: .word 0
/* Stemplerne i den sidste flush_digs (pc restore_steel: hele billedets kasse
 * i celler). Kaldes ogsaa af lib/shot.s, naar den skyller midt i trinnet. */
.globl steel_scan
steel_scan:
    lda head+1           /* ingen dele: der er intet at tegne */
    beq 1f
    lda dig_last
    beq 1f
    jmp scan_stamps
1:  rts

.section ".text", "ax", @progbits
redraw_init:
    lda #0
    ldx #7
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
    lda everywhere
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
    lda moved
    beq 21f
    lda still_wait
    ora n_marks
    sta moved
    beq 21f
    lda #0               /* alle celler gaas igennem: keep saetter den igen */
    sta still_wait
21: /* billedet: soejle = x >> 4, raekke = y >> 3 */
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
    lda #0
    sta everywhere
    sta n_marks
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
    jsr marked              /* genoprettes: som en levende del */
    lda part+4
    bne 11f
    bcc waiting
11:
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
    lda part+4
    and #0x7f
    bne 1f
    lda pend
    beq 1f
    sta still_wait
1:  lda pend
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
    lda everywhere
    bne 2f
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
2:  sec
    rts
1:  clc
    rts

/* C sat, hvis cellen er en ramt staalcelle; den tages af listen, saa en
 * levende del i samme celle (de staar foerst) gaar forud for en stille */
marked:
    ldx n_marks
1:  dex
    bmi 8f
    lda mark_col,x
    cmp entry
    bne 1b
    lda mark_row,x
    cmp entry+1
    bne 1b
    lda #0xff
    sta mark_col,x
    sec
    rts
8:  clc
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
    lda entry            /* og kernens flade gulv i de 16 soejler */
    asl
    asl
    asl
    asl
    tax
    ldy #16
    lda #0
92: sta flat_y,x
    inx
    dey
    bne 92b
    rts

/* ---------- staal og baggrund under stempler, der sletter ---------- */
.section ".data.scan", "aw", @progbits
s_at: .byte 0
s_head: .space 4, 0          /* dx, dy, raekker, ord (bit 7: tegner) */
s_x: .word 0
s_y: .word 0
s_rows: .byte 0
s_cols: .byte 0
s_n: .byte 0
s_flag: .space 4, 0

.section ".text.scan", "ax", @progbits
/* Stemplerne i den sidste flush: de sidste dig_last i ringen (terrain.s). */
scan_stamps:
    lda everywhere           /* det er set, og ingen celle skal genoprettes */
    beq 1f
    lda head+6
    bne 1f
    sta dig_last
    rts
1:  sec
    lda dig_head
    sbc dig_last
    and #DIG_RING-1
    sta s_at
    tax
    jsr scan_one
    dec dig_last
    bne scan_stamps
9:  rts

scan_one:
    lda dig_kind,x
    beq digger
    cmp #1                   /* byggerens sten */
    beq 9b
    /* hovedet: kernens masker a 64 byte paa $7d000, stammernes a 128 */
    ldy #0
    sty reu_addr
    cmp #0x80
    bcs 3f
    lsr
    ror reu_addr
    lsr
    ror reu_addr
    clc
    adc #0xd0
    ldy #7
    bne 4f
3:  and #0x7f                /* nummer * 128 */
    lsr
    ror reu_addr
    clc
    adc #>REU_MASKS
    ldy #(REU_MASKS >> 16)
4:  sta reu_addr+1
    sty reu_addr+2
    lda #<s_head
    ldx #>s_head
    ldy #4
    jsr scan_get
    ldx s_at
    lda dig_kind,x
    bmi 5f
    lda #1                   /* fjerde byte er der maskens foerste */
    sta s_head+3
5:  lda s_head+3
    beq 9b                   /* tomt billede */
    bmi 9b                   /* tegner */
    bpl 6f
digger:                      /* graverens 9x3: forskydningen er lagt til */
    sta s_head
    sta s_head+1
    lda #3
    sta s_head+2
    lda #1
    sta s_head+3
6:  ldy #0
    lda s_head
    bpl 7f
    dey
7:  clc
    adc dig_x,x
    sta s_x
    tya
    adc dig_page,x
    sta s_x+1
    ldy #0
    lda s_head+1
    bpl 8f
    dey
8:  clc
    adc dig_y,x
    sta s_y
    tya
    adc dig_ypage,x
    sta s_y+1
    bpl 10f
    clc                      /* over banen: kun resten af hoejden */
    lda s_head+2
    adc s_y
    bcc 99f                  /* stadig negativ */
    beq 99f
    sta s_head+2
    lda #0
    sta s_y
    sta s_y+1
10: /* raekker = (hoejde + 7) >> 3, og en til, naar y ikke er delelig */
    lda s_y
    and #7
    cmp #1
    lda #0
    adc #0
    sta s_rows
    lda s_head+2
    clc
    adc #7
    lsr
    lsr
    lsr
    adc s_rows
    sta s_rows
    lda s_x
    and #15
    cmp #1
    lda s_head+3
    adc #0
    sta s_cols
    ldx #3
11: lsr s_y+1
    ror s_y
    dex
    bne 11b
    ldx #4                   /* soejlen med fortegn */
12: lda s_x+1
    cmp #0x80
    ror s_x+1
    ror s_x
    dex
    bne 12b
13: lda s_x+1                /* soejlerne til venstre for banen */
    bpl 14f
    inc s_x
    bne 15f
    inc s_x+1
15: dec s_cols
    bne 13b
99: rts
14: sec                      /* og til hoejre for den */
    lda map_cols
    sbc s_x
    beq 99b
    bcc 99b
    cmp s_cols
    bcs scan_row
    sta s_cols
scan_row:
    ldx s_y
    cpx map_rows
    bcs 99b
    lda rowlo,x              /* raekken er 2 * soejler: flagene staar sidst */
    clc
    adc map_cols
    sta reu_addr
    lda rowhi,x
    adc #>REU_TILES
    sta reu_addr+1
    clc
    lda reu_addr
    adc s_x
    sta reu_addr
    bcc 1f
    inc reu_addr+1
1:  lda #(REU_TILES >> 16)
    sta reu_addr+2
    lda #<s_flag
    ldx #>s_flag
    ldy s_cols
    jsr scan_get
    ldy s_cols
2:  dey
    bmi 6f
    lda s_flag,y
    beq 2b
    ldx #1
    stx everywhere
    cmp #2
    bne 2b
    tya                      /* staal med huller i billedet */
    clc
    adc s_x
    sta s_n
    ldx n_marks
3:  dex
    bmi 4f
    lda mark_col,x
    cmp s_n
    bne 3b
    lda mark_row,x
    cmp s_y
    bne 3b
    beq 2b
4:  ldx n_marks
    lda s_n
    sta mark_col,x
    lda s_y
    sta mark_row,x
    inc n_marks
    bne 2b
6:  inc s_y
    dec s_rows
    beq 7f
    jmp scan_row
7:  rts

/* A/X = buffer, Y = antal; reu_addr er sat */
scan_get:
    sta reu_c64
    stx reu_c64+1
    sty reu_len
    lda #0
    sta reu_len+1
    lda #0x91
    sta reu_cmd
    jmp reu_transfer

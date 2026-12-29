/* Jorden: sondering, staal og stempler.
 * spejler l2-sim/src/terrain.rs ptr()/word()/bit() for solid-planet:
 *   row(y)  = y*cols*2  naar 0 <= y < 672, ellers 0   (rowtab, tribe.s)
 *   at      = (x>>4)*2 + row          (byte-offset i planet)
 *   word    = u16 LE paa REU_PLANES + 4*PLANE_SIZE + at   (solid-planet)
 *   bit     = 0x8000 >> (x&15)                    (masktab)
 * Resultat (0/1) i A og so_res. Ord-cache (sidste at) holder DMA
 * nede naar sonderingen staar fast (Astra §3).
 */

.include "layout.inc"
.include "tribe.inc"

.equ SOLID_PLANE_OFF, 4 * PLANE_SIZE   /* 125952 = 0x1EC00 */

.section ".text.kern", "ax", @progbits

.globl solid_at
solid_at:               /* bevarer Y */
    /* ---- row(y) ---- */
    ldx t_y + 1
    cpx #2
    bcc valid_row
    bne so_norow
    lda t_y
    cmp #160
    bcs so_norow
valid_row:
    ldx t_y
    lda rowlo, x
    sta t_at
    lda rowhi, x
    ldx t_y + 1
    beq row_done
row_page:
    clc
    adc row_stride
    dex
    bne row_page
    beq row_done
so_norow:
    lda #0
    sta t_at
row_done:
    sta t_at + 1
    /* ---- at += (x>>4)*2 ---- */
    ldx t_x + 1
    cpx #8
    bcc so_near
    txa                 /* langt ude (ogsaa negative tal) */
    lsr
    lsr
    lsr
    clc
    adc t_at + 1
    sta t_at + 1
    txa
    and #7
    tax
so_near:
    lda t_x
    lsr
    lsr
    lsr
    and #0x1e
    ora shl5, x
    clc
    adc t_at
    sta t_at
    bcc 1f
    inc t_at + 1
1:  /* ---- ord-cache ---- */
    cmp so_cache_at
    bne so_fetch
    lda t_at + 1
    cmp so_cache_at + 1
    beq so_hit
so_fetch:
    lda #<so_word
    sta reu_c64
    lda #>so_word
    sta reu_c64 + 1
    lda #2
    sta reu_len
    lda #0
    sta reu_len + 1
    lda t_at
    sta so_cache_at
    sta reu_addr        /* planets lave byte er 0 */
    lda t_at + 1
    sta so_cache_at + 1
    clc
    adc #>SOLID_PLANE_OFF
    sta reu_addr + 1
    lda #1
    ldx t_at + 1
    bpl positive_offset
    lda #0
positive_offset:
    adc #0
    sta reu_addr + 2
    lda #0xb1
    sta 0xDF01
so_hit:
    /* ---- maske = 0x8000 >> (x&15) ---- */
    lda t_x
    and #7
    tax
    lda t_x
    and #8
    bne 1f
    lda so_word + 1
    and bit8, x
    beq 2f
    lda #1
2:  rts
1:  lda so_word
    and bit8, x
    beq 2b
    lda #1
    rts

/* 0x80 >> n; n << 5 */
bit8: .byte 0x80, 0x40, 0x20, 0x10, 0x08, 0x04, 0x02, 0x01
.globl shl5, bit8
shl5: .byte 0x00, 0x20, 0x40, 0x60, 0x80, 0xa0, 0xc0, 0xe0

.section ".bss", "aw", @nobits
.globl t_x
t_x:
    .space 2
.globl t_y
t_y:
    .space 2
.globl so_res
so_res:
    .space 1
.globl t_at
t_at:
    .space 2
so_word:
    .space 2
.globl so_cache_at
so_cache_at:
    .space 2
/* Stemplerne, i den raekkefoelge de skal skrives: mask 8 er en firkant paa 9 x 3
 * punkter (dig_kind 0), en byggesten 6 x 1 (1), Classics masker 2-14 og
 * stammernes $80 + billede. Koeen er en ring: de feltet dig_past seneste, der alle
 * slettede, og efter hvilke intet er tegnet, huskes. Et stempel, der er magen til et
 * af dem, kan ikke aendre noget og springes over (straalen og flammen sletter
 * det samme 15 trin i traek). */
.equ PAST_MAX, 40
.globl dig_count, dig_head, dig_last, dig_kind, dig_x, dig_page, dig_y, dig_ypage
dig_count: .space 1     /* i koe */
dig_head: .space 1      /* den naeste plads */
dig_last: .space 1      /* saa mange skrev den sidste flush: de sidste i ringen */
dig_index: .space 1
.globl dig_past
dig_past: .space 1
dig_far: .space 1       /* saa langt tilbage laa den magen til sidst */
dig_kind: .space DIG_RING
dig_x: .space DIG_RING
dig_page: .space DIG_RING
dig_y: .space DIG_RING
dig_ypage: .space DIG_RING
paint: .space 1         /* 0: slet, 1: tegn i byggefarven, 2: i den haeldte */
.section ".text.kern", "ax", @progbits
/* A = arten: X = pladsen, som er taget. */
new_dig:
    ldx dig_head
    sta dig_kind,x
    inc dig_count
    inc dig_head
    bpl 1f
    lda #0
    sta dig_head
1:  rts
.globl queue_dig
queue_dig:
    lda #0
    jsr new_dig
    sec
    lda current
    sbc #4
    sta dig_x,x
    sta t_x
    lda current+1
    sbc #0
    sta dig_page,x
    sta t_x+1
    sec
    lda current+2
    sbc #2
    sta dig_y,x
    lda current+3
    sbc #0
    sta dig_ypage,x
    /* Steel probes at -4, 0, +4 span at most two 16-pixel cells.
     * The two endpoints therefore cover the centre as well. */
    jsr steel_at
    bne steel_done
    clc
    lda t_x
    adc #8
    sta t_x
    bcc steel_at
    inc t_x+1
steel_at:
    lda current+2
    ldx current+3
    jmp steel_row
/* A = k: proev feltet ved (t_x, py - k); t_y saettes til py - k. */
.globl steel_up
steel_up:
    sta t_y
    sec
    lda current+2
    sbc t_y
    sta t_y
    lda current+3
    sbc #0
    sta t_y+1
    tax
    lda t_y
/* A/X = y (lo/hi), t_x = x: staalflaget for feltet. Over banen: raekke 0. */
.globl steel_row
steel_row:
    cpx #3
    bcc row_in
    lda #0
    tax
row_in:
    lsr
    lsr
    lsr
    ora shl5,x
    tax
    lda #<so_res
    sta reu_c64
    lda #>so_res
    sta reu_c64+1
    lda #1
    ldy #0
    jsr steel_get
    lda so_res
steel_done:
    rts
/* X = raekken, A = antal, Y = 0 ($ff: t_x er negativ): flagene fra feltet ved
 * t_x til (reu_c64). Bevarer X. */
steel_get:
    sta reu_len
    lda #0
    sta reu_len+1
    lda t_x+1
    asl
    asl
    asl
    asl
    sta so_res
    lda t_x
    lsr
    lsr
    lsr
    lsr
    ora so_res
    clc
    adc rowlo,x
    sta reu_addr
    tya
    adc rowhi,x
    clc
    adc #>REU_TILES
    sta reu_addr+1
    lda #(REU_TILES >> 16)
    sta reu_addr+2
    lda #0xb1
    sta 0xDF01
    rts

/* Trinnet fylder seks pixel med farve 7 og fast grund. */
.globl queue_brick
queue_brick:
    lda #1
    jsr new_dig
    lda current+2
    sec
    sbc #1
    sta dig_y,x
    lda current+3
    sbc #0
    sta dig_ypage,x
    lda current
    ldy current+4
    bpl brick_right
    sec
    sbc #4
    bcc brick_store
brick_right:
    sec
brick_store:
    sta dig_x,x
    lda current+1
    sbc #0
    sta dig_page,x
    rts

/* Koeen gemmer maskens nummer og foeddernes position. */
.globl queue_mask
queue_mask:
    jsr new_dig
    lda current
    sta dig_x,x
    lda current+1
    sta dig_page,x
    lda current+2
    sta dig_y,x
    lda current+3
    sta dig_ypage,x
    rts

/* Et stempel fra stammekoden (PC: queue(x, y, -maske, billede, ERASE)):
 * A = maske (1-12), Y = billede, t_x/t_y = punktet. */
.globl queue_stamp
queue_stamp:
    ldx dig_count
    cpx #DIG_RING-1
    bcc 1f
    lda #MISSING_QUEUE
    jmp missing
1:  tax
    tya
    clc
    adc mask_first,x
    ora #0x80
    jsr new_dig
    lda t_x
    sta dig_x,x
    lda t_x+1
    sta dig_page,x
    lda t_y
    sta dig_y,x
    lda t_y+1
    sta dig_ypage,x
    rts

.globl flush_digs
flush_digs:
    lda dig_count
    sta dig_last        /* de kan laeses, til de naeste kommer i koe (redraw.s) */
    bne 1f
    rts
1:  sec
    lda dig_head
    sbc dig_count
    and #DIG_RING-1
    sta dig_index
    clc                 /* saa mange i koe, at de har skrevet i det huskede? */
    lda dig_count
    adc dig_past
    bpl stamp_next
    lda #0
    sta dig_past
/* Samme raekkefoelge som flush_stamps i Rust. Paa bane 2 graver
 * figur 11 i et trin, som figur 10 bygger i samme pass. */
stamp_next:
    ldx dig_index
    lda dig_x,x
    sta t_x
    lda dig_page,x
    sta t_x+1
    lda dig_y,x
    sta t_y
    lda dig_ypage,x
    sta t_y+1
    ldy #1              /* et ord pr. raekke */
    sty mask_buf+3
    dey
    sty paint
    lda dig_kind,x
    bpl 1f
    jmp wide_mask
1:  lsr
    bne classic_mask    /* 2-14 */
    bcs brick
    lda #3              /* mask 8: 9 x 3 */
    sta mask_buf+2
    ldx #4
2:  lda #0x80
    sta mask_buf+4,x
    lda #0xff
    sta mask_buf+5,x
    dex
    dex
    bpl 2b
    bmi at_corner
brick:
    sty mask_buf+4
    lda #0xfc
    sta mask_buf+5
    lda #1
    sta mask_buf+2
    sta paint
at_corner:
    jsr stamp
again:
    inc dig_past        /* huskes, hvis det slettede */
    lda paint
    beq 1f
    lda #0
    sta dig_past
1:  lda dig_past
    cmp #PAST_MAX+1
    bcc 2f
    dec dig_past
2:  inc dig_index
    lda dig_index
    and #DIG_RING-1
    sta dig_index
    dec dig_count
    beq 3f
    jmp stamp_next
3:  rts

/* Classic: 64 byte paa $7D000 + 64 * nummer: dx, dy, raekker, saa raekkerne. */
classic_mask:
    lda dig_kind,x
    lsr
    lsr
    ora #0xd0
    sta reu_addr+1
    lda dig_kind,x
    ror
    ror
    ror
    and #0xc0
    sta reu_addr
    lda #7
    sta reu_addr+2
    lda #<(mask_buf+1)
    ldx #64
    jsr mask_fetch
    ldx #0
2:  lda mask_buf+1,x
    sta mask_buf,x
    inx
    cpx #3
    bne 2b
    lda #1
    sta mask_buf+3
    bne masked

/* Stammernes masker: REU_MASKS + 128 * nummer, 16 eller 32 punkter brede.
 * [0] dx, [1] dy, [2] raekker, [3] ord pr. raekke (bit 7: tegn), derefter
 * raekkerne. */
wide_mask:
    jsr seen_before
    bcs again
    ldx dig_index
    lda dig_kind,x
    and #0x7f
    lsr
    tax
    lda #0
    ror
    sta reu_addr
    txa
    clc
    adc #>REU_MASKS
    sta reu_addr+1
    lda #(REU_MASKS >> 16)
    sta reu_addr+2
    lda #<mask_buf
    ldx #96
    jsr mask_fetch
masked:
    jsr stamp_mask
    jmp again

mask_fetch:             /* A = lav adresse, X = antal */
    sta reu_c64
    lda #>mask_buf      /* maa ikke krydse en side: .balign nedenfor */
    sta reu_c64+1
    stx reu_len
    lda #0
    sta reu_len+1
    lda #0xb1
    sta 0xDF01
    rts

/* C = 1: et af de dig_past seneste stempler er magen til nr. dig_index. */
seen_before:
    ldx dig_index
    lda dig_past
    beq 8f
    sta rows_left
    sec                 /* foerst saa langt tilbage som sidst */
    txa
    sbc dig_far
    and #DIG_RING-1
    tay
    lda dig_far
    beq 2f
    cmp rows_left
    beq 1f
    bcs 2f
1:  jsr same
    beq 9f
2:  txa
    tay
3:  dey
    bpl 4f
    ldy #DIG_RING-1
4:  lda dig_x,y
    cmp dig_x,x
    bne 5f
    jsr same
    beq 7f
5:  dec rows_left
    bne 3b
8:  clc
    rts
7:  sty dig_far
    sec
    txa
    sbc dig_far
    and #DIG_RING-1
    sta dig_far
9:  sec
    rts
same:                   /* EQ: plads X og Y er ens */
    lda dig_x,y
    cmp dig_x,x
    bne 1f
    lda dig_y,y
    cmp dig_y,x
    bne 1f
    lda dig_kind,y
    cmp dig_kind,x
    bne 1f
    lda dig_page,y
    cmp dig_page,x
    bne 1f
    lda dig_ypage,y
    cmp dig_ypage,x
1:
same_done:
    rts

/* En haeldet draabe, der er faldet til ro (pc set_pixel): fast punkt i
 * farve 4 i (t_x, t_y). Udenfor banen sker intet. */
.globl pour_pixel
pour_pixel:
    lda #0
    sta dig_past
    sta mask_buf+4
    lda #0x80
    sta mask_buf+5
    lda #1
    sta mask_buf+2
    sta mask_buf+3
    lda #2
    sta paint
    bne stamp

/* Tegn et skudbillede (lib/shot.s): reu_addr er sat til dets 36 byte, der er som
 * masken nedenfor, og (t_x, t_y) til stedet. */
.globl stamp_frame
stamp_frame:
    lda #<mask_buf
    ldx #36
    jsr mask_fetch
    lda #0
    sta dig_past
    lda mask_buf+2
    beq same_done
    lda #2
    sta paint
    lda #1
    sta mask_buf+3
    bne stamp_moved
/* mask_buf som stammernes masker, tegnet fra (t_x, t_y). */
stamp_mask:
    lda mask_buf+3      /* bit 7: masken tegner (pc DRAW) */
    asl
    lda #0
    rol
    sta paint
    lda mask_buf+3
    and #0x7f
    sta mask_buf+3
stamp_moved:
    ldy #0
    lda mask_buf
    bpl 1f
    dey
1:  clc
    adc t_x
    sta t_x
    tya
    adc t_x+1
    sta t_x+1
    ldy #0
    lda mask_buf+1
    bpl 2f
    dey
2:  clc
    adc t_y
    sta t_y
    tya
    adc t_y+1
    sta t_y+1

/* Skriver mask_buf+2 raekker a mask_buf+3 ord (1-2) fra mask_buf+4 i det faste
 * plan og i skaermbilledet, med oeverste venstre hjoerne i (t_x, t_y). paint = 0
 * sletter (staal bliver staaende; pc'en gendanner det), ellers tegnes.
 *
 * Billedet hentes en cellelinje ad gangen (8 raekker, op til tre felter), jorden en
 * raekke ad gangen, og kun det, der blev aendret, skrives tilbage. De fire
 * farveplaner i REU'en roeres ikke: intet paa C64'en laeser dem.
 * Byte nr. 0-5 i st_m, st_word og st_ok staar som i jorden: ordets lave byte, dvs. de
 * hoejre 8 punkter, foerst. */
stamp:
    lda #0xff           /* ulige: ingen adresse passer */
    sta so_cache_at
    ldx mask_buf+3
    lda t_x
    and #15
    beq 1f
    inx
1:  cmp #8
    ldy #0
    bcc 2f
    iny
2:  sty st_skip         /* hele byte, masken skydes til hoejre ... */
    and #7
    sta st_bits         /* ... og resten */
    txa
    asl
    sta st_n            /* byte pr. raekke */
    lda t_x
    and #0xf0
    sta t_x
    /* felterne i banen (uden for er t_x ogsaa negativ) */
    ldx #0
3:  lda t_x
    cmp map_w
    lda t_x+1
    sbc map_w+1
    lda #0
    bcs 5f
    /* walk.s husker gulve pr. soejle */
    ldy t_x
    .irp k, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15
    sta flat_y+\k,y
    .endr
    lda #0xff
5:  sta st_in,x
    sta st_in+1,x
    clc
    lda t_x
    adc #16
    sta t_x
    bcc 6f
    inc t_x+1
6:  inx
    inx
    cpx st_n
    bne 3b
    /* tilbage til det foerste felt */
    txa
    asl
    asl
    asl
    eor #0xff
    sec
    adc t_x
    sta t_x
    bcs 7f
    dec t_x+1
7:  lda #0
    sta st_at
    sta st_open

st_row:
    lda t_y
    cmp map_h
    lda t_y+1
    sbc map_h+1
    bcc 1f
    jmp st_skip_row
1:  lda st_open
    bne 2f
    jsr open_line
2:  /* masken, skudt paa plads */
    ldy st_at
    lda st_skip
    bne 3f
    lda mask_buf+5,y
    sta st_m+1
    lda mask_buf+4,y
    sta st_m
    lda #0
    sta st_m+3
    sta st_m+2
    sta st_m+5
    sta st_m+4
    lda mask_buf+3
    lsr
    bcs 4f              /* et ord */
    lda mask_buf+7,y
    sta st_m+3
    lda mask_buf+6,y
    sta st_m+2
    jmp 4f
3:  lda #0
    sta st_m+1
    sta st_m+2
    sta st_m+5
    sta st_m+4
    lda mask_buf+5,y
    sta st_m
    lda mask_buf+4,y
    sta st_m+3
    lda mask_buf+3
    lsr
    bcs 4f
    lda mask_buf+7,y
    sta st_m+2
    lda mask_buf+6,y
    sta st_m+5
4:  ldx st_bits
    beq 7f
    lda mask_buf+3
    lsr
    bcc 6f
5:  lsr st_m+1
    ror st_m
    ror st_m+3
    ror st_m+2
    dex
    bne 5b
    beq 7f
6:  lsr st_m+1
    ror st_m
    ror st_m+3
    ror st_m+2
    ror st_m+5
    ror st_m+4
    dex
    bne 6b
7:  /* jordens raekke */
    lda st_ground
    sta reu_addr
    lda st_ground+1
    sta reu_addr+1
    lda st_ground+2
    sta reu_addr+2
    lda #0xb1
    sta 0xDF01
    ldx st_n
    dex
st_byte:
    lda st_m,x
    ldy paint           /* kun fast jord graves vaek i billedet: billeder uden (lugen, */
    bne 1f              /* faelder, kulisser) tegner pc'en igen, ogsaa bag en bro */
    and st_word,x
1:  and st_ok,x
    beq st_byte_next
    sta st_m,x
    /* et multicolour-punkt er to punkter: bred hvert bit ud til parret */
    and #0xaa
    lsr
    ora st_m,x
    sta st_wide
    lda st_m,x
    and #0x55
    asl
    ora st_wide
    sta st_wide
    lda t_y
    and #7
    ora st_cell,x
    tay
    lda paint
    bne st_draw
    lda st_m,x
    eor st_word,x       /* masken er kun faste punkter */
    sta st_word,x
    inc st_new
    lda st_wide
    eor #0xff
    and st_gfx,y
    cmp st_gfx,y
    beq st_byte_next
    bne 2f
st_draw:
    lda st_m,x
    ora st_word,x
    sta st_word,x
    inc st_new
    lda st_wide
    ora st_gfx,y
2:  sta st_gfx,y
    lda #1
    sta st_hit,x
    sta gfx_dirty
    sta st_open         /* 1: billedet er aendret */
st_byte_next:
    dex
    bpl st_byte
    lda st_new
    beq 3f
    lda #0
    sta st_new
    lda #0xb0
    sta 0xDF01
3:  clc
    lda st_ground
    adc row_stride
    sta st_ground
    bcc 4f
    inc st_ground+1
    bne 4f
    inc st_ground+2
4:  lda t_y
    and #7
    cmp #7
    beq st_close
    lda mask_buf+2
    cmp #1
    bne st_skip_row
st_close:
    jsr close_line
st_skip_row:
    inc t_y
    bne 1f
    inc t_y+1
1:  lda mask_buf+3
    asl
    adc st_at
    sta st_at
    dec mask_buf+2
    beq 2f
    jmp st_row
2:
    rts

/* I programmet, ikke i kernens omraade: der er mere plads (link.ld). */
.section ".text.stamp", "ax", @progbits
/* En ny cellelinje: staalflag, billedets celler og jordens adresse. */
open_line:
    lda #0x80
    sta st_open
    lda t_y
    ldx t_y+1
    lsr
    lsr
    lsr
    ora shl5,x
    tax
    stx st_line
    ldy #5
1:  lda st_in,y
    sta st_ok,y
    lda #0
    sta st_hit,y
    dey
    bpl 1b
    sta st_new
    lda paint
    bne 4f
    lda #<st_steel
    sta reu_c64
    lda #>st_steel
    sta reu_c64+1
    ldy #0
    lda t_x+1
    bpl 2f
    dey
2:  lda st_n
    lsr
    jsr steel_get
    ldy #2
3:  lda st_steel,y
    beq 5f
    tya
    asl
    tax
    lda #0
    sta st_ok,x
    sta st_ok+1,x
5:  dey
    bpl 3b
    ldx st_line
4:  /* billedet: cellrow + t_x */
    clc
    lda t_x
    adc cellrow_lo,x
    sta st_pic
    lda t_x+1
    adc cellrow_hi,x
    sta st_pic+1
    lda #0xb1
    jsr gfx_dma
    /* jorden: raekken + t_x / 8 */
    ldy #0
    lda t_x+1
    bpl 6f
    dey
6:  and #7
    tax
    lda t_x
    lsr
    lsr
    lsr
    ora shl5,x
    ldx t_y
    clc
    adc rowlo,x
    sta st_ground
    tya
    adc rowhi,x
    ldx t_y+1
    beq 8f
7:  clc
    adc row_stride
    dex
    bne 7b
8:  tax
    clc
    adc #>SOLID_PLANE_OFF
    sta st_ground+1
    txa                 /* negativ: felterne begynder til venstre for banen */
    bmi 81f
    lda #1
    bne 82f
81: lda #0
82: adc #0
    sta st_ground+2
    /* DMA'en af jordens raekker */
    lda #<st_word
    sta reu_c64
    lda #>st_word
    sta reu_c64+1
    lda st_n
    sta reu_len
    lda #0
    sta reu_len+1
    rts

/* A = kommandoen: cellelinjens celler mellem REU'en og st_gfx */
gfx_dma:
    pha
    lda #<st_gfx
    sta reu_c64
    lda #>st_gfx
    sta reu_c64+1
    lda st_pic
    sta reu_addr
    lda st_pic+1
    clc
    adc #>REU_GFX_BITMAP
    sta reu_addr+1
    lda #(REU_GFX_BITMAP >> 16)
    sta reu_addr+2
    lda st_n
    asl
    asl
    asl
    sta reu_len
    lda #0
    sta reu_len+1
    pla
    sta 0xDF01
    rts

/* Slut paa cellelinjen: skriv billedet, hvis det er aendret, og cellernes farver:
 * brofarven, hvor der er tegnet, og lemmingfarverne (bob.s), hvor alt er vaek. */
close_line:
    ldx st_open
    lda #0
    sta st_open
    dex
    bne 9f              /* $80: intet er aendret */
    lda #0xb0
    jsr gfx_dma
    lda #1
    sta reu_len
    /* cellens nummer: st_pic / 8 */
    ldx #3
1:  lsr st_pic+1
    ror st_pic
    dex
    bne 1b
2:  /* X = cellen fra venstre */
    txa
    eor #1
    tay
    lda st_hit,y
    beq 7f
    lda paint           /* 1: byggefarven, 2: den haeldte */
    beq 4f
    clc
    adc #<(gfx_brick - 1)
    tay
    bne 5f
4:  txa
    asl
    asl
    asl
    tay
    lda #0
    .irp k, 0, 1, 2, 3, 4, 5, 6, 7
    ora st_gfx+\k,y
    .endr
    bne 7f
    ldy #<gfx_lem_screen
    lda #>(REU_GFX_SCREEN & 0xffff)
    jsr cell_colour
    ldy #<gfx_lem_colour
5:  lda #>(REU_GFX_COLOUR & 0xffff)
    jsr cell_colour
7:  inx
    cpx st_n
    bne 2b
9:  rts
/* Y = byten (gfx_...), A = side i billedets bank: skriv for celle X */
cell_colour:
    sta st_wide
    sty reu_c64
    lda #>gfx_brick     /* de fire ligger paa samme side: .balign nedenfor */
    sta reu_c64+1
    clc
    txa
    adc st_pic
    sta reu_addr
    lda st_pic+1
    adc #0
    and #0x1f           /* st_pic var negativ til venstre for foerste celle */
    clc
    adc st_wide
    sta reu_addr+1
    lda #0xb0
    sta 0xDF01
    rts
/* hvor byte x's celle begynder i st_gfx */
st_cell: .byte 8, 0, 24, 16, 40, 32

.section ".bss.gap", "aw", @nobits
.balign 128
mask_buf: .space 100
.globl gfx_brick, gfx_dirty, gfx_lem_screen, gfx_lem_colour
gfx_brick: .space 2     /* pc-farve 7 og 4 */
gfx_lem_screen: .space 1
gfx_lem_colour: .space 1
.section ".bss", "aw", @nobits
gfx_dirty: .space 1
rows_left: .space 1
st_n: .space 1          /* byte pr. raekke: 2, 4 eller 6 */
st_skip: .space 1
st_bits: .space 1
st_at: .space 1         /* i masken */
st_line: .space 1       /* cellelinjen */
st_open: .space 1       /* 0: ingen linje hentet, $80 hentet, 1 aendret */
st_new: .space 1        /* jordens raekke er aendret */
st_wide: .space 1
st_ground: .space 3     /* jordens raekke i REU'en */
st_pic: .space 2        /* cellelinjen fra billedets start */
st_in: .space 6         /* $ff: byten er inden for banen */
st_ok: .space 6         /* ... og ikke staal i denne linje */
st_hit: .space 6        /* cellen er aendret */
st_steel: .space 3
st_m: .space 6
st_word: .space 6
st_gfx: .space 48

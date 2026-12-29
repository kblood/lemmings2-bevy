/* Objekterne paa skaermen (level_view.rs view): udgange, klapper, faelder,
 * vand og ild, gyngeled, kanonloeb og katapulter. c64-gfx regner billederne
 * ud paa forhaand (REU_ANIMHEAD og frem, se anims() dér). view.c kalder
 * hook_view, naar udsnittet er hentet ind i den skjulte skaerm og foer
 * figurerne: celler skrives direkte i bitmap og skaerm-RAM (farve-RAM er fast
 * for animerede celler), og bevaegelige sprites tegnes med bob_put.
 *
 * Billedet for en del, der loeber af sig selv, er trinnene modulo antallet af
 * billeder; ellers staar det i objektposten (REU $40000), som objects.s,
 * cannon.s og swing.s retter. Classic har intet andet overlay end kaldene hertil
 * og taeller selv de linkede, loebende deles billedord (hook_draw). */
.include "layout.inc"
.include "tribe.inc"

/* Cellerne staar i REU'en i striber (start.c: strips): poster a 10 byte med
 * tegnsoejle, raekke, art, antal billeder, tegn i bredden, -, postens billedord
 * og foerste billedes side (16 bit); pr. sprite 0, $ff, $80|art, 0 og spritens
 * post. Et billede fylder en side: 8 byte bitmap pr. tegn fra 0, skaerm fra 208. */
.equ REU_STRIPS, 0x540000    /* "L2ST", antal; posterne fra +16 */
.equ SCREEN_AT, 208
/* c64-gfx: "L2AN", antal (ord), posternes adresse, felternes adresse (3 byte) */
.equ REU_ANIMHEAD, 0x30c00
/* image.rs: antal, saa {billedordets plads fra OBJECTS (ord), antal billeder} */
.equ REU_ANIMTICKS, 0x30e00
.equ TICKS_MAX, 8
.equ MODE_FREE, 0       /* t mod n */
.equ MODE_MOVED, 1      /* postens billede; 0 er banebilledet */
.equ MODE_RECORD, 2     /* postens billede */
.equ MODE_HATCH, 3      /* aabner fra trin 30 */
.equ MODE_BOB, 0x80
.equ CHUNK, 14          /* poster, der hentes paa en gang */
.equ TE, 10             /* byte pr. post i tabellen */

/* common/anim.s kalder anim_init ved banestart og anim_tick i hvert trin. */
.globl anim_init, anim_tick

/* det, der huskes fra trin til trin; anim_init saetter det */
.section ".bss.screen0", "aw", @nobits
atime: .space 1               /* trin siden start, hoejst 255 */
/* cnt[n] = billedet for en loebende del med n billeder, n = 1..32: pc'en
 * animerer en gang, foer foerste trin (Sim::new), saa den staar paa 1 */
cnt: .space 33
/* "L2AN", antal, felternes bank, tabellens adresse (3), listernes bank */
ahead: .space 10
strips: .space 1              /* antal poster */
ticks: .space 1 + 3 * TICKS_MAX
two: .space 2
left: .space 1
/* resten bruges kun, mens der tegnes ($01 = $35): under KERNAL, efter bitmap B (link.ld) */
.section ".bss.highbuf", "aw", @nobits
posbuf: .space TE * CHUNK
ent: .space 10
rec: .space 8
pptr: .space 2            /* naeste stykke af tabellen */
last_at: .space 1
pos: .space 1
lastrec: .space 2             /* den sidst hentede post og dens billedord */
lastfrm: .space 2
scpage: .space 1              /* skjult skaerm: hoej byte */
frm: .space 1
diff: .space 2
dest: .space 2
len: .space 1
skip: .space 1                /* tegn af striben til venstre for udsnittet */
bx: .space 2
by: .space 2
px: .space 2
py: .space 2
bidx: .space 2
tx: .space 1
ty: .space 1

/* reu_c64 = \to, reu_len = \n */
.macro want to, n
    lda #<\to
    sta reu_c64
    lda #>\to
    sta reu_c64+1
    lda #\n
    sta reu_len
.endm
/* hent A byte til \to fra REU-adressen i registrene (den taeller videre);
 * afbrydelser skal vaere slaaet fra, for musikken bruger ogsaa REU'en */
.macro cto to
    lda #<\to
    sta 0xDF02
    lda #>\to
    sta 0xDF03
.endm

.section ".text.anim", "ax", @progbits
/* A = laengde (under 256) */
dma:
    sta 0xDF07
    lda #0
    sta 0xDF08
    sta 0xDF0A
    lda #0x91
    sta 0xDF01
    rts

anim_init:
    lda #0
    sta atime
    sta strips
    ldx #32
    lda #1
4:  sta cnt,x
    dex
    bne 4b
    stx cnt+1
    want ticks, (1 + 3 * TICKS_MAX)
    lda #<REU_ANIMTICKS
    ldx #>REU_ANIMTICKS
    jsr at_fixed
    want ahead, 10
    lda #<REU_ANIMHEAD
    ldx #>REU_ANIMHEAD
    jsr at_fixed
    ldx #3
1:  lda ahead,x
    cmp magic,x
    bne 2f
    dex
    bpl 1b
    lda #<anim_render
    sta hook_view
    lda #>anim_render
    sta hook_view+1
2:  lda tribe                /* Classic har ingen .ovl.tick */
    bne 3f
    lda #<anim_tick
    sta hook_draw
    lda #>anim_tick
    sta hook_draw+1
3:  rts

/* A/X = adressen i banens billede (bank 3) */
at_fixed:
    sta reu_addr
    stx reu_addr+1
    lda #(REU_ANIMHEAD >> 16)
    sta reu_addr+2
/* reu_len's hoeje byte = 0, hent */
get:
    lda #0
    sta reu_len+1
    lda #0x91
    sta reu_cmd
    jmp reu_transfer

.section ".rodata.anim", "a", @progbits
magic: .ascii "L2AN"

/* ---------- et trin ---------- */
anim_tick:
    inc atime
    bne 1f
    dec atime
1:  ldx #32
2:  inc cnt,x
    txa
    cmp cnt,x
    bne 3f
    lda #0
    sta cnt,x
3:  dex
    bne 2b
    lda tribe
    bne 9f
    lda ticks                /* Classic: billedordet i posten */
    beq 9f
    sta left
    ldy #0
4:  ldx ticks+3,y            /* antal billeder */
    lda cnt,x
    sta two
    lda #0
    sta two+1
    lda ticks+1,y
    sta reu_addr
    lda ticks+2,y
    sta reu_addr+1
    lda #(REU_OBJECTS >> 16)
    sta reu_addr+2
    want two, 2
    lda #0
    sta reu_len+1
    lda #0x90
    sta reu_cmd
    jsr reu_transfer
    iny
    iny
    iny
    dec left
    bne 4b
9:  rts

/* ---------- et billede ---------- */
.section ".text.anim", "ax", @progbits
anim_render:
    lda strips               /* antallet hentes foerste gang (start.c har lavet dem) */
    bne 1f
    want strips, 1
    lda #<(REU_STRIPS + 4)
    sta reu_addr
    lda #>(REU_STRIPS + 4)
    sta reu_addr+1
    lda #(REU_STRIPS >> 16)
    sta reu_addr+2
    jsr get
    lda strips
    bne 1f
    rts
1:  sta left
    lda #<(REU_STRIPS + 16)
    sta pptr
    lda #>(REU_STRIPS + 16)
    sta pptr+1
    lda #0xff
    sta lastrec+1
    /* bitmap $a0/$e0, skaerm $8c/$c0 */
    ldx #0x8c
    lda bob_page
    cmp #0xa0
    beq 2f
    ldx #0xc0
2:  stx scpage
chunk:
    lda left
    bne 1f
    rts
1:  cmp #CHUNK
    bcc 2f
    lda #CHUNK
2:  tax
    eor #0xff
    sec
    adc left
    sta left
    txa                      /* * TE */
    asl
    sta last_at
    asl
    asl
    adc last_at
    sta last_at
    php
    sei
    lda pptr
    sta 0xDF04
    lda pptr+1
    sta 0xDF05
    lda #(REU_STRIPS >> 16)
    sta 0xDF06
    cto posbuf
    lda last_at
    jsr dma
    plp
    clc
    lda pptr
    adc #(TE * CHUNK)
    sta pptr
    bcc 3f
    inc pptr+1
3:  ldx #0
each:
    lda posbuf+1,x           /* raekken; $ff = sprite */
    bmi sprite
    sec
    sbc view_cam_y
    cmp #20
    bcs pass
    tay                      /* raekken i udsnittet */
    lda posbuf,x             /* tegnsoejlen - udsnittet */
    sec
    sbc view_cam_x
    bcc 1f
    cmp #40
    bcs pass
    sta dest
    adc posbuf+4,x           /* C = 0 */
    sbc #39                  /* tegn uden for til hoejre */
    bcc 11f
    sta skip
    lda posbuf+4,x
    sbc skip                 /* C = 1 */
    jmp 12f
11: lda posbuf+4,x
12: sta len
    lda #0
    sta skip
    beq 2f
1:  eor #0xff                /* til venstre for udsnittet */
    adc #1                   /* C = 0 */
    sta skip
    lda posbuf+4,x
    sec
    sbc skip
    beq pass
    bcc pass
    sta len
    lda #0
    sta dest
2:  stx pos
    jsr cell
    jmp 2f
sprite:
    stx pos
    jsr bob
2:  ldx pos
pass:
    txa
    clc
    adc #TE
    tax
    cpx last_at
    beq 1f
    jmp each
1:  jmp chunk

/* ---------- en stribe ---------- */
/* X = posten i posbuf, Y = raekken, dest = soejlen i udsnittet, len = tegn, der
 * ses, skip = tegn foer dem */
cell:
    sty dest+1
    lda posbuf+2,x
    bne 1f
    ldy posbuf+3,x           /* loeber af sig selv */
    lda cnt,y
    jmp 2f
1:  jsr frame
    bcs 11f
    rts
11: lda dest+1               /* viser banebilledet den senere, skal raekken hentes */
    clc
    adc bob_half
    tay
    lda #1
    sta bob_rows,y
    lda frm
2:  clc                      /* billedets side */
    adc posbuf+8,x
    tay
    lda posbuf+9,x
    adc #0
    php
    sei
    sta 0xDF06
    sty 0xDF05
    lda skip
    asl
    asl
    asl
    sta 0xDF04
    ldy dest+1               /* bitmap: raekke * 320 + soejle * 8 */
    lda dest
    asl
    asl
    asl                      /* C: over 255 */
    bcs 3f
    adc bob_rowlo,y
    sta diff
    lda bob_rowhi,y
    adc #0
    bcc 4f
3:  clc
    adc bob_rowlo,y
    sta diff
    lda bob_rowhi,y
    adc #1
4:  sta diff+1
    lda diff
    sta 0xDF02
    lda diff+1
    clc
    adc bob_page
    sta 0xDF03
    lda len
    asl
    asl
    asl
    jsr dma
    lda skip                 /* skaerm-RAM: en ottendedel saa langt inde */
    clc
    adc #SCREEN_AT
    sta 0xDF04
    lda diff
    lsr diff+1
    ror
    lsr diff+1
    ror
    lsr diff+1
    ror
    sta 0xDF02
    lda diff+1
    clc
    adc scpage
    sta 0xDF03
    lda len
    jsr dma
    plp
    rts

/* A = postens art (ikke fri), X = posten; frm = billedet; C=0: banebilledet viser det */
frame:
    cmp #MODE_HATCH
    bne 3f
    ldy posbuf+3,x
    dey
    lda atime
    sec
    sbc #30
    bcs 2f
    lda #0
2:  sta frm
    cpy frm
    beq 9f
    bcs 8f
    bcc 9f
3:  ldy posbuf+6,x           /* en del har ofte mange celler: husk den sidste */
    cpy lastrec
    bne 4f
    ldy posbuf+7,x
    cpy lastrec+1
    beq 5f
4:  ldy posbuf+6,x
    sty lastrec
    sty reu_addr
    ldy posbuf+7,x
    sty lastrec+1
    sty reu_addr+1
    pha
    lda #(REU_OBJECTS >> 16)
    sta reu_addr+2
    want lastfrm, 2
    jsr get
    pla
    ldx pos
5:  ldy lastfrm+1
    bne 9f
    ldy lastfrm
    sty frm
    cmp #MODE_MOVED
    bne 6f
    cpy #0
    beq 9f
6:  tya
    cmp posbuf+3,x
    bcs 9f
8:  sec
    rts
9:  clc
    rts

/* ---------- en sprite, der flytter sig ---------- */
/* ent: skridt, $80|art, brikker i bredden, i hoejden, delens plads, billeder,
 * 0, foerste billedblok; saa dx, dy (fortegnsbytes) pr. billede */
bob:
    lda posbuf+4,x           /* spritens post */
    sta two
    sta reu_addr
    lda posbuf+5,x
    sta two+1
    sta reu_addr+1
    lda ahead+9
    sta reu_addr+2
    want ent, 10
    jsr get
    clc                      /* dx, dy-listen efter posten */
    lda two
    adc #10
    sta diff
    lda two+1
    adc #0
    sta diff+1
    lda ent+4
    sta reu_addr
    lda ent+5
    sta reu_addr+1
    lda #(REU_OBJECTS >> 16)
    sta reu_addr+2
    want rec, 8
    jsr get
    lda rec+7
    bne 7f
    lda rec+6
    cmp ent+6
    bcc 8f
7:  rts
8:  sta frm
    want two, 2
    lda frm
    asl
    clc
    adc diff
    sta reu_addr
    lda diff+1
    adc #0
    sta reu_addr+1
    lda ahead+9
    sta reu_addr+2
    jsr get
    /* bx = x + dx - udsnit * 8, by ligesaa */
    lda view_cam_x
    sta px
    lda view_cam_x+1
    ldx #0
    jsr sub_at
    lda view_cam_y
    sta px
    lda view_cam_y+1
    ldx #2
    jsr sub_at
    /* billedblok = foerste + billede * brikker */
    lda ent+8
    sta bidx
    lda ent+9
    sta bidx+1
    lda ent+2                /* brikker pr. billede */
    ldx ent+3
    dex
    beq 2f
1:  clc
    adc ent+2
    dex
    bne 1b
2:  sta len
    ldx frm
    beq 4f
3:  clc
    lda bidx
    adc len
    sta bidx
    bcc 31f
    inc bidx+1
31: dex
    bne 3b
4:  lda by
    sta py
    lda by+1
    sta py+1
    lda ent+3
    sta ty
row:
    lda bx
    sta px
    lda bx+1
    sta px+1
    lda ent+2
    sta tx
tile:
    jsr tile_draw
    inc bidx
    bne 1f
    inc bidx+1
1:  clc
    lda px
    adc #24
    sta px
    bcc 2f
    inc px+1
2:  dec tx
    bne tile
    clc
    lda py
    adc #21
    sta py
    bcc 3f
    inc py+1
3:  dec ty
    bne row
9:  rts

/* px/A = udsnittet i celler (lav, hoej), X = 0 (x) eller 2 (y):
 * bx[X] = rec[X] + d - udsnit * 8 */
sub_at:
    asl px
    rol
    asl px
    rol
    asl px
    rol
    sta px+1
    ldy #0
    cpx #0
    beq 1f
    iny
1:  lda two,y
    pha
    clc
    adc rec,x
    sta bx,x
    lda rec+1,x
    adc #0
    sta bx+1,x
    pla
    bpl 2f
    dec bx+1,x
2:  sec
    lda bx,x
    sbc px
    sta bx,x
    lda bx+1,x
    sbc px+1
    sta bx+1,x
    rts

/* en brik paa 24x21 med hjoernet i (px, py); uden for billedet: intet */
tile_out:
    rts
tile_draw:
    clc                      /* -23 <= px < 320 */
    lda px
    adc #23
    tax
    lda px+1
    adc #0
    beq 2f
    cmp #1
    bne tile_out
    cpx #<(320+23)
    bcs tile_out
2:  clc                      /* -20 <= py < 160 */
    lda py
    adc #20
    tax
    lda py+1
    adc #0
    bne tile_out
    cpx #180
    bcs tile_out
    lda px+1                 /* halve punkter */
    cmp #0x80
    ror
    lda px
    ror
    sta bob_x
    lda py
    sta bob_y
    lda bidx
    sta bob_ix
    lda bidx+1
    sta bob_ix+1
    jmp bob_put

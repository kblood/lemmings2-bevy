/* Objekterne paa skaermen (level_view.rs view): udgange, klapper, faelder,
 * vand og ild, gyngeled, kanonloeb og katapulter. c64-gfx regner billederne
 * ud paa forhaand (REU_ANIMHEAD og frem, se anims() dér). view.c kalder
 * hook_view, naar udsnittet er hentet ind i den skjulte skaerm og foer
 * figurerne: celler skrives direkte i bitmap og skaerm-RAM (farve-RAM er fast
 * for animerede celler), og bevaegelige sprites tegnes med bob_draw.
 *
 * Billedet for en del, der loeber af sig selv, er trinnene modulo antallet af
 * billeder; ellers staar det i objektposten (REU $40000), som objects.s,
 * cannon.s og swing.s retter. Classic har intet andet overlay end denne fil
 * og taeller selv de linkede, loebende deles billedord (hook_draw). */
.include "layout.inc"
.include "tribe.inc"

/* Tabellen (anim.rs): pr. celle tegnsoejle, raekke, art, antal billeder, plads
 * (raekke * 40 + soejle), postens billedord og billedlisten; pr.
 * sprite 0, $ff, $80|art, 0 og spritens post. Billedlisten har felternes adresse
 * (16 bit) pr. billede. */
/* c64-gfx: "L2AN", antal (ord), posternes adresse, felternes adresse (3 byte) */
.equ REU_ANIMHEAD, 0x30c00
/* image.rs: antal, saa {billedordets plads fra OBJECTS (ord), antal billeder} */
.equ REU_ANIMTICKS, 0x30e00
.equ TICKS_MAX, 8
.equ R_SPRITES, 0x5c400
.equ MODE_FREE, 0       /* t mod n */
.equ MODE_MOVED, 1      /* postens billede; 0 er banebilledet */
.equ MODE_RECORD, 2     /* postens billede */
.equ MODE_HATCH, 3      /* aabner fra trin 30 */
.equ MODE_BOB, 0x80
.equ CHUNK, 16          /* poster, der hentes paa en gang */
.equ TE, 10             /* byte pr. post i tabellen */

.section ".ovl.init", "a", @progbits
    .word anim_init
.section ".ovl.tick", "a", @progbits
    .word anim_tick

.section ".data.anim", "aw", @progbits
atime: .byte 0               /* trin siden start, hoejst 255 */
/* cnt[n] = billedet for en loebende del med n billeder, n = 1..32: pc'en
 * animerer en gang, foer foerste trin (Sim::new), saa den staar paa 1 */
cnt: .byte 0, 0
    .space 31, 1
/* "L2AN", antal, felternes bank, tabellens adresse (3), listernes bank */
ahead: .space 10, 0
ticks: .space 1 + 3 * TICKS_MAX, 0
posbuf: .space TE * CHUNK, 0
ent: .space 10, 0
rec: .space 8, 0
two: .space 2, 0
pptr: .space 3, 0            /* naeste stykke af tabellen */
left: .byte 0
last_at: .byte 0
pos: .byte 0
lastrec: .word 0             /* den sidst hentede post og dens billedord */
lastfrm: .word 0
view_at: .word 0             /* udsnittets hjoerne: raekke * 40 + soejle */
bmpage: .byte 0              /* skjult bitmap og skaerm: hoeje byte */
scpage: .byte 0
frm: .byte 0
diff: .word 0
dest: .word 0
len: .byte 0
skip: .byte 0
bx: .word 0
by: .word 0
px: .word 0
py: .word 0
bidx: .word 0
tx: .byte 0
ty: .byte 0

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

.section ".data.anim.magic", "a", @progbits
magic: .ascii "L2AN"

/* ---------- et trin ---------- */
/* i .data: koerer hvert trin og maa ikke hentes fra REU'en (lib/seg.s) */
.section ".data.anim.tick", "awx", @progbits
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
    ldx #2
1:  lda ahead+6,x
    sta pptr,x
    dex
    bpl 1b
    lda ahead+4
    sta left
    lda #0xff
    sta lastrec+1
    /* view_at = camy * 40 + camx; camy * 5 er mere end en byte paa de hoeje
     * baner (84 raekker: camy op til 64) */
    lda #0
    sta view_at+1
    lda view_cam_y
    asl
    rol view_at+1
    asl
    rol view_at+1
    adc view_cam_y
    bcc 1f
    inc view_at+1
1:  asl
    rol view_at+1
    asl
    rol view_at+1
    asl
    rol view_at+1
    sta view_at
    clc
    lda view_at
    adc view_cam_x
    sta view_at
    lda view_at+1
    adc #0
    sta view_at+1
    /* bitmap $a0/$e0, skaerm $8c/$c0 */
    lda bob_page
    sta bmpage
    ldx #0x8c
    cmp #0xa0
    beq chunk
    ldx #0xc0
chunk:
    stx scpage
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
    lda pptr+2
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
    bne 3f
    inc pptr+2
3:  ldx #0
each:
    lda posbuf+1,x           /* raekken; $ff = sprite */
    bmi sprite
    sec
    sbc view_cam_y
    cmp #20
    bcs pass
    lda posbuf,x             /* tegnsoejlen - udsnittet: -1..39 kan ses */
    sec
    sbc view_cam_x
    clc
    adc #1
    cmp #41
    bcs pass
    stx pos
    sta skip                 /* soejlen + 1 */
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
    bne each
    ldx scpage
    jmp chunk

/* ---------- en celle: 16 gange 8 punkter, to tegn ---------- */
/* X = posten i posbuf, skip = soejlen i udsnittet + 1 */
cell:
    lda posbuf+2,x
    bne 1f
    ldy posbuf+3,x           /* loeber af sig selv */
    lda cnt,y
    sta frm
    jmp 2f
1:  jsr frame
    bcs 2f
    rts
2:  ldx pos
    sec                      /* diff = posten - udsnittet */
    lda posbuf+4,x
    sbc view_at
    sta diff
    lda posbuf+5,x
    sbc view_at+1
    sta diff+1
    lda frm
    asl
    clc
    adc posbuf+8,x
    tay
    lda posbuf+9,x
    adc #0
    php
    sei
    sty 0xDF04
    sta 0xDF05
    lda ahead+9
    sta 0xDF06
    cto two
    lda #2
    jsr dma
    lda #16                  /* hele cellen, eller en halvdel ved kanten */
    ldx #0
    ldy skip
    beq right
    cpy #40
    bne 3f
    lda #8
    bne 3f
right:                       /* soejle -1: hoejre halvdel i soejle 0 */
    inc diff
    bne 4f
    inc diff+1
4:  lda #8
    tax
3:  sta len
    stx skip
    lda diff+1               /* bitmap: side + diff * 8 */
    sta dest+1
    lda diff
    asl
    rol dest+1
    asl
    rol dest+1
    asl
    rol dest+1
    sta 0xDF02
    lda dest+1
    clc
    adc bmpage
    sta 0xDF03
    clc
    lda two
    adc skip
    sta 0xDF04
    lda two+1
    adc #0
    sta 0xDF05
    lda ahead+5
    sta 0xDF06
    lda len
    jsr dma
    lda diff                 /* skaerm-RAM: side + diff */
    sta 0xDF02
    lda diff+1
    clc
    adc scpage
    sta 0xDF03
    lda len
    cmp #16                  /* hele cellen: REU-adressen staar rigtigt */
    beq 5f
    lda skip                 /* 0 eller 8 -> 16 eller 17 */
    lsr
    lsr
    lsr
    adc #16
    adc two
    sta 0xDF04
    lda two+1
    adc #0
    sta 0xDF05
    lda ahead+5
    sta 0xDF06
    lda #1
    bne 6f
5:  lda #2
6:  jsr dma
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
    /* REU: R_SPRITES + blok * 64 */
    lda bidx+1
    sta dest
    lda bidx
    sta reu_addr+1
    lda #0
    lsr dest
    ror reu_addr+1
    ror
    lsr dest
    ror reu_addr+1
    ror
    sta reu_addr
    clc
    lda reu_addr+1
    adc #>R_SPRITES
    sta reu_addr+1
    lda dest
    adc #(R_SPRITES >> 16)
    sta reu_addr+2
    want bob_frame, 64
    jsr get
    jmp bob_draw

/* Figurerne tegnes direkte i multicolour-bitmappen, saa der kan vaere saa
 * mange paa en linje, det skal vaere (hardwaren har kun otte sprites).
 *
 * Et billede er 24 x 21 punkter i sprite-format (21 raekker a 3 byte, fire
 * punkter pr. byte, 00 = klart). Foerste gang det skal bruges med en given
 * forskydning (0-3 punkter i en byte), regnes det om til en liste af de byte,
 * der ikke er tomme, med maske, og listen gemmes i REU'en; naeste gang er det
 * en DMA og 23 cyklusser pr. byte. En gaaende figur er ca. 12 byte.
 *
 * REU $600000 + (billede * 4 + forskydning) * 256: to lister a 128 byte (den
 * anden, naar der er over 19 byte). Taette billeder (gyngeled) har to til i en side for
 * sig fra $7C0000 (hoejst 254 pr. bane, bob_extra); over 76 byte gemmes de ikke. En figur
 * med en blivende evne har haar og dragt byttet (dye); dens lister ligger for sig paa
 * $800000, men deler siderne fra $7C0000:
 *   +0  bob_gen (banens nummer; start.c lists), naar listen gaelder, ellers andet.
 *       Oevebanernes figurer (FAR og frem) deler pladserne med de andre: dér er det
 *       bob_gen + 1 eller + 2 (tag). I det samlede billede deler alle 7 banker (few)
 *   +1  laengden af koden i bob_run, der tegner den: 13 pr. byte
 *   +2  28 byte: det samme for de linjer, der er over linje 1, 2 ... 28
 *   +30 naeste liste: 0 ingen, 1 sidens anden halvdel, ellers siden i $7C0000
 *   +31 {plads (linje + 8 * soejle), maske, punkter}, hoejst 19
 *
 * bob_put tegner billede bob_ix (fra R_SPRITES, som ogsaa naar effekternes)
 * med oeverste venstre hjoerne i punkt (bob_x, bob_y): x fra vinduets venstre
 * kant (-12..159), y er linjer (-20..159), begge som byte. Alt udenfor de
 * oeverste 160 linjer og 40 celler klippes. bob_page er bitmappens side.
 * Raekker, der tegnes i, maerkes i bob_rows, saa view_render kun henter
 * baggrunden der igen.
 *
 * Bitmapperne ligger under BASIC og KERNAL: $01 = $35 (view_render saetter
 * det). Afbrydelser er til, og de maa derfor ikke bruge REU'en. */

.include "layout.inc"

.equ R_SPRITES, 0x5c400
.equ R_ANIMS, 0x5c000
.equ REU_XREC, 0x54000      /* som i tribe.inc */
.equ REU_LISTS, 0x600000
.equ REU_DYED, 0x800000
.equ REU_EXTRA, 0x7c0000    /* (bob_more; start.c) billede 1792 og frem: saa mange er der ikke */
/* billede >> 6: saa mange pladser er der, og her begynder oevebanernes (REU $C0000,
 * c64-gfx.rs PRACTICE_SPRITES) */
.equ BANKS, 28
.equ FAR, 99
.equ DYED, BANKS + 51
.equ FEW, 7
.equ MAXN, 19               /* 13 * 19 = 247: pladserne i koden er een byte */
.equ MORE, 30
.equ LIST, 31               /* den foerste byte i listen */
.equ LISTLEN, LIST + 3 * MAXN
.equ ROWS, 20

.section ".zp.bss", "aw", @nobits
dst:    .space 2            /* raekkens foerste linje minus figurens linje */
lp:     .space 2            /* lemmingen */
cur:    .space 1
krow:   .space 1            /* tegnraekken + 3 */
xx:     .space 1            /* 0-159 */
yy:     .space 1            /* linjen + 24 */
ix:     .space 2            /* billedet; hi bliver til ix >> 6 */
tmp:    .space 1

.section ".text.bob", "ax", @progbits
/* REU'ens registre til listerne; de staar der stadig efter en overfoersel ($B1) */
regs:
    lda #<ebuf
    sta 0xDF02
    lda #>ebuf
    sta 0xDF03
    lda #LISTLEN
    sta 0xDF07
    lda #0
    sta 0xDF08
    sta 0xDF0A
    sta 0xDF04
    rts

/* for fx.c og asm/anim.s */
.globl bob_put
bob_put:
    jsr regs
    lda #(REU_LISTS >> 16)
    sta lists
    clc
    lda bob_y
    adc #24
    sta yy
    lda bob_ix
    sta ix
    lda bob_ix+1
    sta ix+1
    lda bob_x
    sta xx
put:                        /* A = xx */
    and #3
    sta tmp
    lda ix
    asl
    rol ix+1
    asl
    rol ix+1
    ora tmp
    sta 0xDF05
    sta mid
    lda ix+1
    ldy bob_gen
    cmp #BANKS
    bcs far
near:
    ldx bob_few
    bne few
    ora lists
got:
    sty tag
    sta bank
    sta 0xDF06
    lda xx
    cmp #148                /* 37 celler: der er plads til fire */
    bcc 1f
    jmp at_edge
1:
    lda #0xB1
    sta 0xDF01
    lda ebuf
    cmp tag
    bne miss
    lda ebuf+MORE
    beq blit                /* det almindelige */
2:  jsr blit
    jsr next_list
    bne 2b
    jmp blit
miss:
    jmp build
far:
    sbc #FAR
    iny
    cmp #BANKS
    bcc near
    sbc #BANKS
    iny
    bne near                /* altid */
/* Det samlede billede (samlet/) har kun plads til FEW banker: baade de almindelige,
 * oevebanernes (BANKS og frem) og de byttede (DYED og frem) deler dem */
few:
    lda ix+1
    ldy bob_gen
    cmp #FAR
    bcc 1f
    sbc #(FAR - BANKS)
1:  bit lists
    bpl 2f
    clc
    adc #DYED
2:  sec
3:  cmp #FEW
    bcc 4f
    sbc #FEW
    iny
    bne 3b                  /* altid */
4:  adc bob_few
    bne got                 /* altid */
/* ebuf = den naeste liste (ebuf+MORE er ikke 0). Z: den er den sidste */
next_list:
    lda ebuf+MORE
    cmp #1
    beq 1f
    sta 0xDF05
    lda bob_more
    sta 0xDF06
    lda #0
    beq 2f
1:  lda #0x80
2:  sta 0xDF04
    lda #0xB1
    sta 0xDF01
    lda #0
    sta 0xDF04
    lda ebuf+MORE
    rts

/* ebuf tegnes i (xx, yy). dst peger, saa en bytes plads altid er linje + 8 *
 * soejle: en tegnraekke laengere nede er 320 - 8 byte laengere fremme. */
blit:
    lda yy
    lsr
    lsr
    lsr
    sta krow
    tay
    lda yy
    and #7
    sta tmp
    eor #7                  /* de foerste linjer: 8 - (y & 7) */
    tax
    lda xx
    and #0xfc
    asl
    ora tmp
    bcs 1f
    adc row_lo,y
    sta dst
    lda row_hi,y
    adc bob_page
    sta dst+1
    jmp 2f
1:  clc
    adc row_lo,y
    sta dst
    lda row_hi,y
    adc bob_page
    sta dst+1
    inc dst+1
2:  ldy #0
seg:
    sty cur
    lda ebuf+2,x            /* koden for denne tegnraekke slutter her */
    cmp cur
    beq skip
    ldy krow
    cpy #3
    bcc above
    cpy #(ROWS + 3)
    bcs out
mark:
    sta bob_rows-3,y        /* ikke 0 */
    tay
    lda #0x60               /* rts */
    sta bob_run,y
    lda cur
    sta go+1
    sty cur
go: jsr bob_run
    lda #0xac               /* ldy abs */
    ldy cur
    sta bob_run,y
    tya
skip:
    cmp ebuf+1
    beq out
    tay
    inc krow
    clc
    lda dst
    adc #<(320 - 8)
    sta dst
    lda dst+1
    adc #>(320 - 8)
    sta dst+1
    clc
    txa
    adc #8
    tax
    jmp seg                 /* den sidste er altid hele listen */
above:
    sta cur
    jmp skip
out:
    rts

/* ved kanten: soejlerne udenfor tages ud af listen, foer den tegnes. Er den der ikke,
 * laves den foerst uden at tegne; kan den ikke gemmes, tegnes den, mens den laves. */
at_edge:
    lda #0xB1
    sta 0xDF01
    lda ebuf
    cmp tag
    beq 2f
    ldx #1
1:  stx side
    jsr build
    ldx side
    lda #0
    sta side
    dex
    bne out
    lda #0xB1
    sta 0xDF01
    lda ebuf
    cmp tag
    beq 2f
    ldx #2
    bne 1b
2:  lda xx
    cmp #160
    bcs 3f
    lsr                     /* 37-39: soejlerne foer celle 40 */
    lsr
    eor #0xff
    sec
    adc #40
    asl
    asl
    asl
    tax
    lda #0
    tay
    beq 4f
3:  sec                     /* -12..-1: soejlerne fra celle 0 */
    ror
    sec
    ror
    asl
    asl
    asl
    tay
    eor #0xff
    clc
    adc #1
    pha
    lda xx
    and #3
    sta xx
    pla
    ldx #32
4:  sta col_min
    stx col_max
    sty col_add
5:  jsr clip
    lda ebuf+MORE
    bne 6f
    rts
6:  jsr next_list
    jmp 5b
clip:
    ldy #0                  /* Y: hvor der skrives */
    sty ln
    sty src                 /* hvor der laeses */
    sty o0                  /* laengden af koden, laest og skrevet */
    sty o1
1:  ldx ln
    lda ebuf+2,x
    sta o2
2:  lda o0
    cmp o2
    beq 4f
    adc #13                 /* C = 0 */
    sta o0
    ldx src
    lda ebuf+LIST,x
    sec
    sbc ln                  /* 8 * soejle */
    cmp col_min
    bcc 3f
    cmp col_max
    bcs 3f
    lda ebuf+LIST,x
    adc col_add             /* C = 0 */
    sta ebuf+LIST,y
    lda ebuf+LIST+1,x
    sta ebuf+LIST+1,y
    lda ebuf+LIST+2,x
    sta ebuf+LIST+2,y
    iny
    iny
    iny
    clc
    lda o1
    adc #13
    sta o1
3:  inx
    inx
    inx
    stx src
    bne 2b                  /* altid */
4:  ldx ln
    lda o1
    sta ebuf+2,x
    inx
    stx ln
    cpx #28
    bne 1b
    sta ebuf+1
    jmp blit
/* Figurer med en blivende evne (pc level_view.rs lemming): koderne 01 og 10 bytter plads */
dye:
    ldx #62
1:  lda bob_frame,x
    beq 2f
    tay
    and #0x55
    asl
    sta tmp
    tya
    lsr
    and #0x55
    ora tmp
    sta bob_frame,x
2:  dex
    bpl 1b
    rts

/* ---------- et billede regnes om (og tegnes) ---------- */
/* X = pladsen i listen, ln = linjen */
build:
    lda #<bob_frame         /* billedet: R_SPRITES + ix * 64 */
    sta 0xDF02
    lda #>bob_frame
    sta 0xDF03
    lda #64
    sta 0xDF07
    lda ix+1                /* ix >> 6 */
    lsr
    lsr
    lsr
    lsr
    sta tmp
    lda ix
    lsr
    ror srclo
    lsr
    ror srclo
    and #0x0f
    sta mask
    lda ix+1
    asl
    asl
    asl
    asl
    ora mask
    clc
    adc #>R_SPRITES
    sta 0xDF05
    lda tmp
    adc #(R_SPRITES >> 16)
    sta 0xDF06
    lda srclo
    and #0xc0
    sta 0xDF04
    lda #0x91
    sta 0xDF01
    lda lists
    bpl 1f
    jsr dye
1:  jsr regs                /* listens plads igen */
    jsr slot

    lda #0
    sta part
    sta ln
    sta src
    ldx #3                  /* soejlernes pladser */
1:  lda col8,x
    sta colb,x
    dex
    bpl 1b
    lda xx
    and #3
    sta shift
    ldx side
    cpx #2
    bcc 5f
    /* ved kanten: soejler udenfor er $80, og listen gemmes ikke */
    lda #4
    sta part
    lda xx
    cmp #160
    bcs 3f
    lsr
    lsr
    sta tmp                 /* 37-39 */
    ldx #3
2:  txa
    clc
    adc tmp
    cmp #40
    bcc 21f
    lda #0x80
    sta colb,x
21: dex
    bpl 2b
    bmi 5f
3:  sec                     /* -12..-1: soejlerne regnes fra den foerste celle */
    ror
    sec
    ror                     /* -3..-1 */
    asl
    asl
    asl
    sta tmp
    ldx #3
4:  lda colb,x
    clc
    adc tmp                 /* under 0: bit 7 */
    sta colb,x
    dex
    bpl 4b
    lda shift
    sta xx
5:  jsr fresh
line:
    ldy src
    lda bob_frame+2,y
    sta o2
    lda bob_frame+1,y
    sta o1
    lda bob_frame,y
    sta o0
    ora o1
    ora o2
    beq empty
    lda #0
    sta o3
    ldy shift
    beq 2f
1:  .rept 2
    lsr o0
    ror o1
    ror o2
    ror o3
    .endr
    dey
    bne 1b
2:  ldy #0
byte:
    lda o0,y
    beq 3f
    lda colb,y
    bmi 3f
    cpx #(3 * MAXN)
    bne 1f
    lda #1
    jsr flush
    ldy col
1:  sty col
    clc
    lda colb,y
    adc ln
    sta ebuf+LIST,x
    lda o0,y
    sta ebuf+LIST+2,x
    lsr                     /* 11, hvor punktet er klart */
    ora o0,y
    and #0x55
    sta mask
    asl
    ora mask
    eor #0xff
    sta ebuf+LIST+1,x
    inx
    inx
    inx
    clc
    lda ebuf+1
    adc #13
    sta ebuf+1
3:  iny
    cpy #4
    bne byte
empty:
    ldy ln
    lda ebuf+1
    sta ebuf+2,y
    inc ln
    clc
    lda src
    adc #3
    sta src
    cmp #63
    beq 1f
    jmp line
1:  lda #0                  /* den sidste liste */
/* A = der er mere: listen goeres faerdig, gemmes og tegnes */
flush:
    sty col
    sta ebuf+MORE
    lda ebuf+1
    ldy ln
1:  sta ebuf+2,y
    iny
    cpy #28
    bne 1b
    ldx part                /* 0-3; 4: gemmes ikke */
    cpx #4
    bcs 4f
    lda ebuf+MORE
    beq 2f
    cpx #1
    bcc 2f
    beq 1f
    cpx #3
    bne 2f
    dec bob_extra           /* fem: gemmes slet ikke */
    jmp 12f
1:  lda bob_extra           /* C = 1 */
    beq 12f                 /* ikke flere sider */
    sta ebuf+MORE
    inc bob_extra
    bcs 2f
12: lda #4
    sta part
    bne 4f
2:  lda place,x
    sta 0xDF04
    lda #0                  /* den foerste gaelder foerst, naar de andre er der */
    ldy ebuf+MORE
    bne 21f
    lda tag
21: sta ebuf
    lda #0xB0
    sta 0xDF01
    tya
    bne 3f
    txa
    beq 4f
    jsr slot                /* kun maerket (og +1 ... bliver) */
    lda #1
    sta 0xDF07
    lda #0xB0
    sta 0xDF01
    lda #LISTLEN
    sta 0xDF07
    bne 4f
3:  cpx #1                  /* de naeste i den nye side */
    bne 31f
    sty 0xDF05
    lda bob_more
    sta 0xDF06
31: lda #0
    sta 0xDF04
    inc part
4:  lda side
    cmp #1
    beq fresh               /* ikke tegne */
    jsr blit
/* en ny liste: intet over linje ln */
fresh:
    ldx #0
    stx ebuf+1
    ldy ln
    lda #0
1:  dey
    bmi 2f
    sta ebuf+2,y
    bpl 1b
2:  rts

/* listens plads i REU'ens registre */
slot:
    lda mid
    sta 0xDF05
    lda bank
    sta 0xDF06
    lda #0
    sta 0xDF04
    rts

.section ".rodata.bob", "a", @progbits
.globl bob_rowlo, bob_rowhi
.equ bob_rowlo, row_lo + 3      /* raekke 0-19 */
.equ bob_rowhi, row_hi + 3
col8:   .byte 0, 8, 16, 24
place:  .byte 0, 0x80, 0, 0x80
/* tegnraekkerne -3 til 19 */
row_lo:
    .set n, -3
    .rept ROWS + 3
    .byte <(n * 320)
    .set n, n + 1
    .endr
row_hi:
    .set n, -3
    .rept ROWS + 3
    .byte >(n * 320)
    .set n, n + 1
    .endr
/* figurer med en effekt eller et skud paa vej (fx.c), en bit pr. tilstand:
 * 04 05 0c 0f 10 17 18 1a 1b 1e 20 21 24 26 28 2b 2d 5d 87 */
.globl bob_special, bob_bit
bob_special:
special: .byte 0x30, 0x90, 0x81, 0x4d, 0x53, 0x29, 0, 0, 0, 0, 0, 0x20, 0, 0, 0, 0, 0x80, 0
bob_bit:
bit:    .byte 1, 2, 4, 8, 16, 32, 64, 128

/* fx_want = 1, hvis en figur har en effekt i dette billede (view.c, foer fx_draw) */
.section ".text.kern", "ax", @progbits
.globl bob_effects
bob_effects:
    lda #<lems
    sta lp
    lda #>lems
    sta lp+1
    ldx #0
    lda core_state+8
    beq 9f
1:  ldy #13
    lda (lp),y
    bne 2f                  /* vaek */
    lda fuses,x
    bne 8f
    ldy #6
    lda (lp),y
    bne 4f
2:  lda lp
    clc
    adc #16
    sta lp
    bcc 3f
    inc lp+1
3:  inx
    cpx core_state+8
    bne 1b
    lda #0
    beq 9f
4:  stx number
    pha
    and #7
    tax
    pla
    lsr
    lsr
    lsr
    tay
    lda special,y
    and bit,x
    bne 8f
    ldx number
    bpl 2b                  /* altid */
8:  lda #1
9:  sta fx_want
    rts

/* ---------- lemmingerne ---------- */
/* De arbejdende til sidst, saa de ses oven i flokken. */
.section ".text.kern", "ax", @progbits
.globl bob_lems
bob_lems:
    jsr regs
    /* left = view_cam_x * 8 - 10, top = view_cam_y * 8 - 6 */
    ldx #2
1:  lda view_cam_x+1,x
    sta left+1,x
    lda view_cam_x,x
    .rept 3
    asl
    rol left+1,x
    .endr
    sec
    sbc edge,x
    sta left,x
    bcs 2f
    dec left+1,x
2:  dex
    dex
    bpl 1b
    lda #0xff
    sta anim_state
    lda #0
    sta pass
passes:
    lda #<lems
    sta lp
    lda #>lems
    sta lp+1
    lda #0
    sta number
    lda core_state+8
    sta todo
    beq passed
each:
    ldy #13
    lda (lp),y
    bne next
    ldy #6
    lda (lp),y
    beq walker
    ldx pass
    bne some
next:
    inc number
    clc
    lda lp
    adc #16
    sta lp
    bcc 1f
    inc lp+1
1:  dec todo
    bne each
passed:
    lda pass
    bne 9f
    inc pass
    bne passes
9:  rts
walker:
    ldx pass
    bne next
some:
    sta kind
    ldy #2
    lda (lp),y
    sec
    sbc top
    sta yy
    iny
    lda (lp),y
    sbc top+1
    sta yhi
    ldy #0
    lda (lp),y
    sec
    sbc left
    sta xx
    iny
    lda (lp),y
    sbc left+1
    sta xhi
    lda kind
    beq 2f
    lda tribe
    beq 2f
    lda yhi                 /* naer billedet? */
    clc
    adc #1
    cmp #3
    bcs next
    lda xhi
    adc #1
    cmp #3
    bcs next
    jsr figure
    bcs gone
2:  lda yhi                 /* i billedet? */
    bne gone
    lda yy
    sec
    sbc #4
    cmp #180
    bcs gone
    lda xhi
    lsr                     /* 0 eller 1 */
    bne gone
    lda xx
    bcc 3f
    cmp #86
    bcs gone
    sec
    bcs 3f
gone:
    jmp next
3:  ror
    sec
    sbc #11
    sta xx
    ldx kind
    cpx anim_state
    beq 4f
    jsr new_state
    bcs away
4:  lda anims+2
    beq away
    ldy #5
    lda (lp),y              /* retningen */
    asl
    txa                     /* tilstanden */
    bne worker
    ldy #0
    lda (lp),y              /* gangen foelger stedet */
    tay
    dey
    dey
    tya
    and #15
    bcc 5f
    ora #16
    bcs 5f
worker:
    ldy #8
    lda (lp),y
    bcc 6f
    cmp anims+3             /* bueskytten og rebkasteren: kun udpakningen findes mod venstre */
    bcs 6f
    cpx #0x2d
    bne 7f
    ldy xr
    bne 6f
7:  clc
    adc anims+3
6:  cmp anims+2
    bcc 5f
    lda anims+2             /* det sidste billede */
    sbc #1
5:  clc
    adc anims
    sta ix
    lda anims+1
    adc #0
    sta ix+1
    ldx #(REU_LISTS >> 16)
    ldy #14
    lda (lp),y              /* blivende evner */
    beq 6f
    ldx #(REU_DYED >> 16)
6:  stx lists
    lda xx
    jsr put
away:
    jmp next

/* Stammernes figurer, der goer noget: X_HOTX og X_HOTY (lib/ og skills/ flytter dem
 * undervejs) laegges til stedet; billedet ligger i vinduet (4, 2), i Classic som med
 * (-8, -16). xr bliver staaende. C: skjult i en teleporter e.l. (pc: stat::HIDDEN) */
figure:
    lda #<xr
    sta 0xDF02
    lda #>xr
    sta 0xDF03
    lda #13
    sta 0xDF07
    lda number              /* REU_XREC + number * 16 */
    asl
    asl
    asl
    asl
    sta 0xDF04
    lda number
    lsr
    lsr
    lsr
    lsr
    clc
    adc #>REU_XREC
    sta 0xDF05
    lda #(REU_XREC >> 16)
    sta 0xDF06
    lda #0x91
    sta 0xDF01
    jsr regs
    lda xr+12
    and #4
    cmp #1
    bcs 9f
    ldx #0
    lda xr+10
    adc #8
    bpl 1f
    dex
1:  clc
    adc xx
    sta xx
    txa
    adc xhi
    sta xhi
    ldx #0
    clc
    lda xr+11
    adc #16
    bpl 2f
    dex
2:  clc
    adc yy
    sta yy
    txa
    adc yhi
    sta yhi
    clc
9:  rts

/* X = en anden tilstand end den forrige: billedtabellens post. C: intet at tegne. */
new_state:
    stx anim_state
    cpx #0x18
    bne 1f
    lda tribe
    bne 1f
    lda #0xff               /* Classic: fra en eksplosion kun stumperne (fx.c) */
    sta anim_state
    ldy #8
    lda (lp),y
    cmp #0x10
    bcs 9f
1:  lda #<anims
    sta 0xDF02
    lda #>anims
    sta 0xDF03
    lda #4
    sta 0xDF07
    lda #(R_ANIMS >> 16)
    sta 0xDF06
    lda #>(R_ANIMS >> 2)
    sta tmp
    txa
    asl
    rol tmp
    asl
    rol tmp
    sta 0xDF04
    lda tmp
    sta 0xDF05
    lda #0x91
    sta 0xDF01
    jsr regs
    clc
    rts
9:  sec
    rts

.section ".rodata.bob", "a", @progbits
edge:   .byte 10, 0, 6

/* Den naeste figur efter nummer near_i (posten near_l) med x i near_x + 0-9 og y i
 * near_y + 0-11 (pick.c). A = 0: ikke flere. */
.section ".text.bob", "ax", @progbits
.globl bob_near, near_i, near_l, near_x, near_y
bob_near:
    lda near_l
    sta lp
    lda near_l+1
    sta lp+1
    ldx near_i
1:  inx
    cpx core_state+8
    bcs 8f
    lda lp
    adc #16                 /* C = 0 */
    sta lp
    bcc 2f
    inc lp+1
2:  ldy #0
    lda (lp),y
    sec
    sbc near_x
    cmp #10
    bcs 1b
    lda (lp),y
    cmp near_x
    iny
    lda (lp),y
    sbc near_x+1
    bne 1b
    iny
    lda (lp),y
    sec
    sbc near_y
    cmp #12
    bcs 1b
    lda (lp),y
    cmp near_y
    iny
    lda (lp),y
    sbc near_y+1
    bne 1b
    ldy #13                 /* ude? */
    lda (lp),y
    bne 1b
    stx near_i
    lda lp
    sta near_l
    lda lp+1
    sta near_l+1
    lda #1
    rts
8:  lda #0
    rts

/* ---------- raekker af banens billede ---------- */
/* Raekkerne maerket i bob_rows + A hentes: fra REU $30000 + rows_from, rows_stride
 * laengere fremme pr. raekke, til rows_to, rows_step pr. raekke; rows_len byte. */
.section ".text.kern", "ax", @progbits
.globl bob_fetch
bob_fetch:
    tax
    lda rows_len
    sta 0xDF07
    lda rows_len+1
    sta 0xDF08
    lda #3
    sta 0xDF06
    lda #0
    sta 0xDF0A
    ldy #ROWS
1:  lda bob_rows,x
    beq 2f
    lda rows_to
    sta 0xDF02
    lda rows_to+1
    sta 0xDF03
    lda rows_from
    sta 0xDF04
    lda rows_from+1
    sta 0xDF05
    lda #0xB1
    sta 0xDF01
2:  clc
    lda rows_to
    adc rows_len
    sta rows_to
    lda rows_to+1
    adc rows_len+1
    sta rows_to+1
    clc
    lda rows_from
    adc rows_stride
    sta rows_from
    lda rows_from+1
    adc rows_stride+1
    sta rows_from+1
    inx
    dey
    bne 1b
    rts
/* A = 0 eller ROWS: det skjulte billedes maerker, som figurerne saetter */
.globl bob_target
bob_target:
    sta bob_half
    clc
    adc #<(bob_rows-3)
    sta mark+1
    lda #0
    adc #>(bob_rows-3)
    sta mark+2
    rts

/* ---------- banestart ---------- */
/* Koden, der tegner: 19 gange ldy plads; lda (dst),y; and maske; ora punkter;
 * sta (dst),y. blit hopper ind og saetter et rts, hvor tegnraekken slutter. */
.section ".text.start.bob", "ax", @progbits
.globl bob_init
bob_init:
    lda #2
    sta bob_extra
    ldx #0
    lda #<(ebuf+LIST)
    sta tmp
    lda #>(ebuf+LIST)
    sta cur
1:  ldy #0
2:  lda model,y
    bne 3f
    lda tmp                 /* 0: adressen paa listens naeste byte */
    sta bob_run,x
    inx
    lda cur
    inc tmp
    bne 3f
    inc cur
3:  sta bob_run,x
    inx
    iny
    cpy #10
    bne 2b
    cpx #(13 * MAXN)
    bne 1b
    rts
.section ".rodata.start.bob", "a", @progbits
model:  .byte 0xac, 0, 0xb1, dst, 0x2d, 0, 0x0d, 0, 0x91, dst

/* 64 byte under BASIC, efter bitmap A og rammens sprites (link.ld) */
.section ".bss.bobuf", "aw", @nobits
bob_frame:  .space 64

.section ".bss.bob", "aw", @nobits
ebuf:       .space LISTLEN
/* saettes ved banens foerste billede (view.c) */
bob_rows:   .space 2 * ROWS     /* pr. skaerm (A, B): tegnraekker, der skal hentes igen */

.globl bob_frame, bob_x, bob_y, bob_page, bob_ix, bob_gen, bob_rows, fx_want
.globl bob_few, bob_more, bob_half, rows_to, rows_from, rows_stride, rows_len
bob_x:      .space 1
bob_y:      .space 1
bob_ix:     .space 2
bob_page:   .space 1
bob_gen:    .space 1
bob_few:    .space 1            /* 0, eller den foerste af de FEW banker */
bob_more:   .space 1            /* banken med de naeste lister (REU_EXTRA) */
bob_extra:  .space 1            /* den naeste ledige side i REU_EXTRA; 0: ikke flere */
bob_half:   .space 1            /* 0 eller 20: det skjulte billedes maerker i bob_rows */
fx_want:    .space 1            /* en figur har en effekt */
rows_to:    .space 2
rows_from:  .space 2
rows_stride: .space 2
rows_len:   .space 2
near_l:     .space 2
near_x:     .space 2
near_y:     .space 2
near_i:     .space 1
xr:         .space 13           /* figurens xrec */
xhi:        .space 1
yhi:        .space 1
tag:        .space 1            /* maerket, denne liste skal have */
bank:       .space 1            /* og dens bank */
left:       .space 2
top:        .space 2
pass:       .space 1
number:     .space 1
todo:       .space 1
kind:       .space 1
anims:      .space 4            /* {foerste billede (ord), antal, foerste mod venstre} */
anim_state: .space 1
o0:         .space 1
o1:         .space 1
o2:         .space 1
o3:         .space 1
colb:       .space 4
mask:       .space 1
srclo:      .space 1
mid:        .space 1
lists:      .space 1            /* listernes bank: REU_LISTS eller REU_DYED */
part:       .space 1
side:       .space 1            /* 1: lav listen uden at tegne, 2: tegn den klippet, 0 ellers */
col_min:    .space 1
col_max:    .space 1
col_add:    .space 1
ln:         .space 1
src:        .space 1
shift:      .space 1
col:        .space 1

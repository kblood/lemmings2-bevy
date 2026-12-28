/* Kode, der hentes fra REU'en under spillet (STAMMER.md, "Kodestykker").
 * ovl.py tager filen med paa baner, hvor alt ikke kan vaere i RAM paa en gang:
 * nogle filers kode deles da om et vindue, og kald udefra gaar gennem
 *
 *     jsr seg_call
 *     .byte stykke
 *     .word rutine            (adressen i vinduet)
 *
 * seg_call henter stykket og kalder rutinen. Kom kaldet, mens kode i vinduet
 * var i gang (depth > 0), hentes det foerige stykke igen bagefter: en kalder
 * laengere oppe kan ligge dér. Ellers bliver stykket liggende, saa naeste kald
 * til samme stykke ikke koster noget. A, X, Y og flagene gaar
 * uaendret begge veje. ovl.py laver tabellen seg_window, seg_count og seg_len.
 * Filen maa aldrig selv ligge i vinduet. */
.include "layout.inc"
.include "tribe.inc"

.equ NONE, 0xff

.section ".data.seg", "aw", @progbits
seg_now: .byte NONE          /* stykket i vinduet */
sa: .byte 0
sx: .byte 0
sy: .byte 0
sp_: .byte 0
depth: .byte 0               /* kald i vinduet, der ikke er vendt tilbage */

.section ".text", "ax", @progbits
.globl seg_call
seg_call:
    sta sa
    stx sx
    sty sy
    php
    pla
    sta sp_
    pla                      /* adressen paa jsr'ens sidste byte */
    sta peek+1
    pla
    sta peek+2
    ldy #2
    jsr peek
    sta go+1
    iny
    jsr peek
    sta go+2
    lda #NONE
    ldy depth
    beq 1f
    lda seg_now
1:  pha
    inc depth
    ldy #1
    jsr peek
    cmp seg_now
    beq 1f
    jsr seg_load
1:  lda #>(back-1)
    pha
    lda #<(back-1)
    pha
    lda sp_
    pha
    lda sa
    ldx sx
    ldy sy
    plp
go: jmp 0xffff
back:
    sta sa
    php
    pla
    sta sp_
    dec depth
    pla                      /* stykket foer kaldet */
    cmp #NONE
    beq 2f
    cmp seg_now
    beq 2f
    stx sx
    sty sy
    jsr seg_load
    ldx sx
    ldy sy
2:  lda sp_
    pha
    lda sa
    plp
    rts

peek:
    lda 0xffff,y
    rts

/* A = stykket */
seg_load:
    sta seg_now
    php
    sei
    asl
    tax
    lda seg_len,x
    sta 0xdf07
    lda seg_len+1,x
    sta 0xdf08
    lda seg_window
    sta 0xdf02
    lda seg_window+1
    sta 0xdf03
    lda #0
    sta 0xdf04
    sta 0xdf0a
    lda seg_now              /* REU_SEG + stykke * $1000 */
    asl
    asl
    asl
    asl
    clc
    adc #>(REU_SEG & 0xffff)
    sta 0xdf05
    lda #(REU_SEG >> 16)
    sta 0xdf06
    lda #0x91
    sta 0xdf01
    nop
    nop
    plp
    rts

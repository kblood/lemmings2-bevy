/* Lemmingerne tegnes direkte i multicolour-bitmappen, saa der kan vaere saa
 * mange paa en linje, det skal vaere (hardwaren har kun otte sprites).
 *
 * bob_draw laegger billedet i bob_frame (sprite-format: 21 raekker a 3 byte,
 * fire punkter pr. byte, 00 = klart) ind i bitmappen paa side bob_page med
 * oeverste venstre hjoerne i punkt (bob_x, bob_y). bob_x er punkter fra
 * vinduets venstre kant (-12..159), bob_y er linjer, som byte (negative er
 * 236..255). Alt udenfor de oeverste 160 linjer og 40 celler klippes.
 *
 * Bitmappen ligger under BASIC eller KERNAL og tabellerne under I/O
 * ($D000-$DFFF), saa $01 = $34 imens. */

.section ".zp.bss", "aw", @nobits
ptr:    .space 2
base:   .space 2
row:    .space 1
src:    .space 1
o0:     .space 1
o1:     .space 1
o2:     .space 1
o3:     .space 1
tmp:    .space 1

/* \n: kolonne 0-3, \o: de fire punkter */
.macro put n, o
    lda \o
    and m\n
    beq 9f
    sta tmp
    tax
    ldy #(\n * 8)
    lda (ptr),y
    and bob_keep,x
    ora tmp
    sta (ptr),y
9:
.endm

/* i programmet, for effekterne (fx.c) ligger paa kernens plads, naar de kalder den */
.section ".text.bob", "ax", @progbits
.globl bob_draw
bob_draw:
    php
    sei
    lda $01
    sta save
    lda #$34            /* tabellerne ligger under I/O */
    sta $01

    /* tabellerne for forskydningen 0-3 */
    lda bob_x
    and #3
    tax
    clc
    adc #>bob_shr
    sta shr0+2
    sta shr1+2
    sta shr2+2
    txa
    clc
    adc #>bob_shl
    sta shl0+2
    sta shl1+2
    sta shl2+2

    /* foerste celle: bob_x / 4 med fortegn, og base = celle * 8 */
    lda bob_x
    cmp #$80
    ror
    cmp #$80
    ror
    sta tmp             /* celle */
    ldx #0
    .irp n, 0,1,2,3
    lda tmp
    clc
    adc #\n
    cmp #40
    lda #0
    bcs 8f
    lda #$ff
8:  sta m\n
    .endr
    lda tmp
    bpl 1f
    ldx #$ff
1:  stx base+1
    asl
    rol base+1
    asl
    rol base+1
    asl
    rol base+1
    sta base

    lda bob_y
    sta row
    ldx #0
line:
    lda bob_frame,x
    ora bob_frame+1,x
    ora bob_frame+2,x
    bne 2f
    jmp next
2:  lda row
    cmp #160
    bcc 3f
    jmp next
3:  tay
    lda bob_rowlo,y
    clc
    adc base
    sta ptr
    lda bob_rowhi,y
    adc base+1
    clc
    adc bob_page
    sta ptr+1
    stx src

    ldy bob_frame,x
shr0:
    lda bob_shr,y
    sta o0
shl0:
    lda bob_shl,y
    sta o1
    ldy bob_frame+1,x
shr1:
    lda bob_shr,y
    ora o1
    sta o1
shl1:
    lda bob_shl,y
    sta o2
    ldy bob_frame+2,x
shr2:
    lda bob_shr,y
    ora o2
    sta o2
shl2:
    lda bob_shl,y
    sta o3

    put 0, o0
    put 1, o1
    put 2, o2
    put 3, o3
    ldx src
next:
    inc row
    inx
    inx
    inx
    cpx #63
    beq done
    jmp line
done:
    lda save
    sta $01
    plp
    rts

/* Figurer med en permanent evne har haar og dragt byttet om (pc level_view.rs lemming):
 * koderne 01 og 10 bytter plads i hele bob_frame. Oedelaegger A, X og Y. */
.globl bob_dye
bob_dye:
    ldx #62
1:  lda bob_frame,x
    beq 2f
    tay
    and #$55
    asl
    sta tmp
    tya
    lsr
    and #$55
    ora tmp
    sta bob_frame,x
2:  dex
    bpl 1b
    rts

/* tabellerne i RAM under I/O (link.ld), resten i programmet */
.section ".bss.bobtab", "aw", @nobits
.balign 256
.globl bob_shr, bob_shl, bob_keep, bob_rowlo, bob_rowhi, bob_frame, bob_x, bob_y, bob_page
bob_shr:    .space 4 * 256
bob_shl:    .space 4 * 256
bob_keep:   .space 256
bob_rowlo:  .space 160
bob_rowhi:  .space 160
.section ".bss.bob", "aw", @nobits
bob_frame:  .space 64
bob_x:      .space 1
bob_y:      .space 1
bob_page:   .space 1
m0:         .space 1
m1:         .space 1
m2:         .space 1
m3:         .space 1
save:       .space 1

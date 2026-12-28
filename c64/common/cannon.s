/* Kanoner og katapulter, der flyttes, mens musen holdes paa dem (objects.rs
 * touch_object): link-art 0 og 3 til venstre, 1 og 4 til hoejre; 3 og 4 har
 * to hjul. Hjulene (delene 1..) drejer et billede og tegnes igen (redraw.s),
 * de sidste dele (selve kanonen) rykker et punkt, til graensen i posten. */
/* kun: 0,1,3,4 */
/* needs: lib/click */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.input", "a", @progbits
    .word cannon_input

.section ".data", "aw", @progbits
kind: .byte 0
step: .byte 0
wheels: .byte 0
index: .byte 0
to: .byte 0
crec: .space 10, 0       /* antal, laengde, art, graense venstre og hoejre */
cpart: .space 8, 0

.section ".text", "ax", @progbits
cannon_input:
    jsr click_link
    bcc 9f
    cmp #5
    bcs 9f
    cmp #2
    bne 1f
9:  rts
1:  sta kind
    /* 0, 3: et punkt til venstre; 1, 4: til hoejre */
    ldx #0xff
    ldy #1
    cmp #0
    beq 2f
    cmp #3
    bne 3f
    ldy #2
    bne 2f
3:  ldx #1
    cmp #4
    bne 2f
    ldy #2
2:  stx step
    sty wheels
    lda click_obj
    sta reu_addr
    lda click_obj+1
    sta reu_addr+1
    lda #<crec
    sta reu_c64
    lda #>crec
    sta reu_c64+1
    ldx #10
    lda #0x91
    jsr cannon_dma
    /* slutdelen: den sidste */
    lda crec
    sec
    sbc #1
    jsr part_at
    lda #0x91
    jsr part_dma
    /* graensen: +6 (venstre) eller +8 (hoejre) */
    ldx #6
    lda step
    bmi 4f
    ldx #8
4:  lda crec,x
    cmp cpart
    bne 5f
    lda crec+1,x
    cmp cpart+1
    beq 9b
5:  /* hjulene: delene 1 til antal - 2 - hjul */
    lda crec
    sec
    sbc #1
    sbc wheels
    sta to
    lda #1
    sta index
6:  lda index
    cmp to
    bcs 7f
    jsr part_at
    lda #0x91
    jsr part_dma
    clc
    lda cpart+6
    adc step
    and #7
    sta cpart+6
    lda #0
    sta cpart+7
    lda cpart+5
    ora #0x08           /* tegnes igen */
    sta cpart+5
    lda #0x90
    jsr part_dma
    inc index
    bne 6b
7:  /* kanonen: de sidste dele rykker */
    lda crec
    sec
    sbc wheels
    sta index
8:  lda index
    cmp crec
    bcs 10f
    jsr part_at
    lda #0x91
    jsr part_dma
    ldx #0
    lda step
    bpl 11f
    dex
11: clc
    adc cpart
    sta cpart
    txa
    adc cpart+1
    sta cpart+1
    lda #0x90
    jsr part_dma
    inc index
    bne 8b
10: lda #1
    sta redraw_dirty
    rts

/* A = delens nummer: reu_addr = posten + $16 + 8 * A */
part_at:
    ldx #0
    stx reu_addr+1
    asl
    rol reu_addr+1
    asl
    rol reu_addr+1
    asl
    rol reu_addr+1
    clc
    adc #0x16
    bcc 1f
    inc reu_addr+1
1:  clc
    adc click_obj
    sta reu_addr
    lda reu_addr+1
    adc click_obj+1
    sta reu_addr+1
    rts
part_dma:
    pha
    lda #<cpart
    sta reu_c64
    lda #>cpart
    sta reu_c64+1
    ldx #8
    pla
cannon_dma:
    sta reu_cmd
    stx reu_len
    lda #0
    sta reu_len+1
    lda #(REU_OBJECTS >> 16)
    sta reu_addr+2
    jmp reu_transfer

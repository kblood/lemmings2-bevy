/* Art 11: trampolinen saetter figuren i jumperens tilstand. Resten staar i
 * objects.s. */
/* kun: 11 */
/* needs: common/objects, skills/01-jumper */
.include "layout.inc"
.include "tribe.inc"
.equ OBJ_BASE, 0xa8fc       /* OBJECTS' lave ord */
.globl trampoline

.section ".text", "ax", @progbits
/* art 11: trampolin */
trampoline:
    lda orec+6
    ora orec+7
    bne 9f
    lda state
    cmp #1
    beq 2f
    cmp #9
    beq 2f
    cmp #0x41
    beq 2f
    cmp #0x40
    bne 9f
    lda #1
    jsr enter_state
    lda dir
    asl
    ldx #3
    jsr set_velocity
2:  lda #0xff
    sta orec+7
    lda #7
    ldy #1
    jsr store_obj
    /* farten efter hvor paa trampolinen: n og vy */
    lda px
    and #15
    ldx #1
    ldy #0xfc
    cmp #2
    bcc 4f
    cmp #14
    bcs 4f
    ldx #2
    ldy #0xfb
    cmp #5
    bcc 4f
    cmp #11
    bcs 4f
    ldy #0xfa
4:  sty vy           /* vy */
    txa
    bit dir+1
    bpl 5f
    eor #0xff
    clc
    adc #1
5:  clc
    adc v28
    ldx vy
    jmp set_velocity
9:  rts


.section ".data", "aw", @progbits
vy: .byte 0

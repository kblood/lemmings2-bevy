/* Art 7: faelden med vent og slag, og dens gang op, frem og tilbage og ned
 * (contact.rs, objects.rs run_swinger). Resten staar i objects.s. */
/* kun: 7 */
/* needs: common/objects */
.include "layout.inc"
.include "tribe.inc"
.equ OBJ_BASE, 0xa8fc       /* OBJECTS' lave ord */
.globl trap7, swinger

.section ".text", "ax", @progbits
/* art 7: vent og slag */
trap7:
    lda orec+6
    cmp #4
    bne 1f
    lda #5
    bne 2f
1:  cmp #1
    bne 3f
    lda #2
2:  sta orec+6
    lda #6
    ldy #1
    jmp store_obj
3:  cmp #3
    bne 9f
    lda #0x14
    sta orec+8
    lda #0
    sta orec+9
    lda #8
    ldy #2
    jsr store_obj
    lda orec+14
    jmp enter_state
9:  rts

/* art 7: op, frem og tilbage mellem to billeder i 20 trin, ned */
swinger:
    lda orec+6
    cmp #2
    bne 3f
    jsr solid_here
    jsr forward
    jsr advance_one
    beq to1
    cmp orec+10         /* lav */
    bcc 9f
to3:
    lda #0x14
    sta orec+8
    lda #3
    bne set6
to1:
    lda #1
set6:
    sta orec+6
    lda #6
    ldy #12
    jmp store_obj
9:  rts
3:  cmp #3
    bne 4f
    lda orec+16         /* retningen */
    ldx #0
    jsr advance
    sta count
    dec orec+8
    bne 31f
    lda #4
    bne set6
31: lda count
    cmp orec+10
    bcc 32f
    lda orec+12         /* hoej */
    cmp count
    bcs 33f
32: sec
    lda #0
    sbc orec+16
    sta orec+16
    ldx #0
    cmp #0x80
    bcc 34f
    dex
34: stx orec+17
    ldx #0
    jsr advance
33: lda #6
    ldy #12
    jmp store_obj
4:  cmp #4
    bne 5f
    jsr solid_here
    jsr forward
    jsr advance_one
    beq to1
    lda #6
    ldy #12
    jmp store_obj
5:  cmp #5
    bne 9b
    lda #1
    jsr set_hollow
    lda #0xff
    sta orec+16
    sta orec+17
    ldx #0
    jsr advance
    beq 51f
    cmp orec+10
    bcc 51f
    cmp orec+12
    beq 35f
    bcc 35f
    lda #6
    ldy #12
    jmp store_obj
35: jmp to3
51: lda #2
    jmp set6

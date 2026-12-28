/* Art 9: afsaettet kaster figuren. Resten af objekterne staar i objects.s. */
/* kun: 9 */
/* needs: common/objects */
.include "layout.inc"
.include "tribe.inc"
.equ OBJ_BASE, 0xa8fc       /* OBJECTS' lave ord */
.globl push

.section ".text", "ax", @progbits
/* art 9: kaster figuren med fart fra posten */
push:
    lda state
    cmp #0x19
    beq 9f
    lda orec+12
    and #2
    beq 1f
    lda orec+6
    ora orec+7
    bne 9f
    lda #0xff
    sta orec+7
    lda #7
    ldy #1
    jsr store_obj
    jmp 2f
1:  lda orec+6
    ora orec+7
    beq 9f
2:  ldx orec+8
    lda orec+12
    and #1
    bne 3f
    bit dir+1
    bpl 3f
    txa
    eor #0xff
    tax
    inx
3:  txa
    ldx orec+10
    jsr set_velocity
    lda #0x41
    jmp enter_state
9:  rts

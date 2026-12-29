/* Art 12: teleporteren og tilstand 0x81. Resten staar i objects.s. */
/* kun: 12 */
/* needs: common/objects */
.include "layout.inc"
.include "tribe.inc"
.equ OBJ_BASE, 0xa8fc       /* OBJECTS' lave ord */
.section ".ovl.states", "a", @progbits
    .byte 0x81
    .word step81, enter81
.globl teleport

.section ".text", "ax", @progbits
/* art 12: teleporter til den parrede post */
teleport:
    lda state
    cmp #0x81
    beq 9f
    lda orec+6
    ora orec+7
    bne 9f
    lda #0x81
    jsr enter_state
    lda ent_ok
    beq 9f
    lda #0xff
    sta orec+7
    lda #7
    ldy #1
    jsr store_obj
    /* den anden: l(a+6) + 6 */
    sec
    lda orec+14
    sbc #<OBJ_BASE
    sta obj
    lda orec+15
    sbc #>OBJ_BASE
    sta obj+1
    jsr fetch_obj
    lda #0xff
    sta orec+7
    lda #7
    ldy #1
    jsr store_obj
    lda orec+8
    sta v28
    lda orec+9
    sta v28+1
    lda orec+10
    sta v2a
    lda orec+11
    sta v2a+1
    lda #0x2c
    jmp snd
9:  rts

enter81:
    lda state
    sta v2e
    lda state+1
    sta v2e+1
    lda #0x81
    jsr load_anim
    lda #0
    sta v2c+1
    rts
step81:
    lda v2c+1
    bne 2f
    lda frame
    cmp #0x17
    bne 1f
    lda v28
    sta px
    lda v28+1
    sta px+1
    lda v2a
    sta py
    lda v2a+1
    sta py+1
    lda #0xff
    sta v2c+1
    lda #0x2c
    jmp snd
1:  inc frame
    rts
2:  lda frame
    cmp #10
    beq 3f
    dec frame
    rts
3:  jsr beside
    lda v2e
    jmp enter_state

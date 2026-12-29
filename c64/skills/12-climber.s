/* Klatreren ($50f8) som evne hos stammerne: kernens climb, men toppen (0x7d) gaar
 * gennem lib/peger, for den kan ogsaa komme til vaeggen i et hop. */
/* needs: lib/peger */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x12
    .word step12, 0

.section ".text", "ax", @progbits
step12:
    ldx frame               /* det naeste billede: 0-3 maerker efter toppen */
    inx
    txa
    and #7
    cmp #4
    bcs 1f
    sta frame
    eor #0xff
    sec
    sbc #6                  /* y - 7 - billedet */
    tay
    lda #0
    jsr point
    jsr solid_at
    beq 2f
    rts
1:  jmp climb
2:  clc
    lda frame
    adc #6
    sta up_by
    sec
    lda py
    sbc up_by
    sta py
    bcs 3f
    dec py+1
3:  lda #0x7d
    jmp enter_state

.section ".data", "aw", @progbits
up_by: .byte 0

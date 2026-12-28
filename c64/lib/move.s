/* px/py += A (fortegnsbyte). */
.include "layout.inc"
.include "tribe.inc"

.section ".text", "ax", @progbits
.globl add_px
add_px:
    ldx #0
    beq add_at
.globl add_py
add_py:
    ldx #2              /* py - px */
add_at:
    ldy #0
    cmp #0x80
    bcc 1f
    dey
1:  clc
    adc px,x
    sta px,x
    tya
    adc px+1,x
    sta px+1,x
    rts

/* Bomber ($5282, states_a.rs 7): i billede 10 springer den, men den bliver ved
 * med at leve og kastes op som de andre (common/crater.s). */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x07
    .word step07, load_anim

.section ".text", "ax", @progbits
step07:
    inc frame
    lda frame
    cmp #10
    bne 1f
    jmp blow_up
1:  rts

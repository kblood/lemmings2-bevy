/* pc column(): er der jord i et af n punkter opad fra (px + A, py + Y)?
 * A og Y er fortegnsbytes; X = n. NE = ja. */
.include "layout.inc"
.include "tribe.inc"

.section ".text.column", "ax", @progbits
.globl column
column:
    stx col_left
    jsr point
1:  jsr solid_at
    bne 3f
    lda t_y
    bne 2f
    dec t_y+1
2:  dec t_y
    dec col_left
    bne 1b
3:  rts

.section ".data", "aw", @progbits
col_left: .byte 0

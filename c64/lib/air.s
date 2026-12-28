/* Efter et hop (pc: glide_on, land_or_turn, turn_at_wall): hopperen og
 * klatrehaenderen. */
.include "layout.inc"
.include "tribe.inc"

.section ".text.air", "ax", @progbits
/* I luften: et langt fald bliver til et kast. */
.globl glide_on
glide_on:
    lda fall+1
    bne 1f
    lda fall
    cmp #0x41
    bcc 2f
1:  lda #0x41
    jmp enter_state
2:  jmp (hook_catch)    /* en gynge (common/swing.s) */

.globl land_or_turn
land_or_turn:
    jsr finds_ground
    bcc turn_at_wall
    jmp land
.globl turn_at_wall
turn_at_wall:
    lda #0x38           /* $2a, $12, $29 */
    jsr skilled
    bcs 1f
    jsr back_one
    lda #1
    jmp bounce
1:  rts

/* Svoemmer (states_b.rs 0x0c, enter.rs 0x0c). */
/* needs: lib/water */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x0c
    .word step0c, enter0c

.section ".text", "ax", @progbits
enter0c:
    ldx assigned
    beq 1f
    ldy #2              /* evnen beholdes (abilities 2) */
    jmp grant
1:  jsr surface
    bcs 2f
    jmp enter_walk
2:  lda #0x0c
    jmp load_anim

step0c:
    lda frame
    clc
    adc #1
    and #15
    sta frame
    jsr beside
    lda dir             /* 4 punkter frem: +4 eller -4 */
    asl
    asl
    sta ahead
    ldy #0
    jsr point
    jsr liquid
    cmp #1
    bne dry
    lda ahead           /* mere vand: en kant lige over det? */
    ldy #0xff
    jsr point
    jsr solid_at
    beq done
    lda ahead
    jsr shift_x
    jsr up
    lda #1
    bne out
dry:
    lda ahead
    ldy #(-9 & 0xff)
    jsr point
    jsr solid_at
    bne wall
    lda ahead
    jsr shift_x
    ldx #9
1:  stx count
    jsr up
    ldx count
    dex
    bne 1b
    lda #0
out:
    sta v28
    lda #0
    sta v28+1
    lda #0x83
    jmp enter_state
wall:
    lda ahead
    jsr shift_x
    lda #0x28           /* klatreevner: $2a, $12 */
    jsr skilled
    bcs done
    lda ahead
    eor #0xff
    clc
    adc #1
    jsr shift_x
    jmp reverse
done:
    rts

.section ".data", "aw", @progbits
ahead: .byte 0
count: .byte 0

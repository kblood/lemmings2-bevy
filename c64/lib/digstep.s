/* PC dig_step: et skridt frem under gravning. A = 2: figuren forlod
 * tilstanden (den falder), 1: mod en vaeg, 0: paa jorden. */
.include "layout.inc"
.include "tribe.inc"
.section ".text.digstep", "ax", @progbits
.globl dig_step
dig_step:
    jsr beside
    jsr probe
    bne wall
    lda #0
    ldy #0xff
    jsr point
    jsr solid_at
    bne wall
    jsr down
    jsr probe
    bne ground
    jsr down
    jsr probe
    bne ground
    dec py
    lda py
    cmp #0xff
    bne 1f
    dec py+1
1:  dec py
    lda py
    cmp #0xff
    bne 2f
    dec py+1
2:  lda #0x40
    jsr enter_state
    lda #2
    rts
ground:
    lda #0
    rts
wall:
    lda #1
    rts

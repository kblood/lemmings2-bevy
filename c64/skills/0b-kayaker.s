/* Kajak (states_b.rs kayak, enter.rs 0x0b): ind i kajakken, padle og ud igen.
 * v2a negativ: paa vej ud; v28: 1 = kant lige over vandet. */
/* needs: lib/water */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x0b
    .word step0b, enter0b

.section ".text", "ax", @progbits
/* pc'en flytter kun ny til overfladen, ikke y: figuren bliver, hvor den er. */
enter0b:
    lda py
    sta keep
    lda py+1
    sta keep+1
    jsr surface
    lda keep
    sta py
    lda keep+1
    sta py+1
    bcs 1f
    jmp enter_walk
1:  lda #0x0b
    jsr load_anim
    lda #1
    sta v2a
    lda #0
    sta v2a+1
    rts

step0b:
    ldx #4              /* stavnen: 4 eller -5 */
    bit dir+1
    bpl 1f
    ldx #(-5 & 0xff)
1:  stx ahead
    lda v2a+1
    bmi out
    inc frame
    lda frame
    cmp #0x18
    bcc done
    cmp #0x28
    bcc 2f
    lda #0x18
    sta frame
2:  lda #2
    sta count
3:  jsr beside
    lda ahead
    ldy #0
    jsr point
    jsr liquid
    cmp #1
    bne land            /* vandet holder op */
    lda ahead
    ldy #0xff
    jsr point
    jsr solid_at
    bne edge
    dec count
    bne 3b
done:
    rts
land:
    lda #0
    beq stop
edge:
    lda #1
stop:
    sta v28
    lda #0
    sta v28+1
    lda #0xff
    sta v2a
    sta v2a+1
    lda #0x18
    sta frame
out:
    lda frame
    beq 1f
    dec frame
    rts
1:  lda v28
    beq 2f
    lda dir
    asl
    asl
    jsr shift_x
    jsr up
    lda #0x83
    jmp enter_state
2:  lda ahead
    jsr shift_x
    lda #0
    ldy #(-9 & 0xff)
    jsr point
    jsr solid_at
    bne 4f
    ldx #9
3:  stx count
    jsr up
    ldx count
    dex
    bne 3b
    lda #0x83
    jmp enter_state
4:  lda #0x28           /* klatreevner: $2a, $12 */
    jsr skilled
    bcs done
    lda ahead
    eor #0xff
    clc
    adc #1
    jsr shift_x
    lda abilities
    and #2
    beq 5f
    lda #0x0c
    jmp enter_state
5:  lda #0
    sta state
    lda #0x5d
    jmp enter_state

.section ".data", "aw", @progbits
ahead: .byte 0
count: .byte 0
keep: .word 0

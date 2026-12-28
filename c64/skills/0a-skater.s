/* Skater (states_b.rs 0x0a, enter.rs 0x0a). Isen og slide staar i common/ice.s. */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x0a
    .word step0a, enter0a

.section ".text", "ax", @progbits
enter0a:
    ldx assigned
    beq 1f
    ldy #0x80
    jmp grant
1:  jsr surface
    bcs 2f
    jmp enter_walk
2:  lda #0x0a
    jsr load_anim
    lda #0xff
    sta v28
    sta v28+1
    rts

step0a:
    jsr probe
    bne 1f
    lda #0x40
    jmp enter_state
1:  ldx v28
    inx
    cpx #0x20
    bcc 2f
    ldx #0
2:  stx v28
    lda #0
    sta v28+1
    txa
    asl
    clc
    adc #<0x8cc6
    ldx #>0x8cc6
    bcc 3f
    inx
3:  ldy #2
    jsr prog_fetch
    lda prog_buf
    sta frame
    ldx #0
    cmp #0x80
    bcc 4f
    dex
4:  stx frame+1
    lda prog_buf+1
    jmp slide

/* Stomper ($88da, states_b.rs 0x1d). */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x1d
    .word step1d, load_anim

.section ".text", "ax", @progbits
step1d:
    inc frame
    lda frame
    cmp #8
    bcc 1f
    lda #0
    sta frame
1:  clc
    adc #<0x8954
    ldx #>0x8954
    ldy #1
    jsr prog_fetch
    sec
    lda hot_y
    sbc prog_buf
    sta hot_y
    lda frame
    cmp #7
    bne done
    lda #<0x894c
    ldx #>0x894c
    ldy #2
    jsr steel_table
    beq 2f
    jmp enter_walk
2:  lda #(-8 & 0xff)
    ldy #(-6 & 0xff)
    jsr point
    ldy #0
    lda #4
    jsr queue_stamp
    jsr down
    jsr down
    jsr probe
    bne done
    lda #0x40
    jmp enter_state
done:
    rts

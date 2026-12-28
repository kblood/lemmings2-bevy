/* Bazooker ($7a5e, states_b.rs 0x1a). */
/* needs: lib/bomb */
.include "layout.inc"
.include "tribe.inc"
.include "lib/shot.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x1a
    .word step1a, load_anim

.section ".text", "ax", @progbits
step1a:
    jsr probe
    bne 1f
    lda #0x40
    jmp enter_state
1:  inc frame
    lda frame
    cmp #0x1b
    bcs done
    cmp #10
    bne 9f
    /* x = figuren + (1 eller -2), y - 6, fart (8*dir, -3) */
    lda #(-2 & 0xff)
    bit dir+1
    bpl 2f
    lda #1
2:  ldy #(-6 & 0xff)
    jsr point
    jsr hand
    lda #8
    bit dir+1
    bpl 3f
    lda #(-8 & 0xff)
3:  ldx #(-3 & 0xff)
    jsr throw_speed
    jsr throw_bomb
    bcc 9f
done:
    lda #0
    jmp enter_state
9:  rts

/* Rutschebane ($8d42, states_b.rs 0x29): ud over en kant og ned ad muren.
 * Evnen er permanent; tilstanden kommer af gang, loeb og hop. */
/* needs: lib/column lib/slide */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x29
    .word step29, enter29

.section ".text", "ax", @progbits
enter29:
    lda assigned
    beq 1f
    ldy #0x10
    jmp grant
1:  lda state
    sta from
    lda #0x29
    jsr load_anim
    /* fra et hop eller en klatrehaender: vendt om og allerede i gang */
    lda from
    cmp #0x86
    beq 2f
    cmp #1
    beq 2f
    cmp #0x2c
    bne 3f
2:  lda #9
    sta frame
    jsr back_one
    jsr reverse
    lda #(-9 & 0xff)
    sta hot_y
3:  lda #(-6 & 0xff)
    bit dir+1
    bpl 4f
    lda #(-9 & 0xff)
4:  sta hot_x
    rts

step29:
    inc frame
    lda frame
    cmp #12
    bcc 1f
    lda #10
    sta frame
1:  lda frame
    clc
    adc #<0x8db2
    ldx #>0x8db2
    ldy #1
    jsr prog_fetch
    lda prog_buf
    sta hot_y
    lda frame
    cmp #9
    bcc 9f
    ldx #6
    cmp #9
    beq 2f
    ldx #2
2:  stx drop
4:  jsr down
    jsr probe
    beq 5f
    lda #0
    jmp enter_state
5:  dec drop
    bne 4b
    /* ikke laengere mur bagved: rundt om hjoernet */
    lda #1
    bit dir+1
    bmi 6f
    lda #(-1 & 0xff)
6:  ldy #(-6 & 0xff)
    jsr point
    jsr solid_at
    bne 9f
    jsr back_one
    jsr down
    jsr down
    lda #0x84
    jmp enter_state
9:  rts

.section ".data", "aw", @progbits
from: .byte 0
drop: .byte 0

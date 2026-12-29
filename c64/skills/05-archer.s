/* Bueskytten ($61fc, states_a.rs 5): sigter paa musen, til spilleren klikker.
 * v28 hoej byte: 0 spaender, 1 sigter, ellers skyder; v2a: klik tilbage. */
/* needs: lib/aim */
.include "layout.inc"
.include "tribe.inc"
.include "lib/shot.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x05
    .word step05, enter05

.section ".text", "ax", @progbits
enter05:
    jsr load_anim
    bit dir+1
    bpl 1f
    lda #(-11 & 0xff)       /* pc: tabellens -6 og 5 til */
    sta hot_x
1:  lda #0
    sta v28+1
    jsr aim_begin
    lda #6
    sta v2a
    lda #0
    sta v2a+1
    rts

step05:
    lda v28+1
    bne 2f
    inc frame
    lda frame
    cmp #0x10
    bne 9f
    lda #1
    sta v28+1
    lda tick_index
    sta aiming
    lda #(-8 & 0xff)
    sta hot_x
    jmp aim5
2:  cmp #1
    bne 6f
    jsr aim_none
    bcc 3f
    lda #0x0a
    sta v28
    lda #2
    sta v28+1
    jsr snd
    lda #0
    sta aim_lock
    jsr aim_off
9:  rts
3:  lda v2a
    ora v2a+1
    bne 4f
    jsr aim_done
    lda #0
    jmp enter_state
4:  jsr probe
    bne aim5
    jsr aim_done
    lda #0x40
    jmp enter_state
aim5:
    lda #<0x9faa
    ldx #>0x9faa
    ldy #0x20
    jmp aim_frame
6:  clc
    lda frame
    adc #13
    cmp #0x47
    bcs 7f
    sta frame
    rts
7:  dec v28
    bne 9b
    lda #0
    jmp enter_state

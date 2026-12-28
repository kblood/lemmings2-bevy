/* Fencer ($8792, states_b.rs 0x1c). */
/* needs: lib/digstep */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x1c
    .word step1c, enter1c

.section ".text", "ax", @progbits
enter1c:
    jsr load_anim
    lda #7
    sta frame
    lda #(-3 & 0xff)
    bit dir+1
    bpl 1f
    lda #(-12 & 0xff)
1:  sta hot_x
    rts

step1c:
    inc frame
    lda frame
    and #15
    sta frame
    cmp #8
    bne check11
    lda #<0x88d2
    ldx #>0x88d2
    ldy #2
    jsr steel_table
    beq 1f
    jmp enter_walk
1:  /* queue(x - (venstre ? 12 : 3), y - 16, maske 5, venstre) */
    lda #(-3 & 0xff)
    ldx #0
    bit dir+1
    bpl 2f
    lda #(-12 & 0xff)
    inx
2:  stx mirrored
    ldy #(-16 & 0xff)
    jsr point
    ldy mirrored
    lda #5
    jmp queue_stamp
check11:
    cmp #11
    bne walking
    lda #0
    sta index
3:  lda #10
    bit dir+1
    bpl 4f
    lda #(-12 & 0xff)
4:  clc
    adc index
    ldy #(-3 & 0xff)
    jsr point
    jsr solid_at
    bne done
    inc index
    lda index
    cmp #3
    bne 3b
    jmp enter_walk
walking:
    cmp #4
    beq 5f
    cmp #7
    beq 5f
    cmp #12
    beq 5f
    cmp #15
    bne done
5:  jsr dig_step
    cmp #1
    bne done
    /* op over kanten: foerste frie punkt k = 1..4, saa y -= k - 1 */
    lda #1
    sta index
6:  sec
    lda #0
    sbc index
    tay
    lda #0
    jsr point
    jsr solid_at
    beq 8f
    inc index
    lda index
    cmp #5
    bne 6b
    jsr beside_back
    jsr reverse
    jmp enter_walk
8:  dec index
    sec
    lda py
    sbc index
    sta py
    lda py+1
    sbc #0
    sta py+1
done:
    rts
/* x -= dir */
beside_back:
    jsr reverse
    jsr beside
    jmp reverse

.section ".data", "aw", @progbits
index: .byte 0
mirrored: .byte 0

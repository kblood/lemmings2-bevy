/* Scooper ($52f8, states_a.rs 8). */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x08
    .word step8, enter8

.section ".text", "ax", @progbits
enter8:
    jsr load_anim
    bit dir+1
    bpl 1f
    lda hot_x
    sec
    sbc #3
    sta hot_x
1:  rts

step8:
    inc frame
    lda frame
    cmp #0x14
    bcc 1f
    lda #0
    sta frame
1:  cmp #0x11
    bcs 2f
    jsr probe
    bne 2f
    lda #0x40
    jmp enter_state
2:  /* skridtet fra tabellen paa $53a4: dx*dir, dy */
    lda frame
    asl
    asl
    clc
    adc #<0x53a4
    ldx #>0x53a4
    ldy #4
    jsr prog_fetch
    bit dir+1
    bmi 3f
    clc
    lda px
    adc prog_buf+1
    sta px
    lda px+1
    adc prog_buf
    sta px+1
    jmp 4f
3:  sec
    lda px
    sbc prog_buf+1
    sta px
    lda px+1
    sbc prog_buf
    sta px+1
4:  clc
    lda py
    adc prog_buf+3
    sta py
    lda py+1
    adc prog_buf+2
    sta py+1
    lda frame
    beq 6f
    cmp #7
    bcs 6f
    lda hot_x
    ldy hot_y
    jsr point
    lda frame
    sec
    sbc #1
    bit dir+1
    bpl 5f
    clc
    adc #6
5:  tay
    lda #MASK_SCOOPER
    jsr queue_stamp
    lda #<0x53f4
    ldx #>0x53f4
    ldy #3
    jsr steel_table
    beq 6f
    jmp enter_walk
6:  rts

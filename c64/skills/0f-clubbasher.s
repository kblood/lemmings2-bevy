/* Club basher ($852e, states_b.rs 0xf). */
/* needs: lib/digstep */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x0f
    .word stepf, load_anim

.section ".text", "ax", @progbits
stepf:
    inc frame
    lda frame
    cmp #0x20
    bcc 1f
    lda #0
    sta frame
1:  cmp #3
    bcc done
    cmp #10
    bcc swing
    cmp #18
    bcc done
    cmp #22
    bcc walk_on
    cmp #24
    bcc done
    cmp #26
    bcc walk_on
    cmp #28
    bcc done
    cmp #30
    bcc walk_on
done:
    rts
swing:
    /* i = frame - 3: staal ved $870c + i*8, to punkter */
    sec
    sbc #3
    sta index
    asl
    asl
    asl
    clc
    adc #<0x870c
    ldx #>0x870c
    ldy #2
    jsr steel_table
    beq 2f
    jmp enter_walk
2:  lda index
    asl
    clc
    adc #<0x8744
    ldx #>0x8744
    ldy #2
    jsr prog_fetch
    /* queue(x + dx*dir - 8, y + dy - 24, maske 7, i + (venstre ? 7 : 0)) */
    lda prog_buf
    ldy #0
    jsr point_dir
    sec
    lda t_x
    sbc #8
    sta t_x
    lda t_x+1
    sbc #0
    sta t_x+1
    lda prog_buf+1
    sec
    sbc #24
    ldx #0
    cmp #0x80
    bcc 3f
    dex
3:  clc
    adc py
    sta t_y
    txa
    adc py+1
    sta t_y+1
    lda index
    bit dir+1
    bpl 4f
    clc
    adc #7
4:  tay
    lda #MASK_CLUB
    jmp queue_stamp
walk_on:
    jsr dig_step
    cmp #2
    beq done
    lda frame
    cmp #18
    bne done
    /* intet foran: faerdig */
    lda #0
    sta index
5:  /* x = nx + (venstre ? -13 : 10) + i, y = ny - 5 */
    lda #10
    bit dir+1
    bpl 6f
    lda #(-13 & 0xff)
6:  clc
    adc index
    ldy #(-5 & 0xff)
    jsr point
    jsr solid_at
    beq 7f
    rts
7:  inc index
    lda index
    cmp #4
    bne 5b
    jmp enter_walk

.section ".data", "aw", @progbits
index: .byte 0

/* Udspring (states_b.rs 0x23, enter.rs 0x23). */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x23
    .word step23, enter23

.section ".text", "ax", @progbits
enter23:
    lda state
    sta old
    lda #0
    sta v2e
    sta v2e+1
    lda #0x23
    jsr load_anim
    ldx #(-7 & 0xff)
    bit dir+1
    bpl 1f
    ldx #(-8 & 0xff)
1:  stx hot_x
    ldx #(-8 & 0xff)
    stx hot_y
    lda #3              /* x += 3 i retningen */
    bit dir+1
    bpl 2f
    lda #(-3 & 0xff)
2:  ldy #0
    jsr point
    lda t_x
    sta px
    lda t_x+1
    sta px+1
    /* en loeber springer med fart (3, -3), andre (2, -2) */
    ldy #2
    lda old
    cmp #2
    bne 3f
    iny
3:  tya
    eor #0xff
    clc
    adc #1
    tax                 /* vy */
    tya
    bit dir+1
    bpl 4f
    txa
4:  jmp set_velocity

step23:
    lda abilities
    and #1
    beq 1f
    lda #<0x7e48
    ldx #>0x7e48
    jsr play
    jmp 2f
1:  lda #<0x7e38
    ldx #>0x7e38
    jsr play
    /* uden loeb venter den paa billede 3, foer den letter */
    lda frame+1
    bmi done
    lda frame
    cmp #3
    bcc done
2:  lda #0
    jsr fly_on
    bcc done
    lda free_x
    sta px
    lda free_x+1
    sta px+1
    lda free_y
    sta py
    lda free_y+1
    sta py+1
    jsr down
    jsr probe
    beq 3f
    jmp land_hard
3:  sec                 /* v28 = -v28 >> 2 */
    lda #0
    sbc v28
    sta v28
    lda #0
    sbc v28+1
    sta v28+1
    ldx #2
4:  cmp #0x80
    ror v28+1
    ror v28
    lda v28+1
    dex
    bne 4b
    jsr half_v2a
    lda #0x41
    jmp enter_state
done:
    rts

.section ".data", "aw", @progbits
old: .byte 0

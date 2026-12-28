/* Twister ($56ea, states_a.rs 0x2e): borer nedad med maske 11; viften skubber
 * den (wind_push; v28/v2a = farten). Rammer den staal, gaar den fra det sted,
 * den stod foer trinnet. */
/* needs: lib/wind */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x2e
    .word step2e, enter2e

.section ".text", "ax", @progbits
enter2e:
    jsr load_anim
    lda #0
    sta v28
    sta v28+1
    sta v2a
    sta v2a+1
    rts

step2e:
    inc frame
    lda frame
    and #15
    sta frame
    lda #0
    sta frame+1
    ldx #3
4:  lda px,x
    sta was,x
    dex
    bpl 4b
    ldy #5
    lda #4
    jsr wind_push
    lda hot_x
    ldy hot_y
    jsr point
    lda #11
    ldy #0
    jsr queue_stamp
    lda #5                  /* jord i et af de seks punkter fra foedderne og ned? */
    sta twist_i
1:  lda #0
    ldy twist_i
    jsr point
    jsr solid_at
    bne 2f
    dec twist_i
    bpl 1b
    lda #0x40
    jmp enter_state
2:  lda #<0x5778
    ldx #>0x5778
    ldy #4
    jsr steel_table
    beq 3f
    ldx #3
5:  lda was,x
    sta px,x
    dex
    bpl 5b
    jmp enter_walk
3:  rts

.section ".data", "aw", @progbits
twist_i: .byte 0
was: .space 4

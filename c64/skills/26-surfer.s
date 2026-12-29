/* Surfer (states_a.rs 0x26, enter.rs 0x26): venter paa viften og drukner, naar
 * v2c's hoeje byte er talt ned. Blaeses den mod en kant, hopper den op. */
/* needs: lib/wind skills/01-jumper */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x26
    .word step26, enter26

.section ".text", "ax", @progbits
enter26:
    lda #0x26
    jsr load_anim
    ldx #0
    stx v28
    stx v28+1
    stx v2a
    stx v2a+1
    lda #0x2d
    sta v2c+1
    lda #0x32
    sta snd_own
    rts

step26:
    lda frame
    cmp #11
    bcs 1f
    inc frame
    rts
1:  ldx #3
2:  lda px,x
    sta was,x
    dex
    bpl 2b
    lda #8              /* wind_side */
    jsr wind
    lda #2
    jsr wind_scaled
    clc
    lda s_x
    adc v28
    sta wv
    lda s_x+1
    adc v28+1
    sta wv+1
    jsr wv_decay
    lda wv
    sta v28
    lda wv+1
    sta v28+1
    jsr wv_step
    cmp #0
    bne 4f
    dec v2c+1
    bne 3f
    lda #0x5d
    jmp enter_state
3:  inc frame
    lda frame
    cmp #0x14
    bne 9f
    lda #11
    sta frame
9:  rts
4:  pha
    ldx #1
    ldy #0
    asl
    bcc 5f
    ldx #0xff
    dey
5:  stx dir
    sty dir+1
    pla
    jsr add_px
    lda #11
    sta frame
    lda #0x2d
    sta v2c+1
    lda #10
    ldy #0
    jsr point_dir
    jsr solid_at
    beq 9b
    jsr up
    /* pc'ens enter(1) midt i trinnet: loftet proeves, hvor figuren stod foer
     * trinnet, og springets ene punkt op gaar tabt */
    ldx #3
6:  lda px,x
    sta now,x
    lda was,x
    sta px,x
    dex
    bpl 6b
    lda #1
    jsr enter_state
    ldx #3
7:  lda now,x
    sta px,x
    dex
    bpl 7b
    rts

.section ".data", "aw", @progbits
was: .space 4
now: .space 4

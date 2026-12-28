/* Hopper ($917c, states_b.rs 9 og 0x86): tre billeder paa jorden (9), saa et
 * lille hop (0x86). */
/* needs: lib/column lib/air */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x09
    .word step09, enter09
    .byte 0x86
    .word step86, glide86

.section ".text", "ax", @progbits
/* Afvist under lavt loft; fra et hop (0x86) blot det naeste billede. */
enter09:
    lda state
    cmp #0x86
    bne 1f
    lda #9
    jmp load_anim
1:  lda #0
    ldy #0xff
    ldx #9
    jsr column
    beq glide86
    lda #0
    sta ent_ok
    rts
/* pc start_glide: et skridt tilbage fra en kant foran, saa kast (2, -3) */
glide86:
    /* klippeklatreren husker pc'ens jordpeger (xrec 13/14) */
    lda px
    sta xrec+13
    lda py
    sta xrec+14
    lda #0x86
    jsr load_anim
    lda #0xff
    sta v2e
    sta v2e+1
    lda #1
    ldy #0xff
    jsr point_dir
    jsr solid_at
    beq 1f
    jsr back_one
1:  lda #2
    bit dir+1
    bpl 2f
    lda #(-2 & 0xff)
2:  ldx #(-3 & 0xff)
    jmp set_velocity

step09:
    jsr probe
    bne 1f
    lda #0x40
    jmp enter_state
1:  inc frame
    lda frame
    cmp #3
    bcc 9f
    lda #0x86
    jmp enter_state
9:  rts

step86:
    lda #<0x9254
    ldx #>0x9254
    jsr play
    lda #9
    jsr fly_on
    bcs 1f
    jmp glide_on
1:  cmp #0xff
    bne 2f
    jmp bump_head
    /* klemt fast: jord over og bagved */
2:  lda #0
    ldy #0xff
    jsr point
    jsr solid_at
    beq 3f
    lda #0
    ldy #0xfe
    jsr point
    jsr solid_at
    beq 3f
    lda #(-1 & 0xff)
    ldy #0xff
    jsr point_dir
    jsr solid_at
    beq 3f
    jmp land_hard
3:  jsr finds_ground
    bcs 4f
    jmp turn_at_wall
4:  lda fall+1
    bne 5f
    lda fall
    cmp #0x41
    bcs 5f
    lda #9
    jmp enter_state
5:  jmp land_hard

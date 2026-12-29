/* Jumper (states_b.rs 1, enter.rs 1). */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x01
    .word step1, enter1

.section ".ovl2.text", "ax", @progbits
/* Afvist under lavt loft (9 punkter over foedderne). */
enter1:
    lda #9
    sta rows
1:  lda #0
    sec
    sbc rows
    tay
    lda #0
    jsr point
    jsr solid_at
    beq 2f
    lda #0
    sta ent_ok
    rts
2:  dec rows
    bne 1b
    lda state
    sta old
    /* en klatrer husker pc'ens jordpeger (tribe.s e_climb) */
    jsr keep_ptr
    lda #1
    jsr load_anim
    lda #0xff
    sta v2e
    sta v2e+1
    jsr up
    lda old
    cmp #0x1f
    bne 3f
    jsr up
3:  ldy #3              /* fart 3, efter en loeber 4 */
    lda old
    cmp #2
    bne 4f
    iny
4:  tya
    bit dir+1
    bpl 5f
    eor #0xff
    clc
    adc #1
5:  pha
    tya
    eor #0xff
    clc
    adc #1
    tax
    pla
    jmp set_velocity

step1:
    lda abilities
    and #1
    beq 1f
    lda #<0x7ed8
    ldx #>0x7ed8
    bne 2f
1:  lda #<0x7ed0
    ldx #>0x7ed0
2:  jsr play
    lda #9
    jsr fly_low
    bcs 3f
    /* glider videre; et langt fald bliver til et kast */
    lda fall+1
    bne 4f
    lda fall
    cmp #0x41
    bcc 8f
4:  lda #0x41
    jmp enter_state
8:  jmp (hook_catch)    /* en gynge (common/swing.s) */
9:  rts
3:  cmp #0xff
    bne 5f
    jmp bump_head
5:  jsr finds_ground
    bcc 6f
    jmp land
6:  lda #0x38           /* $2a, $12, $29 */
    jsr skilled
    bcs 9b
    jsr back_one
    lda #1
    jmp bounce

.section ".ovl2.data", "aw", @progbits
rows: .byte 0
old: .byte 0

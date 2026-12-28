/* Is (contact.rs vaeske 2, states_b.rs 0x6f og 0x6d, surface.rs slide). */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.init", "a", @progbits
    .word ice_init
.section ".ovl.states", "a", @progbits
    .byte 0x6f
    .word step6f, enter6f
    .byte 0x6d
    .word step6d, enter6d

.section ".text", "ax", @progbits
ice_init:
    lda #<touch_ice
    sta hook_ice
    lda #>touch_ice
    sta hook_ice+1
    rts

/* En figur paa isen (kontakten). */
touch_ice:
    lda slid            /* lige gledet af isen: een gang fri */
    beq 1f
    lda #0
    sta slid
    rts
1:  /* tilstande, isen ikke roerer: 34 ord paa $447c */
    lda #0
    sta at
2:  lda at
    asl
    clc
    adc #<0x447c
    ldx #>0x447c
    bcc 3f
    inx
3:  ldy #2
    jsr prog_fetch
    lda prog_buf
    bne 4f
    lda prog_buf+1
    cmp state
    bne 4f
    rts
4:  inc at
    lda at
    cmp #34
    bne 2b
    lda abilities
    and #0x80
    beq 5f
    lda #0x0a
    bne 6f
5:  lda #0x6f
6:  cmp state
    beq 9f
    jmp enter_state
9:  rts

/* PC surface(): vaeskens overflade hoejst 8 over punktet; C=1 og py flyttet. */
.globl surface
surface:
    lda #0
    sta at
1:  lda at
    eor #0xff
    clc
    adc #1
    tay
    lda #0
    jsr point
    jsr cell_fetch
    lda cell_buf+1
    and #0x18
    cmp #0x10
    bne 2f
    inc at
    lda at
    cmp #9
    bne 1b
    clc
    rts
2:  lda at
    bne 3f
    clc
    rts
3:  sec
    lda py
    sbc at
    sta py
    lda py+1
    sbc #0
    sta py+1
    inc py
    bne 4f
    inc py+1
4:  sec
    rts

enter6f:
    lda state
    sta at_old
    jsr surface
    bcs 1f
    jmp enter_walk
1:  lda #0x6f
    jsr load_anim
    lda at_old
    cmp #0x6d
    beq 2f
    lda dir
    sta v2a
    lda dir+1
    sta v2a+1
2:  lda #2
    sta v28
    lda #0
    sta v28+1
    ldx #(-8 & 0xff)
    bit dir+1
    bpl 3f
    ldx #(-7 & 0xff)
3:  stx hot_x
    rts

enter6d:
    jsr surface
    bcs 1f
    jmp enter_walk
1:  lda #0x6d
    jsr load_anim
    lda #6
    sta v28
    lda #0
    sta v28+1
    rts

step6f:
    jsr probe
    bne 1f
    lda #0x40
    jmp enter_state
1:  inc frame
    lda frame
    cmp #8
    bcc 3f
    lda v28
    sec
    sbc #1
    sta v28
    bne 2f
    lda v2a
    cmp dir
    beq 4f
    jsr back_step
4:  lda #0x6d
    jmp enter_state
2:  lda #0
    sta frame
3:  lda #1
    jmp slide

step6d:
    jsr probe
    bne 1f
    lda #0x40
    jmp enter_state
1:  ldx #0              /* pause paa billede 4 (4 trin) og 9 (6 trin) */
    lda frame
    cmp #4
    bne 2f
    ldx #4
2:  cmp #9
    bne 3f
    ldx #6
3:  stx at
    cpx #0
    beq 4f
    dec v28
    bne 6f
    stx v28             /* ny pause */
4:  inc frame
6:  lda frame
    cmp #14
    bcc 9f
    lda abilities
    and #0x80
    bne 7f
    jsr reverse
7:  lda #0x6f
    jmp enter_state
9:  rts

back_step:
    sec
    lda px
    sbc dir
    sta px
    lda px+1
    sbc dir+1
    sta px+1
    rts

/* A = punkter at glide; stopper, hvor isen slutter. */
.globl slide
slide:
    sta count
1:  jsr beside
    lda #0
    tay
    jsr point
    jsr liquid
    cmp #2
    bne 3f
    lda #0
    ldy #0xff
    jsr point
    jsr solid_at
    bne 2f
    dec count
    bne 1b
    rts
2:  jsr up              /* et trin op: op paa det og ga */
3:  jsr back_step
    lda #1
    sta slid
    lda #0
    jmp enter_state

.section ".data", "aw", @progbits
slid: .byte 0
at: .byte 0
at_old: .byte 0
count: .byte 0

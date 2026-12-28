/* Flyveevnernes bevaegelse mod et maal (states_a.rs plan, step.rs height og
 * drift). Maalet staar i flight.s' target_x/y, som ogsaa travel bruger.
 *
 * plan_begin / plan_end   husk stedet; stedet bliver maalet, figuren saettes
 *               tilbage. Imellem flytter vinden figuren.
 * die_above     C=1: maalet er over banen, og figuren er vaek
 * height        A = n: frie punkter fra foedderne og ned (0..n-1), $ff: ingen
 *               jord
 * drift         A = hovedhoejde (0: intet hoved): til maalet, vandret foerst;
 *               jorden vender v28 og v2a */
.include "layout.inc"
.include "tribe.inc"

.section ".text", "ax", @progbits
.globl plan_begin, plan_end
plan_begin:
    ldx #3
1:  lda px,x
    sta plan_at,x
    dex
    bpl 1b
    rts
plan_end:
    ldx #3
1:  lda px,x
    sta target_x,x
    lda plan_at,x
    sta px,x
    dex
    bpl 1b
    rts

.globl die_above
die_above:
    clc
    lda target_y+1
    bpl 1f
    inc gone
    inc no_contact
    sec
1:  rts

.globl height
height:
    sta h_max
    lda #0
    sta h_i
1:  lda #0
    ldy h_i
    jsr point
    jsr solid_at
    bne 3f
    /* y + i + 1 >= bunden: ikke laengere */
    sec
    lda t_y
    adc #0
    tax
    lda t_y+1
    adc #0
    tay
    txa
    cmp level_header+18
    tya
    sbc level_header+19
    bvc 2f
    eor #0x80
2:  bpl 4f
    inc h_i
    lda h_i
    cmp h_max
    bne 1b
4:  lda #0xff
    rts
3:  lda h_i
    rts

/* C=1: jord i (dx, 0) eller i hovedet over det (A = dx, t ud fra figuren) */
blocked:
    ldy #0
    sty d_dy
    sta d_dx
free:
    lda d_dx
    ldy d_dy
    jsr point
    jsr solid_at
    bne 2f
    lda d_head
    beq 3f
    lda d_dy
    sec
    sbc d_head
    tay
    lda d_dx
    jsr point
    jsr solid_at
    bne 2f
3:  clc
    rts
2:  sec
    rts

.globl drift
drift:
    sta d_head
1:  sec
    lda target_x
    sbc px
    sta d_left
    lda target_x+1
    sbc px+1
    ora d_left
    beq 3f
    lda px
    cmp target_x
    lda px+1
    sbc target_x+1
    bvc 9f
    eor #0x80
9:  bmi 2f
    lda #0xff           /* maalet til venstre */
    jsr blocked
    bcs 5f
    lda px
    bne 8f
    dec px+1
8:  dec px
    jmp 1b
2:  lda #1
    jsr blocked
    bcs 5f
    inc px
    bne 1b
    inc px+1
    jmp 1b
5:  ldx #X_V28
    jsr negate
3:  lda py
    cmp target_y
    bne 4f
    lda py+1
    cmp target_y+1
    beq 7f
4:  lda py
    cmp target_y
    lda py+1
    sbc target_y+1
    bvc 9f
    eor #0x80
9:  bmi 2f
    lda #0xff           /* op */
    sta d_dy
    jsr step_y
    bcs 6f
    jsr up
    jmp 3b
2:  lda #1
    sta d_dy
    jsr step_y
    bcs 6f
    jsr down
    jmp 3b
6:  ldx #X_V2A
negate:
    sec
    lda #0
    sbc xrec,x
    sta xrec,x
    lda #0
    sbc xrec+1,x
    sta xrec+1,x
7:  rts
step_y:
    lda #0
    sta d_dx
    jmp free

.section ".data", "aw", @progbits
plan_at: .space 4
h_max: .byte 0
h_i: .byte 0
d_dx: .byte 0
d_dy: .byte 0
d_head: .byte 0
d_left: .byte 0

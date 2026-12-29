/* Viftens vind (motion.rs wind og wind_push) og regnestykkerne omkring den.
 * Musen er kmouse_x/y, styrken fan (tribe.s). Tabellerne staar paa REU $53900
 * (image.rs wind). v28/v2a er farten i 1/256 punkt; wv er et ord til at regne i.
 *
 * wind         A = hoejde over figuren: kraften dér (w_x, w_y, w_left, w_up)
 * wind_scaled  A = skift: s_x/s_y = (w >> A) & $3ff med fortegn
 * wind_push    Y = hoejde, A = skift: begge akser; A = skridtet vandret
 * wv_bias      wv += $80, naar wv < 0
 * wv_decay     wv -= wv >> 2
 * wv_step      A = (wv med bias) >> 8
 * wind_rise    v2a = decay(bias(wv)); py += v2a >> 8
 * add_px/add_py ligger i lib/move */
/* needs: lib/move */
.zeropage __rc6
.zeropage __rc7
.zeropage __rc8
.zeropage __rc9
.zeropage __rc10
.zeropage __rc11
.equ z0, __rc6
.equ z1, __rc7
.equ z2, __rc8
.equ z3, __rc9
.equ z4, __rc10
.equ z5, __rc11
.include "layout.inc"
.include "tribe.inc"

.equ REU_WIND, 0x53900

.section ".text", "ax", @progbits
.globl wind
wind:
    sta w_at
    lda #0
    sta w_x
    sta w_x+1
    sta w_y
    sta w_y+1
    /* dx = px - mus, dy = py - A - mus */
    sec
    lda px
    sbc kmouse_x
    sta w_dx
    lda px+1
    sbc kmouse_x+1
    sta w_dx+1
    sta w_left
    sec
    lda py
    sbc w_at
    sta w_dy
    lda py+1
    sbc #0
    sta w_dy+1
    sec
    lda w_dy
    sbc kmouse_y
    sta w_dy
    lda w_dy+1
    sbc kmouse_y+1
    sta w_dy+1
    sta w_up
    lda fan
    bne 1f
    rts                 /* uden styrke er begge akser 0 */
    /* |dx|, |dy| */
1:  ldx #0
    jsr absolute
    ldx #w_dy-w_dx
    jsr absolute
    /* square = dx*dx + dy*dy */
    lda w_dx
    ldx w_dx+1
    jsr square_in
    ldx #3
2:  lda m_p,x
    sta w_sq,x
    dex
    bpl 2b
    lda w_dy
    ldx w_dy+1
    jsr square_in
    clc
    ldx #0
    ldy #4
3:  lda w_sq,x
    adc m_p,x
    sta w_sq,x
    inx
    dey
    bne 3b
    jsr isqrt
    inc w_dist          /* dist + 1, square + 1 */
    bne 4f
    inc w_dist+1
4:  inc w_sq
    bne 5f
    inc w_sq+1
5:  /* vinklen: divu(|dy| << 8, dist) */
    lda #0
    sta d_n
    sta d_n+3
    lda w_dy
    sta d_n+1
    lda w_dy+1
    sta d_n+2
    lda w_dist
    ldx w_dist+1
    jsr divu
    lda #<(REU_WIND+0x100)
    clc
    adc d_n
    sta reu_addr
    lda #>(REU_WIND+0x100)
    adc #0
    ldy #1
    ldx #w_angle-w_buf
    jsr wfetch
    /* kraften: divu($1c264[fan], square) */
    lda fan
    asl
    asl
    sta reu_addr
    lda #>REU_WIND
    ldy #4
    ldx #d_n-w_buf
    jsr wfetch
    lda w_sq
    ldx w_sq+1
    jsr divu
    lda d_n
    sta w_force
    lda d_n+1
    sta w_force+1
    lda w_angle
    asl
    sta reu_addr
    lda #>(REU_WIND+0x300)
    adc #0
    ldy #2
    ldx #m_b-w_buf
    jsr wfetch
    jsr part
    sta w_x
    stx w_x+1
    lda w_angle
    asl
    sta reu_addr
    lda #>(REU_WIND+0x200)
    adc #0
    ldy #2
    ldx #m_b-w_buf
    jsr wfetch
    jsr part
    sta w_y
    stx w_y+1
    rts

/* A/X = (w_force * m_b) >> 6, de lave 16 bit */
part:
    lda w_force
    sta m_a
    lda w_force+1
    sta m_a+1
    jsr mul
    ldy #2
1:  asl m_p
    rol m_p+1
    rol m_p+2
    dey
    bne 1b
    lda m_p+1
    ldx m_p+2
    rts

/* Y byte fra REU $05xxxx (lav byte i reu_addr, side i A) til w_buf + X. */
wfetch:
    sta reu_addr+1
    lda #(REU_WIND >> 16)
    sta reu_addr+2
    txa
    clc
    adc #<w_buf
    sta reu_c64
    lda #>w_buf
    adc #0
    sta reu_c64+1
    sty reu_len
    lda #0
    sta reu_len+1
    lda #0x91
    sta reu_cmd
    jmp reu_transfer

/* w_dx+X = |w_dx+X| */
absolute:
    lda w_dx+1,x
    bpl 1f
    sec
    lda #0
    sbc w_dx,x
    sta w_dx,x
    lda #0
    sbc w_dx+1,x
    sta w_dx+1,x
1:  rts

/* m_p = (A/X)^2 */
square_in:
    sta m_a
    stx m_a+1
    sta m_b
    stx m_b+1
/* m_p = m_a * m_b (16 x 16 -> 32). __rc6-__rc11 er frie i kernens kald. */
mul:
    lda m_a
    sta z0
    lda m_a+1
    sta z1
    lda m_b+1
    lsr
    sta z3
    lda m_b
    ror
    sta z2
    ldx #16
    lda #0
    sta z4
1:  bcc 2f
    tay
    clc
    lda z4
    adc z0
    sta z4
    tya
    adc z1
2:  ror                 /* C: baaret, eller 0 naar der ikke blev lagt til */
    ror z4
    ror z3
    ror z2
    dex
    bne 1b
    sta m_p+3
    lda z4
    sta m_p+2
    lda z3
    sta m_p+1
    lda z2
    sta m_p
    rts

/* d_n = d_n / (A/X) som motion.rs divu: ved 0 eller for stor kvotient bliver
 * de lave 16 bit staaende. */
divu:
    sta z4
    stx z5
    ora z5
    beq 9f
    lda d_n+2
    cmp z4
    lda d_n+3
    sbc z5
    bcs 9f
    lda d_n
    sta z0
    lda d_n+1
    sta z1
    lda d_n+2
    sta z2
    lda d_n+3
    sta z3
    ldx #16
1:  asl z0
    rol z1
    rol z2
    rol z3
    bcs 2f
    lda z2
    cmp z4
    lda z3
    sbc z5
    bcc 3f
2:  lda z2
    sbc z4
    sta z2
    lda z3
    sbc z5
    sta z3
    inc z0
3:  dex
    bne 1b
    lda z0
    sta d_n
    lda z1
    sta d_n+1
9:  rts

/* w_dist = heltalsroden af w_sq (w_sq bevares). Afstande i en bane er under
 * 4096, saa resten kan ikke fylde mere end 16 bit; de oeverste byte, der er 0,
 * springes over. z0/z1 = resten, z2/z3 = 2 * roden */
isqrt:
    lda #0
    sta z0
    sta z1
    sta z2
    sta z3
    ldx #3
1:  lda w_sq,x
    bne 2f
    dex
    bpl 1b
    inx
2:  lda w_sq,x
    sta z4
    ldy #4
3:  asl z4
    rol z0
    rol z1
    asl z4
    rol z0
    rol z1
    asl z2
    rol z3
    /* resten - (2 * (2 * roden) + 1) */
    clc
    lda z0
    sbc z2
    sta z5
    lda z1
    sbc z3
    bcc 4f
    sta z1
    lda z5
    sta z0
    inc z2
    inc z2
4:  dey
    bne 3b
    dex
    bpl 2b
    lda z3
    lsr
    sta w_dist+1
    lda z2
    ror
    sta w_dist
    rts

.globl wind_scaled
wind_scaled:
    sta w_shift
    ldx #0
    lda w_left
    jsr scale
    ldx #2
    lda w_up
scale:
    sta w_neg
    lda w_x,x
    sta s_x,x
    lda w_x+1,x
    ldy w_shift
    beq 2f
1:  cmp #0x80
    ror
    ror s_x,x
    dey
    bne 1b
2:  and #3
    sta s_x+1,x
    bit w_neg
    bpl 3f
    sec
    lda #0
    sbc s_x,x
    sta s_x,x
    lda #0
    sbc s_x+1,x
    sta s_x+1,x
3:  rts

.globl wind_push
wind_push:
    pha
    tya
    jsr wind
    pla
    jsr wind_scaled
    /* v28 = decay(x + v28) */
    clc
    lda v28
    adc s_x
    sta wv
    lda v28+1
    adc s_x+1
    sta wv+1
    jsr wv_decay
    lda wv
    sta v28
    lda wv+1
    sta v28+1
    jsr wv_step
    sta push_dx
    jsr add_px
    clc
    lda v2a
    adc s_y
    sta wv
    lda v2a+1
    adc s_y+1
    sta wv+1
    jsr wv_decay
    lda wv
    sta v2a
    lda wv+1
    sta v2a+1
    jsr wv_step
    jsr add_py
    lda push_dx
    rts

.globl wv_bias
wv_bias:
    lda wv+1
    bpl 1f
    clc
    lda wv
    adc #0x80
    sta wv
    bcc 1f
    inc wv+1
1:  rts

.globl wv_decay
wv_decay:
    lda wv
    sta w_quarter
    lda wv+1
    cmp #0x80
    ror
    ror w_quarter
    cmp #0x80
    ror
    ror w_quarter
    sta w_quarter+1
    sec
    lda wv
    sbc w_quarter
    sta wv
    lda wv+1
    sbc w_quarter+1
    sta wv+1
    rts

.globl wv_step
wv_step:
    lda wv+1
    bpl 1f
    clc
    lda wv
    adc #0x80
    lda wv+1
    adc #0
1:  rts

.globl wind_rise
wind_rise:
    jsr wv_bias
    jsr wv_decay
    lda wv
    sta v2a
    lda wv+1
    sta v2a+1
    jmp add_py

.section ".data", "aw", @progbits
.globl w_x, w_y, w_left, w_up, s_x, s_y, wv
w_buf:
w_angle: .byte 0
d_n: .space 4
m_b: .space 2
m_a: .space 2
m_p: .space 4
w_x: .word 0
w_y: .word 0
s_x: .word 0
s_y: .word 0
w_dx: .word 0
w_dy: .word 0
w_left: .byte 0
w_up: .byte 0
w_at: .byte 0
w_sq: .space 4
w_dist: .word 0
w_force: .word 0
w_shift: .byte 0
w_neg: .byte 0
w_quarter: .word 0
push_dx: .byte 0
wv: .word 0

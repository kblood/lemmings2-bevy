/* Linjer og spidsen, der saetter sig (pc: sweep, strike). */
/* needs: lib/shot */
.include "layout.inc"
.include "tribe.inc"
.include "lib/shot.inc"

.section ".text.g.skud.line", "ax", @progbits
/* linjen (LX, LY) -> (LTX, LTY) */
.globl line_init
line_init:
    ldx #0
    jsr line_axis
    ldx #2
    jsr line_axis
    ldx #L_DX           /* flad: dy <= dx */
    ldy #L_DY
    jsr ge16
    lda #0
    rol
    sta l_flat
    beq 1f
    MOV L_LONG, L_DX
    MOV L_SHORT, L_DY
    jmp 2f
1:  MOV L_LONG, L_DY
    MOV L_SHORT, L_DX
2:  MOV L_N, L_LONG
    MOV L_E, L_LONG
    lsr sv+L_E+1
    ror sv+L_E
    rts
/* X = 0 (x) eller 2 (y): afstand og fortegn */
line_axis:
    stx l_k
    txa
    clc
    adc #L_DX
    tax
    adc #((LTX - L_DX) & 0xff)   /* C = 0 */
    tay
    jsr mov16
    lda l_k
    clc
    adc #LX
    tay
    jsr sub16
    lda sv+1,x
    sta l_low
    bpl 1f
    jsr neg16
1:  lda l_k
    clc
    adc #L_SX
    tax
    lda #1
    bit l_low
    bpl 2f
    lda #0xff
2:  jmp sets

/* et punkt videre; C=0, naar linjen er slut */
.globl line_step
line_step:
    lda sv+L_N
    ora sv+L_N+1
    bne 1f
    clc
    rts
1:  ADDI L_N, -1
    lda #0              /* hovedaksen */
    ldx l_flat
    bne 3f
    lda #2
3:  sta l_k
    jsr line_move
    SUB L_E, L_SHORT
    lda sv+L_E+1
    bpl 5f
    lda l_k
    eor #2
    sta l_k
    jsr line_move
    ADD L_E, L_LONG
5:  sec
    rts
/* aksen l_k: et punkt frem */
line_move:
    lda l_k
    clc
    adc #LX
    tax
    adc #(L_SX - LX)
    tay
    jmp add16

/* fast jord i (LX + A, LY + Y)? A, Y >= -128 */
.globl at_line
at_line:
    sty l_low
    ldx #T0
    ldy #LX
    pha
    jsr mov16
    pla
    jsr adds
    ldx #T1
    ldy #LY
    jsr mov16
    lda l_low
    jsr adds
    PUT T0, T1
    jmp solid_at

/* Linjen (LX, LY) -> (LTX, LTY). C=1: ramt; (LFX, LFY) = sidste frie punkt. */
.globl sweep
sweep:
    jsr line_init
1:  jsr line_step
    bcc 6f
    lda #0
    tay
    jsr at_line
    sta l_hit
    bne 2f
    lda #0
    ldy #0xff
    jsr at_line
    beq 1b
    ADDI LY, -1         /* kun den oeverste: et punkt op */
2:  MOV LFX, LX
    MOV LFY, LY
    MOV T0, L_E         /* bagud: e - long + short >= 0 */
    SUB T0, L_LONG
    ADD T0, L_SHORT
    lda l_flat
    beq 3f
    SUB LFX, L_SX
    lda sv+T0+1
    bmi 5f
    SUB LFY, L_SY
    jmp 5f
3:  SUB LFY, L_SY
    lda sv+T0+1
    bmi 5f
    SUB LFX, L_SX
5:  sec
    rts
6:  MOV LFX, LX
    MOV LFY, LY
    clc
    rts

/* Spidsen (tabel t_tab) flyttes; C=1: den sidder fast. Resultatet i
 * (LFX, LFY): granaten det frie punkt, ellers billedets hjoerne (pc strike). */
.section ".text.g.skud.strike", "ax", @progbits
.globl strike
strike:
    MOV AR_X, S_X
    MOV AR_Y, S_Y
    lda sv+S_DIR
    jsr around
    MOV LTX, AR_X
    MOV LTY, AR_Y
    MOV LX, S_TX
    MOV LY, S_TY
    jsr sweep
    bcs 1f
    MOV S_TX, LX
    MOV S_TY, LY
    clc
    rts
1:  lda #0
    sta sv+S_MOV
    lda t_tab
    cmp #0xc6
    beq 2f
    MOV AR_X, LFX
    MOV AR_Y, LFY
    lda sv+S_DIR
    clc
    adc #0x10
    and #0x1f
    jsr around
    MOV S_X, AR_X
    MOV S_Y, AR_Y
    MOV LFX, AR_X
    MOV LFY, AR_Y
    ADDI LFX, -7
    ADDI LFY, -7
2:  sec
    rts

.section ".data.line", "aw", @progbits
.globl l_flat
l_flat: .byte 0
l_low: .byte 0
l_hit: .byte 0
l_k: .byte 0

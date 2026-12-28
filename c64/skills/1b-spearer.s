/* Spydkasteren ($7840, lib/throws) og hans snurretop (pc run_spinner). */
/* needs: lib/throws, lib/strike */
.include "layout.inc"
.include "tribe.inc"
.include "lib/shot.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x1b
    .word step1b, enter1b
.section ".ovl.init", "a", @progbits
    .word spinner_init

.section ".text", "ax", @progbits
enter1b:
    ldx #0
    jmp enter_throw
step1b:
    lda #0
    jmp throws
spinner_init:
    lda #<throw_spinner
    sta spin_vec
    lda #>throw_spinner
    sta spin_vec+1
    lda #<run_spinner
    sta shot_run
    lda #>run_spinner
    sta shot_run+1
    rts

/* A = post (holdt): kast snurretoppen; C=1: ikke plads */
.section ".text.throwspin", "ax", @progbits
throw_spinner:
    jsr load_shot
    MOV LX, S_TX
    MOV LY, S_TY
    jsr spinner_tip
    jsr throw_tip
    PUT AR_X, AR_Y
    jsr solid_at
    bne 1f
    lda #4
    sta sv+S_MOV
    jsr store_shot
    clc
    rts
1:  MOV S_TX, LX            /* spidsen er uroert */
    MOV S_TY, LY
    lda #0
    sta sv+S_MOV
    jsr store_shot
    sec
    rts
spinner_tip:
    lda #0xa6               /* tabellen $40a6 */
    sta t_tab
    lda #0x40
    sta t_tab+1
    rts

.section ".text.spinner", "ax", @progbits
run_spinner:
    jsr fly_turn
    bcc 9f
    jsr spinner_tip
    jsr strike
    bcc 9f
    lda sv+S_DIR
    and #15
    clc
    adc #IMG_SPINNER
    jmp plant
9:  rts

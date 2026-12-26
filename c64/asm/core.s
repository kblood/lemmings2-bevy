/* PLAN-C64 runde 66/70: M1-kerne for den haandskrevne 6502 walk-core.
 * Milepael M1: deterministisk walk-only paa Classic-bane 0 med paritet
 * mod PC-referencen (0x27c2936e ved pass 999, guldfil med metrics).
 *
 * Spejler l2-sim/src/game.rs pass(): 4x clock, release, run_ticks.
 * Data: lemmingposter i RAM (60 x 16 byte), indgange laeses fra REU
 * (ENTRANCES-regionen) med 4-byte FETCH pr. release; Mem-termin laeses
 * senere af run_ticks (M1 step 2).
 *
 * ABI: llvm-mos; 16-bit veraerier i A (low) / X (high) ved behov.
 * Parametre og tilstand ligger i .bss-blokken core_state.
 */

.include "layout.inc"

/* ---- core_state layout (offsetter) ---- */
.equ ST_REFRESHES, 0      /* i16 */
.equ ST_SECONDS,   2      /* u8 + padding */
.equ ST_MINUTES,   3      /* u8 */
.equ ST_RELEASE_IN,4      /* i16 */
.equ ST_NEXT_ENT,  6      /* u8 index */
.equ ST_COUNT,     8      /* u16 aktive+brugte poster */
.equ ST_TOTAL,     10     /* u16 */
.equ ST_RATE,      12     /* u16 release_rate */
.equ ST_ENTRANCES, 14     /* u16 antal indgange */
.equ ST_STATE,     16     /* 0 = koerer, 1 = over */
.equ ST_SIZE,      18

/* Lemming-record: 16 byte: x(i16) y(i16) dir(i16) state(i16) frame(i16)
 * + 6 reserveret byte (v2c m.v. i seneste milepaele). */
.equ LEM_SIZE, 16
.equ LEM_X, 0
.equ LEM_Y, 2
.equ LEM_DIR, 4
.equ LEM_STATE, 6
.equ LEM_FRAME, 8

.section ".text", "ax", @progbits

.globl core_init
core_init:
    sei
    lda #0
    ldx #ST_SIZE
clr_loop:
    sta core_state, x
    dex
    bne clr_loop
    /* Defaulter: seconds=45? Nul stillet; C'et sætter rate/total/entrances
     * via core_set_params foerste pass. */
    cli
    rts

/* C-kaldbar: saetter parametre: (rate, total, entrances) i A/ X-par. */
.globl core_set_params
core_set_params:
    /* ind: A/X = rate, Y? llvm-mos cdecl: stack... vi bruger i stedet
     * direkte write af C via symbolerne herunder. */
    rts

/* Eet logisk pass (uden run_ticks indtil step 2). */
.globl core_pass
core_pass:
    lda core_state + ST_STATE
    bne pass_over
    /* 4x clock */
    ldx #4
clock_loop:
    jsr clock_one
    dex
    bne clock_loop
    jsr release_one
    /* TODO M1 step 2: run_ticks (walk/fald/landing) */
pass_over:
    rts

clock_one:
    lda core_state + ST_REFRESHES
    sec
    sbc #1
    sta core_state + ST_REFRESHES
    bpl clock_ret              /* >= 0: færdig */
    lda #50                     /* SECOND */
    sta core_state + ST_REFRESHES
    /* seconds-- */
    lda core_state + ST_SECONDS
    sec
    sbc #1
    bne sec_ok
    lda #59
sec_ok:
    sta core_state + ST_SECONDS
    bne clock_ret
    /* minutes-- */
    lda core_state + ST_MINUTES
    sec
    sbc #1
    bne min_ok
    lda #0
    sta core_state + ST_MINUTES
    lda #0
    sta core_state + ST_SECONDS
min_ok:
    sta core_state + ST_MINUTES
clock_ret:
    rts

/* Release: spejler game.rs release(). */
release_one:
    lda core_state + ST_COUNT
    cmp core_state + ST_TOTAL
    bcc rel_go                  /* lems.len() < total */
    jmp rel_ret
rel_go:
    lda core_state + ST_RELEASE_IN
    sec
    sbc #1
    sta core_state + ST_RELEASE_IN
    bmi rel_go2
    jmp rel_ret
rel_go2:
    /* release_in = 21 - rate */
    lda #21
    sec
    sbc core_state + ST_RATE
    sta core_state + ST_RELEASE_IN
    /* e = ENTRANCES + next*8 (24-bit; next er u8) */
    lda core_state + ST_NEXT_ENT
    sta t_lo
    lda #0
    sta t_hi
    asl t_lo
    rol t_hi
    asl t_lo
    rol t_hi
    asl t_lo
    rol t_hi
    lda t_lo
    clc
    adc #<ENTRANCES
    sta reu_addr
    lda t_hi
    adc #>ENTRANCES
    sta reu_addr + 1
    lda #0
    adc #$01
    sta reu_addr + 2
    /* FETCH 4 byte til buf */
    lda #0x91
    sta reu_cmd
    lda #<rel_buf
    sta reu_c64
    lda #>rel_buf
    sta reu_c64 + 1
    lda #4
    sta reu_len
    lda #0
    sta reu_len + 1
    jsr reu_transfer
    /* next++ med wrap */
    inc core_state + ST_NEXT_ENT
    lda core_state + ST_NEXT_ENT
    cmp core_state + ST_ENTRANCES
    bne rel_wrap_ret
    lda #0
    sta core_state + ST_NEXT_ENT
rel_wrap_ret:
    /* add_lemming(w(rel_buf), w(rel_buf+2)) */
    lda core_state + ST_COUNT
    asl
    asl
    asl
    asl                         /* count*16 */
    tax
    lda rel_buf
    sta lems, x
    lda rel_buf + 2
    sta lems + 2, x
    lda #1
    sta lems + LEM_DIR, x
    lda #0
    sta lems + LEM_STATE, x
    sta lems + LEM_FRAME, x
    inc core_state + ST_COUNT
rel_ret:
    rts

.section ".bss", "aw", @nobits
.globl core_state
core_state:
    .space ST_SIZE
.globl lems
lems:
    .space 60 * LEM_SIZE
rel_buf:
    .space 4
t_lo:
    .space 1
t_hi:
    .space 1
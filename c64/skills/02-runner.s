/* Loeber ($4f62, states_a.rs 2): to skridt, og der roeres ved ting efter det
 * foerste. Evnen er permanent; kun en gaaende begynder at loebe straks. */
/* needs: lib/run */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x02
    .word step02, enter02

.section ".text", "ax", @progbits
enter02:
    lda assigned
    beq 2f
    ldy #1
    jsr grant
    lda ent_ok
    beq 9f
    lda state
    bne 9f
2:  lda abilities
    ora #1
    sta abilities
    lda #2
    jmp load_anim
9:  rts

step02:
    jsr advance_frame
    ldx #3
1:  lda px,x
    sta start,x
    dex
    bpl 1b
    jsr run_step
    bcs 9f
    ldx #3
2:  lda px,x
    sta mid,x
    dex
    bpl 2b
    jsr contact
    lda gone
    bne 3f
    ldx #3
4:  lda mid,x
    sta px,x
    dex
    bpl 4b
    lda state
    cmp #2
    bne 9f
    jsr run_step
9:  rts
    /* vaek: pc'en gemmer ikke trinnets position */
3:  ldx #3
5:  lda start,x
    sta px,x
    dex
    bpl 5b
    rts

.section ".data", "aw", @progbits
start: .space 4
mid: .space 4

/* Art 10: kontakten. Resten af objekterne staar i objects.s. */
/* kun: 10 */
/* needs: common/objects */
.include "layout.inc"
.include "tribe.inc"
.equ OBJ_BASE, 0xa8fc       /* OBJECTS' lave ord */
.equ REU_SWITCHES, 0x48b98  /* mem.rs SWITCHES i REU'en, 32 lange ord */
.section ".ovl.states", "a", @progbits
    .byte 0x82
    .word step82, load_anim
.globl press_switch

.section ".text", "ax", @progbits
/* art 10: figuren traekker i haandtaget, og objektet i kontaktens plads
 * slaas til eller fra (contact.rs press_switch) */
press_switch:
    lda orec+8          /* a+2: kontakten er i gang */
    ora orec+9
    bne 0f
    lda #0x82
    jsr enter_state
    lda ent_ok
    bne 1f
0:  rts
1:
    lda #0xff
    sta orec+9
    lda #8
    ldy #2
    jsr store_obj
    /* figuren husker a = posten + 6 (pc long28) */
    clc
    lda obj
    adc #<(OBJ_BASE+6)
    sta v2a
    lda obj+1
    adc #>(OBJ_BASE+6)
    sta v2a+1
    lda #1
    adc #0
    sta v28
    lda #0
    sta v28+1
    lda orec+6          /* pladsens nummer * 4 */
    asl
    asl
    clc
    adc #<REU_SWITCHES
    sta reu_addr
    lda #>REU_SWITCHES
    adc #0
    sta reu_addr+1
    lda #(REU_SWITCHES >> 16)
    sta reu_addr+2
    lda #<lbuf
    sta reu_c64
    lda #>lbuf
    sta reu_c64+1
    lda #4
    sta reu_len
    lda #0
    sta reu_len+1
    lda #0x91
    sta reu_cmd
    jsr reu_transfer
    lda lbuf
    ora lbuf+1
    ora lbuf+2
    ora lbuf+3
    beq 9f
    sec
    lda lbuf+2
    sbc #<OBJ_BASE
    sta obj
    lda lbuf+3
    sbc #>OBJ_BASE
    sta obj+1
    jsr fetch_obj
    lda orec+6
    eor #0xff
    sta orec+6
    lda orec+7
    eor #0xff
    sta orec+7
    lda #6
    ldy #2
    jsr store_obj
    /* foerste dels billede: ordet paa +$0e (fra) eller +$10 (til) */
    ldx #0x0e
    lda orec+6
    ora orec+7
    beq 1f
    ldx #0x10
1:  lda orec,x
    sta orec+0x1a
    lda orec+1,x
    sta orec+0x1b
    lda #0
    sta orec+0x1c
    sta orec+0x1d
    lda #1
    sta redraw_dirty
    lda #0x2a
    jsr snd
    lda #0x1a
    ldy #4
    jmp store_obj
9:  rts

/* kontakten slipper efter fire billeder */
step82:
    inc frame
    lda frame
    and #3
    sta frame
    bne 9f
    clc                 /* a+2 = 0 */
    lda v2a
    adc #<(2-OBJ_BASE)
    sta obj
    lda v2a+1
    adc #>(2-OBJ_BASE)
    sta obj+1
    lda #0
    sta orec
    sta orec+1
    ldy #2
    jsr store_obj
    jsr beside
    jmp enter_walk
9:  rts

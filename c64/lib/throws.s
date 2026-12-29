/* Kasteren (0x10) og spydkasteren (0x1b) (pc states_b.rs throws, enter.rs):
 * fra stedet eller efter tilloeb (loebere). v26: skuddets post, v2a: 0 med
 * tilloeb, v28: loebeomgange tilbage. */
/* needs: lib/shot, lib/run */
.include "layout.inc"
.include "tribe.inc"
.include "lib/shot.inc"

.section ".text.hold", "ax", @progbits
/* indgangen: A = tilstanden, X = skuddets art (1 bold, 0 snurretop) */
.globl enter_throw
enter_throw:
    sta e_state
    stx e_type
    jsr free_shot
    bcc 1f
    lda #0
    sta ent_ok
    rts
1:  sta v26
    ldx #0
    stx v26+1
    ldx e_type
    jsr hold_shot           /* A = posten */
    lda v26
    asl
    asl
    asl
    asl
    asl
    tax
    lda e_type
    beq 2f
    lda #0                  /* bolden: retning 0, fart = figurens */
    sta shots+S_DIR,x
    sta shots+S_DIR+1,x
    lda dir
    sta shots+S_SPD,x
    lda dir+1
    sta shots+S_SPD+1,x
2:  lda e_state
    jsr load_anim           /* holdt den et i forvejen, slippes det nye som paa pc'en */
    lda stat
    ora #8
    sta stat
    lda #1
    sta v2a
    lda #0
    sta v2a+1
    lda abilities
    and #1
    beq 3f
    lda #0
    sta v2a
    sta v28+1
    sta frame+1
    lda #0x15
    sta frame
    lda #3
    sta v28
3:  rts

.section ".text.throws", "ax", @progbits
/* A = 1: bold, 0: snurretop */
.globl throws
throws:
    sta stone
    /* snurretoppens retning skrives hver omgang, ogsaa naar den er kastet og
     * posten er blevet en andens (saa skifter hans pil spids) */
    tax
    bne 2f
    lda v26
    .rept 5
    asl
    .endr
    tax
    lda #15
    bit dir+1
    bpl 1f
    lda #1
1:  sta shots+S_DIR,x
    lda #0
    sta shots+S_DIR+1,x
2:
    lda #13
    sta t_at_frame
    lda #0x15
    sta t_end
    inc frame
    lda v2a
    ora v2a+1
    sta running             /* 0 = med tilloeb */
    bne 2f
    lda #0x1a
    sta t_at_frame
    lda #0x28
    sta t_end
    lda frame
    cmp #0x19
    bne 2f
    dec v28
    beq 2f
    lda #0x15
    sta frame
2:  lda frame
    cmp t_at_frame
    bne 4f
    lda stat
    and #0xf7
    sta stat
    /* kastet: (x-4, y-6) fart 6/5 og -5; snurretop (x-1, y-8) 7/6 og -4 */
    lda stone
    beq 5f
    lda #(-4 & 0xff)
    ldy #(-6 & 0xff)
    jsr point
    lda #5
    ldx #(-5 & 0xff)
    bne 6f
5:  lda #(-1 & 0xff)
    ldy #(-8 & 0xff)
    jsr point
    lda #6
    ldx #(-4 & 0xff)
6:  ldy running
    bne 7f
    clc
    adc #1
7:  bit dir+1
    bpl 8f
    eor #0xff
    clc
    adc #1
8:  jsr throw_speed
    jsr hand
    lda stone
    beq 9f
    lda v26
    jmp call_ball
9:  lda v26
    jsr call_spin
    bcc 3f
    jmp walk_on
3:  rts
4:  lda running
    bne 1f
    lda frame
    cmp #0x1a
    bcs 1f
    jsr run_along
    bcs 3b
    lda v26
    jsr drop_shot
    jmp walk_on
1:  jsr probe
    bne 2f
    lda running
    beq 1f
    lda frame
    cmp #13
    bcs 1f
    jsr let_go
1:  lda #0x40
    jmp enter_state
2:  lda frame
    cmp t_end
    bcc 3f
walk_on:
    lda #0
    jmp enter_state
3:  rts
/* slip skuddet, hvis det stadig holdes */
let_go:
    lda v26
    asl
    asl
    asl
    asl
    asl
    tax
    lda shots+S_MOV,x
    cmp #1
    bne 1f
    lda v26
    jmp drop_shot
1:  rts

/* PC run_along: to loeberskridt med kontakt imellem. C=0: stoppet. */
.section ".text.along", "ax", @progbits
run_along:
    ldx tick_index
    lda stale_dx,x
    sta keep_stale
    lda #0
    sta stale_dx,x
    lda state
    sta at_state
    jsr run_step
    bcs stopped
    ldx #3
1:  lda px,x
    sta at_pos,x
    dex
    bpl 1b
    jsr contact
    ldx #3
2:  lda at_pos,x
    sta px,x
    dex
    bpl 2b
    lda gone
    bne ran
    lda state
    cmp at_state
    bne ran
    jsr run_step
    bcs stopped
ran:
    jsr put_stale
    sec
    rts
stopped:
    jsr put_stale
    clc
    rts
put_stale:
    ldx tick_index
    lda keep_stale
    sta stale_dx,x
    rts

/* i .data: vektorerne overlever, at koden hentes igen (lib/seg) */
.section ".data.vec", "aw", @progbits
call_ball:
    .byte 0x4c
ball_vec: .word shot_rts     /* skills/10 og 1b saetter deres kast */
call_spin:
    .byte 0x4c
spin_vec: .word shot_rts

.section ".data.throws", "aw", @progbits
.balign 2
.globl ball_vec, spin_vec
e_state: .byte 0
e_type: .byte 0
stone: .byte 0
running: .byte 0
t_at_frame: .byte 0
t_end: .byte 0
keep_stale: .byte 0
at_state: .byte 0
at_pos: .space 4, 0

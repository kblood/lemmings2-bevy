/* Klippeklatrer ($8f8c, states_b.rs climb_rock): foelger vaeggens haeldning.
 * v28 = haeldningen (-1..2). Evnen er permanent; tilstanden kommer af gang og
 * loeb mod en vaeg.
 *
 * Mister den vaeggen (0x7d) uden noget under sig, falder den med pc'ens gamle
 * jordpeger: stedet, hvor den sidst gik, loeb eller faldt, gemt i xrec 13/14
 * (leave_ptr), naar den faar en anden tilstand. */
/* needs: lib/column lib/slide */
.include "layout.inc"
.include "tribe.inc"

.equ ptr_x, xrec + 13
.equ ptr_y, xrec + 14
.equ ptr_odd, xrec + 15       /* loebet ud over en kant (lib/run) */

.section ".ovl.states", "a", @progbits
    .byte 0x2a
    .word step2a, enter2a
    .byte 0x7d
    .word 0, enter7d
    .byte 0x40
    .word step40, 0

.section ".ovl.init", "a", @progbits
    .word ptr_init

.weak leave_shot                /* lib/shot.s kalder selv leave_ptr */
.section ".text.ptrinit", "ax", @progbits
ptr_init:
    lda #>leave_shot
    bne 1f
    lda #<leave_ptr
    sta hook_leave
    lda #>leave_ptr
    sta hook_leave+1
1:  rts

/* .data: bliver i RAM. Bevarer Y. */
.section ".data.leaveptr", "aw", @progbits
.globl leave_ptr
leave_ptr:
    lda anim_index          /* den nye: faldet faar en frisk peger */
    cmp #0x40
    bne 2f
    lda #0
    sta ptr_odd
2:  lda state
    beq 1f
    cmp #2
    beq 1f
    cmp #0x40
    bne 9f
    lda ptr_odd
    bne 9f
1:  lda #0
    sta ptr_odd
    ldx tick_index
    clc
    lda px
    adc stale_dx,x
    sta ptr_x
    clc
    lda py
    adc stale_dy,x
    sta ptr_y
9:  rts
/* En loeber, der sprang ud over en kant, faar en peger ind i programmet (step.rs
 * run_step). Falder den med den, lander den paa det foerste punkt: ordet dér
 * rammer paa alle baner med klippeklatrere. */
step40:
    lda ptr_odd
    bne 1f
    jmp fall_step
1:  inc frame
    lda frame
    and #3
    sta frame
    inc fall
    bne 2f
    inc fall+1
2:  inc py
    bne 3f
    inc py+1
3:  jmp fall_land

.section ".text", "ax", @progbits
enter2a:
    lda assigned
    beq 1f
    ldy #0x20
    jmp grant
    /* vaeg bagved: vend bare om og bliv */
1:  lda #1
    bit dir+1
    bmi 3f
    lda #(-1 & 0xff)
3:  ldy #0xff
    ldx #6
    jsr column
    beq 4f
    jsr back_one
    /* en loebers peger bliver staaende en kolonne foran */
    lda state
    cmp #2
    bne 7f
    ldx tick_index
    clc
    lda stale_dx,x
    adc dir
    sta stale_dx,x
7:  jmp reverse
4:  lda state
    pha
    lda #0x2a
    jsr load_anim
    pla
    bne 5f
    sec                 /* gaaende staar jordpegeren et skridt tilbage */
    lda px
    sbc dir
    sta ptr_x
5:  lda #0
    sta v28
    sta v28+1
    lda #(-10 & 0xff)
    bit dir+1
    bpl 8f
    lda #(-5 & 0xff)
8:  sta hot_x
    rts

/* pc 0x7d: ned til foerste faste punkt, hoejst 4; ingen: fald */
enter7d:
    lda #4
    sta left
1:  jsr probe
    bne 2f
    jsr down
    dec left
    bne 1b
    lda ptr_odd
    pha
    lda #0x40
    jsr load_anim
    pla
    sta ptr_odd
    ldx tick_index
    sec
    lda ptr_x
    sbc px
    sta stale_dx,x
    sec
    lda ptr_y
    sbc py
    sta stale_dy,x
    rts
2:  lda #0x7d
    jmp load_anim

/* NE = vaeg i (px + A*dir, py) */
wall:
    ldy #0
    jsr point_dir
    jmp solid_at

step2a:
    inc frame
    lda frame
    cmp #0x10
    beq 1f
    cmp #0x20
    beq 1f
    cmp #0x30
    beq 1f
    cmp #0x40
    bne 2f
1:  sec
    sbc #0x10
    sta frame
2:  and #1
    beq 9f
    lda frame
    cmp #0x20
    bcc 3f
    cmp #0x30
    bcs 3f
    and #3
    cmp #3
    bne 9f
3:  sec
    lda py
    sbc #9
    sta py
    bcs 4f
    dec py+1
4:  lda #(-1 & 0xff)
    jsr wall
    beq 6f
    /* vaeggen gaar udad */
    lda #(-2 & 0xff)
    jsr wall
    bne 5f
    lda #(-1 & 0xff)
    ldx #1
    jmp lean_it
5:  lda #(-3 & 0xff)
    jsr wall
    bne off
    lda #(-2 & 0xff)
    ldx #2
    jmp lean_it
6:  lda #0
    jsr wall
    beq 7f
    lda #0
    tax
    jmp lean_it
7:  lda #1
    jsr wall
    beq 8f
    lda #1
    ldx #(-1 & 0xff)
    jmp lean_it
8:  inc py
    bne 1f
    inc py+1
1:  lda #0x7d
    jmp enter_state
9:  rts
    /* slipper: to tilbage, ti ned */
off:
    jsr back_one
    jsr back_one
ten_down:
    clc
    lda py
    adc #10
    sta py
    bcc 1f
    inc py+1
1:  lda #0x84
    jmp enter_state

/* A = dx (flytning i figurens retning), X = haeldning */
lean_it:
    sta dx
    stx lean
    ldy #0
    jsr point_dir
    lda t_x
    sta px
    lda t_x+1
    sta px+1
    clc
    lda lean
    adc v28             /* -1..2 + -1..2 */
    sta sum
    bmi 2f
    cmp #3
    bcs ten_down
    bcc 3f
2:  cmp #(-1 & 0xff)
    bcs 3f
    inc py
    bne 1f
    inc py+1
1:  lda #0x7d
    jmp enter_state
3:  lda lean
    sta v28
    ldx #0
    cmp #0x80
    bcc 4f
    dex
4:  stx v28+1
    clc
    lda py
    adc #8
    sta py
    bcc 5f
    inc py+1
5:  lda #(-10 & 0xff)
    bit dir+1
    bpl 6f
    lda #(-5 & 0xff)
6:  sta hot_x
    /* frame = (frame & 15) + (sum < 0 ? 3 : sum) * 16 */
    lda sum
    bpl 7f
    lda #3
7:  asl
    asl
    asl
    asl
    sta sum
    lda frame
    and #15
    clc
    adc sum
    sta frame
    lda #0
    sta frame+1
    rts

.section ".data", "aw", @progbits
left: .byte 0
dx: .byte 0
lean: .byte 0
sum: .byte 0

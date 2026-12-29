/* Pc'ens jordpeger for klatrerne (0x12) og klippeklatreren (0x2a). Mister de
 * vaeggen (0x7d) uden noget under sig, falder de med den gamle peger: stedet,
 * hvor de sidst gik, loeb eller faldt, gemt i xrec 13/14 (leave_ptr), naar en
 * figur faar en anden tilstand. */
.include "layout.inc"
.include "tribe.inc"

.equ ptr_x, xrec + 13
.equ ptr_y, xrec + 14
.equ ptr_odd, xrec + 15       /* loebet ud over en kant (lib/run) */

.section ".ovl.states", "a", @progbits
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
    lda state               /* gaaende mod en vaeg (0x12, 0x2a): et skridt tilbage */
    bne 9f
    lda anim_index
    cmp #0x2a
    beq 3f
    cmp #0x12
    bne 9f
3:  sec
    lda ptr_x
    sbc dir
    sta ptr_x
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

.section ".data", "aw", @progbits
left: .byte 0

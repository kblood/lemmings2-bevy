/* Loebet: pc'ens follow_ground og run_step (step.rs, $4fac). Bruges af
 * loeberen og stangspringeren (og senere kasterne).
 *
 * follow_ground  et punkt frem og foelg jorden, hoejst 4 op og 3 ned.
 *                A = 0: paa jorden, 1: en vaeg, 2: ingen jord.
 * run_step       et halvt loeberskridt. C = 1: figuren gjorde noget andet.
 *
 * Proeverne foelger pc'ens jordpeger: kolonnen er px + stale_dx, som kun er
 * forskellig fra px, naar klippeklatreren blev afvist undervejs.
 * Loeber den ud over en kant, springer den: jumperen skal med. */
/* needs: skills/01-jumper */
.include "layout.inc"
.include "tribe.inc"

.section ".text.run", "ax", @progbits
/* NE = fast jord i (pegerens kolonne, py + A) */
rsolid:
    tay
    ldx tick_index
    lda stale_dx,x
    jsr point
    jmp solid_at

.globl follow_ground
follow_ground:
    jsr beside
    lda #0xff
    jsr rsolid
    beq 3f
    lda #0xfe           /* k = -2 .. -5: foerste frie punkt */
1:  sta probe_dy
    jsr rsolid
    beq 2f
    dec probe_dy
    lda probe_dy
    cmp #0xfa
    bne 1b
    lda #1
    rts
2:  inc probe_dy        /* op = k - 1 */
    clc
    lda py
    adc probe_dy
    sta py
    lda py+1
    adc #0xff
    sta py+1
    lda #0
    rts
3:  lda #0              /* k = 0 .. 3: foerste faste punkt nedad */
4:  sta probe_dy
    jsr rsolid
    bne 5f
    inc probe_dy
    lda probe_dy
    cmp #4
    bne 4b
    lda #2
    rts
5:  clc
    lda py
    adc probe_dy
    sta py
    bcc 6f
    inc py+1
6:  lda #0
    rts

.globl run_step
run_step:
    jsr follow_ground
    tax
    bne 1f
    sta turned
    clc
    rts
1:  cpx #1
    beq run_wall
    /* ingen jord: 3 ned; rutschebane eller et hop ud over kanten */
    clc
    lda py
    adc #3
    sta py
    bcc 2f
    inc py+1
2:  lda abilities
    and #0x10
    beq 3f
    lda #0x29
    bne run_enter
3:  sec                 /* pc'ens jordpeger er her skrald, der altid er fast jord: */
    lda px              /* kanten, den loeb ud over (tribe.s e_climb) */
    sbc dir
    jsr keep_at
    lda #1
    jsr load_anim
    lda #1
    sta frame
    lda #4
    sta v2e
    lda #0
    sta frame+1
    sta v2e+1
    sec
    lda py
    sbc #4
    sta py
    bcs 4f
    dec py+1
4:  lda #2
    bit dir+1
    bpl 5f
    lda #(-2 & 0xff)
5:  ldx #0
    jsr set_velocity
    sec
    rts
run_wall:
    lda abilities
    and #0x20
    beq 1f
    lda #0x2a
    bne run_enter
1:  lda abilities
    and #8
    beq 2f
    jsr keep_ptr
    lda #0x12
    bne run_enter
2:  lda turned
    beq 3f
    lda #0x6b
    bne run_enter
3:  lda #0xff
    sta turned
    jsr reverse
    sec
    rts
run_enter:
    jsr enter_state
    sec
    rts

.section ".data", "aw", @progbits
probe_dy: .byte 0

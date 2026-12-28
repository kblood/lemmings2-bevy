/* Flugt, i kernen, saa den ikke fylder i hver stammes overlay (pc: set_velocity, fly, travel og slaegtninge; motion.rs, step.rs,
 * surface.rs) og tilstand 0x41, kastet eller i hurtigt fald.
 *
 * v28/v2a = farten (-8..8), v2c = to taellere (hoej: vandret bremse, lav:
 * tyngden). Gyngerne (catch) er ikke flyttet.
 *
 * set_velocity  A = vx, X = vy (fortegnsbytes, begraenses til -8..8); fall = 0
 * set_throw     A = nummer: en af pc'ens faerdige kast (v28, v2a, v2c)
 * play          A/X = billedliste: naeste billede, det sidste gentages (v2e)
 * fly_on        A = hovedhoejde: et trins flugt mod maalet; C = ramt, A = 1
 *               (gulv), hovedhoejden (vaeg) eller $ff (loft)
 * fly_low       det samme en pixel over jorden
 * finds_ground, bounce, bump_head, land, land_hard, crash, skilled
 */
.include "layout.inc"
.include "tribe.inc"

.section ".text.kern", "ax", @progbits
/* A -> -8..8 som 16 bit i A (lav) / Y (hoej) */
clamp8:
    ldy #0
    cmp #0x80
    bcs 2f
    cmp #9
    bcc 1f
    lda #8
1:  rts
2:  cmp #0xf8
    bcs 3f
    lda #0xf8
3:  ldy #0xff
    rts

.globl step41, set_velocity
set_velocity:
    stx fl_vy
    jsr clamp8
    sta v28
    sty v28+1
    lda fl_vy
    jsr clamp8
    sta v2a
    sty v2a+1
    jsr gravity
    sta v2c
    lda #7
    sta v2c+1
    lda #0
    sta fall
    sta fall+1
    rts

/* A = tyngdetaellerens start: program $4012 + |v2a| */
gravity:
    lda v2a
    bpl 1f
    eor #0xff
    clc
    adc #1
1:  clc
    adc #<0x4012
    ldx #>0x4012
    bcc 2f
    inx
2:  ldy #1
    jsr prog_fetch
    lda prog_buf
    rts

.globl set_throw
set_throw:
    sta fl_vy
    asl
    adc fl_vy
    asl
    sta reu_addr
    lda #>REU_THROWS
    sta reu_addr+1
    lda #(REU_THROWS >> 16)
    sta reu_addr+2
    lda #<prog_buf
    sta reu_c64
    lda #>prog_buf
    sta reu_c64+1
    lda #6
    sta reu_len
    lda #0
    sta reu_len+1
    lda #0x91
    sta reu_cmd
    jsr reu_transfer
    lda prog_buf+1
    sta v28
    lda prog_buf
    sta v28+1
    lda prog_buf+3
    sta v2a
    lda prog_buf+2
    sta v2a+1
    lda prog_buf+5
    sta v2c
    lda prog_buf+4
    sta v2c+1
    rts

.globl play
play:
    sta fl_table
    stx fl_table+1
    clc
    lda v2e
    adc #1
    sta fl_n
    jsr table_byte
    bpl 1f
    lda v2e            /* listen er slut: bliv ved den sidste */
    sta fl_n
1:  lda fl_n
    sta v2e
    lda #0
    sta v2e+1
    jsr table_byte
    sta frame
    ldx #0
    cmp #0x80
    bcc 2f
    dex
2:  stx frame+1
    rts
/* A = billedlistens byte nr. fl_n (N = negativ) */
table_byte:
    clc
    lda fl_table
    adc fl_n
    ldx fl_table+1
    bcc 1f
    inx
1:  ldy #1
    jsr prog_fetch
    lda prog_buf
    rts

/* ---------- et trins flugt (PC fly) ---------- */
fly:
    clc
    lda px
    adc v28
    sta px
    lda px+1
    adc v28+1
    sta px+1
    /* |v28| > 1: bremsen taeller ned */
    clc
    lda v28
    adc #1
    cmp #3
    bcc 3f
    dec v2c+1
    bpl 3f
    lda #7
    sta v2c+1
    lda v28+1
    bmi 1f
    lda v28
    bne 4f
    dec v28+1
4:  dec v28
    jmp 3f
1:  inc v28
    bne 3f
    inc v28+1
3:  lda v2a+1
    bmi 5f
    clc
    lda fall
    adc v2a
    sta fall
    lda fall+1
    adc v2a+1
    sta fall+1
    jmp 6f
5:  lda #0
    sta fall
    sta fall+1
6:  clc
    lda py
    adc v2a
    sta py
    lda py+1
    adc v2a+1
    sta py+1
    dec v2c
    bpl 9f
    inc v2a
    bne 7f
    inc v2a+1
7:  lda v2a+1
    bmi 8f
    lda v2a
    cmp #8
    bcc 8f
    lda #8
    sta v2a
8:  jsr gravity
    sta v2c
9:  rts

.globl fly_on, fly_low
fly_on:
    ldx #0
    beq fly_common
fly_low:
    ldx #1
fly_common:
    sta head
    stx low_line
    lda px
    sta at_x
    lda px+1
    sta at_x+1
    lda py
    sta at_y
    lda py+1
    sta at_y+1
    jsr fly
    lda px
    sta target_x
    lda px+1
    sta target_x+1
    lda py
    sta target_y
    lda py+1
    sta target_y+1
    lda at_x
    sta px
    lda at_x+1
    sta px+1
    sec
    lda at_y
    sbc low_line
    sta py
    lda at_y+1
    sbc #0
    sta py+1
    jsr travel
    bcc 9f
    sta hit
    jsr clamp_fall
    lda hit
    sec
9:  rts

/* A target passed through the ground shortens the fall. */
clamp_fall:
    lda py
    cmp target_y
    lda py+1
    sbc target_y+1
    bvc 1f
    eor #0x80
1:  bpl 9f
    /* fall -= maalet - py, mindst 0 */
    sec
    lda target_y
    sbc py
    sta at_y
    lda target_y+1
    sbc py+1
    sta at_y+1
    sec
    lda fall
    sbc at_y
    sta fall
    lda fall+1
    sbc at_y+1
    sta fall+1
    bpl 9f
    lda #0
    sta fall
    sta fall+1
9:  rts

/* Mod maalet en pixel ad gangen (PC travel). C=1: ramt, A = 1, head, $ff;
 * free = sidste frie punkt. */
travel:
    lda px
    cmp target_x
    bne 1f
    lda px+1
    cmp target_x+1
    bne 1f
    lda py
    cmp target_y
    bne 1f
    lda py+1
    cmp target_y+1
    bne 1f
    clc
    rts
1:  lda px
    sta free_x
    lda px+1
    sta free_x+1
    lda py
    sta free_y
    lda py+1
    sta free_y+1
    lda py
    cmp target_y
    bne 2f
    lda py+1
    cmp target_y+1
    beq 4f
2:  lda py
    cmp target_y
    lda py+1
    sbc target_y+1
    bvc 3f
    eor #0x80
3:  bpl 5f
    jsr down
    jmp 6f
5:  jsr up
6:  jsr probe
    beq 4f
    lda #1
    sec
    rts
4:  lda px
    cmp target_x
    bne 2f
    lda px+1
    cmp target_x+1
    beq 4f
2:  lda px
    cmp target_x
    lda px+1
    sbc target_x+1
    bvc 3f
    eor #0x80
3:  bpl 5f
    inc px
    bne 6f
    inc px+1
    jmp 6f
5:  lda px
    bne 7f
    dec px+1
7:  dec px
6:  jsr probe
    beq 4f
    lda head
    sec
    rts
4:  lda #0
    sec
    sbc head
    tay
    lda #0
    jsr point
    jsr solid_at
    bne 9f
    jmp travel
9:  lda #0xff
    sec
    rts

/* ---------- efter et stoed ---------- */
/* C=1: kan staa der (flyttet ud af jorden); C=0: en vaeg (PC finds_ground). */
.globl finds_ground
finds_ground:
    lda #0
    ldy #0xff
    jsr point
    jsr solid_at
    beq stands
    lda #0
    ldy #0xfe
    jsr point
    jsr solid_at
    bne 1f
    jsr up
    jmp stands
1:  lda #1              /* (px - dir, py - 1) */
    jsr behind
    ldy #0xff
    jsr point
    jsr solid_at
    beq 2f
    lda free_x
    sta px
    lda free_x+1
    sta px+1
    lda free_y
    sta py
    lda free_y+1
    sta py+1
    jmp stands
2:  lda #1
    jsr behind
    ldy #0
    jsr point
    jsr solid_at
    beq 3f
    jsr back_one
stands:
    sec
    rts
3:  clc
    rts
/* A = -dir */
behind:
    lda dir
    eor #0xff
    clc
    adc #1
    rts
.globl back_one
back_one:
    sec
    lda px
    sbc dir
    sta px
    lda px+1
    sbc dir+1
    sta px+1
    rts

/* A = skift: vend og tab fart (PC bounce). */
.globl bounce
bounce:
    sta fl_n
    jsr reverse
    lda dir+1
    bmi 1f
    /* mod hoejre: -(v28 >> n) */
    jsr half_v28
    jmp negate_v28
1:  jsr negate_v28
half_v28:
    ldx fl_n
2:  lda v28+1
    cmp #0x80
    ror v28+1
    ror v28
    dex
    bne 2b
    rts
negate_v28:
    sec
    lda #0
    sbc v28
    sta v28
    lda #0
    sbc v28+1
    sta v28+1
    rts

.globl half_v2a
half_v2a:
    lda v2a+1
    cmp #0x80
    ror v2a+1
    ror v2a
    rts

.globl bump_head
bump_head:
    lda free_x
    sta px
    lda free_x+1
    sta px+1
    lda free_y
    sta py
    lda free_y+1
    sta py+1
    lda #0
    sta v28
    sta v28+1
    lda v2a+1
    bmi 1f
    jsr half_v2a
    jmp 2f
1:  lda #0
    sta v2a
    sta v2a+1
2:  lda #0x41
    jmp enter_state

/* Lander: gaar, bedoevet eller doed efter faldhoejden. */
.globl land, land_hard
land:
    lda fall+1
    bne dead
    lda fall
    cmp #0x41
    bcs hard
    lda #0
    jmp enter_state
land_hard:
    lda fall+1
    bne dead
    lda fall
hard:
    cmp #0x64
    bcs dead
    lda #0x42
    jmp enter_state
dead:
    lda #0x5e
    jmp enter_state

/* A = maske over abilities i raekkefoelgen $20 ($2a), 8 ($12), $10 ($29),
 * 4 ($16), $40 ($28): skift til den foerste, figuren har. C=1: skiftede. */
.globl skilled
skilled:
    and abilities
    sta fl_n
    ldx #0
1:  lda fl_n
    and skill_bits,x
    bne 2f
    inx
    cpx #5
    bne 1b
    clc
    rts
2:  lda skill_states,x
    jsr enter_state
    sec
    rts

/* Kastet: rammer et eller andet (PC crash). */
.globl crash
crash:
    jsr finds_ground
    bcc 1f
    jmp land_hard
1:  jsr back_one
    jsr half_v2a
    lda #2
    jmp bounce

step41:
    jsr advance_frame
    lda #9
    jsr fly_on
    bcs 3f
    /* i luften: faldskaerm, naar den naesten ikke flyver vandret */
    lda v2a+1
    bmi 9f
    clc
    lda v28
    adc #1
    cmp #3
    bcs 9f
    lda #0x44           /* $16 og $28 */
    jsr skilled
9:  rts
3:  cmp #0xff
    beq 4f
    jmp crash
4:  lda free_x
    sta px
    lda free_x+1
    sta px+1
    lda free_y
    sta py
    lda free_y+1
    sta py+1
    /* staar maalet lige under: fald */
    lda px
    cmp target_x
    bne 6f
    lda px+1
    cmp target_x+1
    bne 6f
    clc
    lda py
    adc #1
    tax
    lda py+1
    adc #0
    cmp target_y+1
    bne 6f
    cpx target_y
    bne 6f
    jsr down
    lda #0x40
    jmp enter_state
6:  lda #0
    sta v28
    sta v28+1
    lda v2a+1
    bmi 7f
    jmp half_v2a
7:  lda #0
    sta v2a
    sta v2a+1
    rts

.section ".rodata.tribe", "a", @progbits
skill_bits: .byte 0x20, 8, 0x10, 4, 0x40
skill_states: .byte 0x2a, 0x12, 0x29, 0x16, 0x28

.section ".bss", "aw", @nobits
.globl target_x, target_y, free_x, free_y
/* travel (et punkt ad gangen mod maalet, hovedhoejde i head) bruges ogsaa af
 * flyveevnerne */
.globl travel, head
target_x: .space 2
target_y: .space 2
free_x: .space 2
free_y: .space 2
at_x: .space 2
at_y: .space 2
head: .space 1
low_line: .space 1
hit: .space 1
fl_vy: .space 1
fl_n: .space 1
fl_table: .space 2

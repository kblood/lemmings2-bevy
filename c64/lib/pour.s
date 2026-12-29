/* Haeldt sand, lim og fyld: punkter, der loeber nedad og falder til ro
 * ($fdb2, pour.rs), og haeldernes trin ($51d4, states_a.rs 3, 0x2f, 0x30).
 * Kilderne (4) ligger her; draaberne (x, y, retning; x = 0: falden til ro)
 * ligger i REU'en, 8 byte pr. plads. Reglerne er oversat til en kode pr.
 * opslag i banebilledet (image.rs): 0 ned, 1 venstre og vend, 2 venstre,
 * 3 hoejre og vend, 4 hoejre, 5 til ro. */
.include "layout.inc"
.include "tribe.inc"

.equ REU_DROPS, 0x5b000      /* 4 kilder * 80 * 8 byte */
.equ REU_POURRULES, 0x5ba00  /* 3 tabeller * 64 koder */
.equ SOLID_OFF, 4 * PLANE_SIZE
.equ PIXELS, 0x4e            /* en kilde er fuld */

.section ".ovl.init", "a", @progbits
    .word pour_init
.section ".ovl.tick", "a", @progbits
    .word pour_tick

.section ".data", "aw", @progbits
src_n:    .space 4            /* antal draaber */
src_dir:  .space 4            /* 1, $ff eller 0 (ledig, naar ogsaa n = 0) */
src_rule: .space 4            /* 0, 64, 128 */
.globl src_n, src_dir
drop:                         /* arbejdskopien af en draabe */
d_x:    .space 2
d_y:    .space 2
d_dir:  .space 1
    .space 3
cur_s:  .space 1
cur_i:  .space 1
moving: .space 1
ent_st: .space 1
code:   .space 1
index:  .space 1
limits: .space 8
left_x: .space 2
at:     .space 2
win:    .space 4
hi:     .space 1
lo:     .space 1
rules:  .space 192
.globl pour_hook

.section ".text", "ax", @progbits
pour_rts:
    rts

/* banens graenser (venstre, top, hoejre, bund) fra banehovedet */
pour_init:
    lda #<src_n
    sta fx_pour
    lda #>src_n
    sta fx_pour+1
    lda #<limits
    sta reu_c64
    lda #>limits
    sta reu_c64+1
    lda #<(REU_LEVEL+12)
    sta reu_addr
    lda #>(REU_LEVEL+12)
    sta reu_addr+1
    lda #(REU_LEVEL >> 16)
    sta reu_addr+2
    lda #8
    sta reu_len
    lda #0
    sta reu_len+1
    lda #0x91
    sta reu_cmd
    jsr reu_transfer
    lda #<rules
    sta reu_c64
    lda #>rules
    sta reu_c64+1
    lda #<REU_POURRULES
    sta reu_addr
    lda #>REU_POURRULES
    sta reu_addr+1
    lda #(REU_POURRULES >> 16)
    sta reu_addr+2
    lda #192
    sta reu_len
    lda #0x91
    sta reu_cmd
    jmp reu_transfer

/* A = regeltabellen (0, 64, 128), X = tilstanden: ny kilde og tilstand. */
.globl enter_pour
enter_pour:
    stx ent_st
    jsr new_source
    bcc 1f
    lda #0
    sta ent_ok
    rts
1:  stx v28
    lda #0
    sta v28+1
    lda ent_st
    jmp load_anim

/* A = regeltabel, src_dir bliver figurens retning. X = kilden; C: ingen fri. */
.globl new_source
new_source:
    sta code
    ldx #0
1:  lda src_n,x
    ora src_dir,x
    beq 2f
    inx
    cpx #4
    bne 1b
    sec
    rts
2:  lda dir
    sta src_dir,x
    lda code
    sta src_rule,x
    clc
    rts

/* Kilde X, plads A: draaben (t_x, t_y) med kildens retning. */
.globl put_drop
put_drop:
    stx cur_s
    sta cur_i
    lda t_x
    sta d_x
    lda t_x+1
    sta d_x+1
    lda t_y
    sta d_y
    lda t_y+1
    sta d_y+1
    lda src_dir,x
    sta d_dir
    lda #0x90
    jmp drop_dma

/* A = kommandoen: kopier draaben (cur_s, cur_i). */
drop_dma:
    pha
    lda cur_i
    asl
    asl
    asl
    sta reu_addr
    lda cur_i
    lsr
    lsr
    lsr
    lsr
    lsr
    sta reu_addr+1
    ldx cur_s
    clc
    lda reu_addr
    adc base_lo,x
    sta reu_addr
    lda reu_addr+1
    adc base_hi,x
    clc
    adc #>REU_DROPS
    sta reu_addr+1
    lda #(REU_DROPS >> 16)
    sta reu_addr+2
    lda #<drop
    sta reu_c64
    lda #>drop
    sta reu_c64+1
    lda #5
    sta reu_len
    lda #0
    sta reu_len+1
    pla
    sta reu_cmd
    jmp reu_transfer

/* Haeldernes trin: to punkter pr. trin, til kilden er fuld. */
.globl step_pour
step_pour:
    lda frame
    cmp #4
    bne adv
    ldx v28
    lda src_n,x
    cmp #PIXELS
    beq adv
    lda src_dir,x
    bne 1f
    sta src_n,x
    beq adv
1:  asl
    asl
    ldy #(-8 & 0xff)
    jsr point
    jsr solid_at
    bne blocked
    ldx v28
    lda src_n,x
    jsr put_drop
    lda t_y
    bne 2f
    dec t_y+1
2:  dec t_y
    jsr solid_at
    bne blocked
    ldx v28
    ldy src_n,x
    iny
    tya
    jsr put_drop
    ldx v28
    lda src_n,x
    clc
    adc #2
    sta src_n,x
    rts
blocked:
    ldx v28
    lda src_n,x
    bne adv
    sta src_dir,x
adv:
    inc frame
    lda frame
    cmp #11
    bcc 3f
    lda #0
    jmp enter_state
3:  rts

/* PC run_pours: alle draaber to skridt; en kilde uden flyttede frigives. */
pour_tick:
    lda #0
    sta cur_s
1:  ldx cur_s
    lda src_n,x
    beq 7f
    sta fx_live         /* fx.c tegner draaberne */
    lda #0
    sta moving
    sta cur_i
2:  lda #0x91
    jsr drop_dma
    lda d_x
    ora d_x+1
    beq 4f
    jsr run_drop
    bcc 3f
    jsr run_drop
    bcc 3f
    inc moving
3:  lda #0x90
    jsr drop_dma
4:  inc cur_i
    ldx cur_s
    lda cur_i
    cmp src_n,x
    bcc 2b
    lda moving
    bne 7f
    ldx cur_s
    sta src_n,x
    sta src_dir,x
7:  inc cur_s
    lda cur_s
    cmp #4
    bne 1b
    .byte 0x4c             /* jmp; en (vektor) paa $xxFF laeser forkert */
pour_hook: .word pour_rts    /* haelder-objektet (tribes/.../pourer.s) */

/* Et skridt efter reglen for omgivelserne; C sat, hvis draaben stadig
 * flytter sig (ellers er d_x = 0). */
run_drop:
    /* to vinduer: punkterne x-1, x, x+1 i raekke y og y+1 (bit 2, 1, 0) */
    sec
    lda d_x
    sbc #1
    sta left_x
    lda d_x+1
    sbc #0
    sta left_x+1
    lda d_y
    ldx d_y+1
    jsr window
    tax
    lda upper,x
    sta index
    clc
    lda d_y
    adc #1
    tay
    lda d_y+1
    adc #0
    tax
    tya
    jsr window
    asl                 /* hoejre 2, ned 4, venstre 8 */
    ora index
    ldx d_dir
    bmi 2f
    ora #32
2:  ldx cur_s
    clc
    adc src_rule,x
    tax
    lda rules,x
    sta code
    lda code
    beq down1
    cmp #5
    beq settle
    cmp #1
    beq flip
    cmp #3
    bne 3f
flip:
    lda #0
    sec
    sbc d_dir
    sta d_dir
3:  lda code
    cmp #3
    bcs right1
    /* venstre: on = x >= venstre graense */
    lda d_x
    bne 4f
    dec d_x+1
4:  dec d_x
    lda d_x
    cmp limits
    lda d_x+1
    sbc limits+1
    bvc 5f
    eor #0x80
5:  bmi off
    sec
    rts
right1:
    inc d_x
    bne 6f
    inc d_x+1
6:  lda d_x
    cmp limits+4
    lda d_x+1
    sbc limits+5
    bvc 7f
    eor #0x80
7:  bpl off
    sec
    rts
down1:
    inc d_y
    bne 8f
    inc d_y+1
8:  lda d_y
    cmp limits+6
    lda d_y+1
    sbc limits+7
    bvc 9f
    eor #0x80
9:  bpl off
    sec
    rts
settle:
    lda #0
    tay
    jsr offset
    jsr pour_pixel
off:
    lda #0
    sta d_x
    sta d_x+1
    clc
    rts

/* A/X = raekken: A = de tre faste punkter fra left_x (pc ptr/bit, hvor
 * raekker uden for 0..671 er raekke 0). */
window:
    cpx #2
    bcc 2f
    bne 1f
    cmp #160
    bcc 2f
1:  lda #0
    sta at
    sta at+1
    beq 4f
2:  tay
    lda rowhi,y
    cpx #0
    beq 3f
    clc
    adc row_stride
    dex
    beq 3f
    clc
    adc row_stride
3:  sta at+1
    lda rowlo,y
    sta at
4:  /* + (x >> 4) * 2, derefter det faste plan */
    lda left_x+1
    sta reu_addr+1
    lda left_x
    lsr reu_addr+1
    ror
    lsr reu_addr+1
    ror
    lsr reu_addr+1
    ror
    and #0xfe
    clc
    adc at
    sta at
    lda reu_addr+1
    adc at+1
    sta at+1
    lda at
    sta reu_addr
    clc
    lda at+1
    adc #>SOLID_OFF
    sta reu_addr+1
    lda #(SOLID_OFF >> 16)
    ldx at+1
    bpl 5f
    lda #0
5:  adc #0
    sta reu_addr+2
    lda #<win
    sta reu_c64
    lda #>win
    sta reu_c64+1
    lda #4
    sta reu_len
    lda #0
    sta reu_len+1
    lda #0x91
    sta reu_cmd
    jsr reu_transfer
    /* ordene har lav byte foerst, bit 15 er punktet laengst til venstre */
    lda left_x
    and #8
    bne 6f
    lda win+1
    sta hi
    lda win
    jmp 7f
6:  lda win
    sta hi
    lda win+3
7:  sta lo
    lda left_x
    and #7
    tax
    beq 9f
8:  asl lo
    rol hi
    dex
    bne 8b
9:  lda hi
    lsr
    lsr
    lsr
    lsr
    lsr
    rts

/* t = draaben + (A, Y), fortegnsbytes */
offset:
    ldx #0
    cmp #0x80
    bcc 1f
    dex
1:  clc
    adc d_x
    sta t_x
    txa
    adc d_x+1
    sta t_x+1
    tya
    clc
    adc d_y
    sta t_y
    lda d_y+1
    adc #0
    sta t_y+1
    rts

.section ".rodata", "a", @progbits
/* regelopslagets bit: hoejre 1, hoejre-ned 2, ned 4, venstre-ned 8, venstre 16 */
upper: .byte 0, 1, 0, 1, 16, 17, 16, 17
base_lo: .byte 0x00, 0x80, 0x00, 0x80
base_hi: .byte 0x00, 0x02, 0x05, 0x07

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
.equ CHUNK, 8

.section ".ovl.init", "a", @progbits
    .word pour_init
.section ".ovl.tick", "a", @progbits
    .word pour_check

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
changed_n: .space 1
left_n: .space 1
at_d:   .space 1
ent_st: .space 1
code:   .space 1
index:  .space 1
limits: .space 8
left_x: .space 1
col:    .space 1
side:   .space 1
bit:    .space 1
at:     .space 2
win:    .space 4
hi:     .space 1
lo:     .space 1
buf:    .space CHUNK*8      /* x, y, retning og tre ubrugte pr. draabe */
rules:  .space 192

/* hvert trin: er der kilder? (bliver i RAM, naar resten hentes; ovl.py) */
.section ".text.res", "ax", @progbits
pour_check:
    lda src_n
    ora src_n+1
    ora src_n+2
    ora src_n+3
    beq 1f
    jmp pour_tick
1:  rts

.section ".text", "ax", @progbits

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
    lda #<drop
    ldx #>drop
    ldy #5
    jsr drop_at
    lda #0xb0
    sta 0xDF01
    rts

/* A/X = lager, Y = antal byte (< 256) fra draaben (cur_s, cur_i) i REU'en */
drop_at:
    sta reu_c64
    stx reu_c64+1
    sty reu_len
    lda #0
    sta reu_len+1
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
    rts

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

/* PC run_pours: alle draaber to skridt; en kilde uden flyttede frigives.
 * De hentes og gemmes CHUNK ad gangen. */
pour_tick:
    lda #0
    sta cur_s
1:  ldx cur_s
    lda src_n,x
    beq 7f
    sta fx_live         /* fx.c tegner draaberne */
    sta left_n
    lda #0
    sta moving
    sta cur_i
2:  lda #0xb1
    jsr chunk_dma
    ldx #0
    stx changed_n
3:  lda buf,x
    ora buf+1,x
    beq 4f
    stx at_d
    inc changed_n
    jsr run_two
    ldx at_d
4:  dec left_n
    beq 5f
    txa
    clc
    adc #8
    tax
    cpx #CHUNK*8
    bne 3b
5:  lda changed_n
    beq 6f
    lda #0xb0
    jsr chunk_dma
6:  lda cur_i
    clc
    adc #CHUNK
    sta cur_i
    lda left_n
    bne 2b
    lda moving
    bne 7f
    ldx cur_s
    sta src_n,x
    sta src_dir,x
7:  inc cur_s
    lda cur_s
    cmp #4
    bne 1b
    rts

/* A = kommandoen: CHUNK draaber fra kildens nr. cur_i */
chunk_dma:
    pha
    lda #<buf
    ldx #>buf
    ldy #CHUNK*8
    jsr drop_at
    pla
    sta 0xDF01
    rts

/* Draaben buf+at_d to skridt. Tabel 0 og 1 siger altid "ned", naar punktet under
 * er frit; det proeves foerst, og kun ellers ses der paa siderne. */
slow_two:
    jsr run_drop
    bcc 9f
    jsr run_drop
    bcc 9f
    inc moving
9:  rts
run_two:
    lda buf+2,x         /* raekken under: y + 1, hoejst 671 */
    ldy buf+3,x
    cpy #2
    bcc 1f
    bne slow_two
    cmp #158
    bcs slow_two
1:  ldy cur_s
    lda src_rule,y
    bmi slow_two
    clc
    lda buf+2,x
    adc #1
    tay
    lda buf+3,x
    adc #0
    php                 /* Z: under 256 */
    pha
    lda rowlo,y
    sta at
    lda rowhi,y
    sta at+1
    pla
    plp
    beq 3f
    tay
2:  clc
    lda at+1
    adc row_stride
    sta at+1
    dey
    bne 2b
3:  lda buf,x           /* + (x >> 4) * 2 */
    ldy buf+1,x
    lsr
    lsr
    lsr
    pha
    and #1              /* den hoeje byte har de venstre 8 punkter */
    eor #1
    sta side
    pla
    and #0x1e
    ora shl5,y
    clc
    adc at
    sta at
    bcc 4f
    inc at+1
4:  lda buf,x
    and #7
    tay
    lda bit8,y
    sta bit
    jsr below
    beq 6f
    jmp slow_two
6:  jsr down1
    bcc 9f
    clc
    lda at
    adc row_stride
    sta at
    bcc 5f
    inc at+1
5:  jsr below
    bne 8f
    jsr down1
    bcc 9f
7:  inc moving
9:  rts
8:  jsr run_drop
    bcs 7b
    rts

/* NE: ordet paa `at` i det faste plan har punktet `bit` i byten `side` */
below:
    lda at
    ldy at+1
    jsr word_dma
    ldy side
    lda win,y
    and bit
    rts
/* A/Y = adressen i planet: fire byte til win. Roerer ikke X. */
word_dma:
    sta reu_addr
    tya
    clc
    adc #>SOLID_OFF
    sta reu_addr+1
    lda #(SOLID_OFF >> 16)
    adc #0
    sta reu_addr+2
    lda #<win
    sta reu_c64
    lda #>win
    sta reu_c64+1
    lda #4
    sta reu_len
    lda #0
    sta reu_len+1
    lda #0xb1
    sta 0xDF01
    rts

/* Et skridt efter reglen for omgivelserne; C sat, hvis draaben stadig
 * flytter sig (ellers er dens x = 0). X = at_d gaar uaendret igennem. */
run_drop:
    /* to vinduer: punkterne x-1, x, x+1 i raekke y og y+1 (bit 2, 1, 0) */
    lda buf,x
    ldy buf+1,x
    sec
    sbc #1
    bcs 1f
    dey
1:  sta left_x
    lsr
    lsr
    lsr
    and #0x1e
    ora shl5,y
    sta col
    lda buf+2,x
    ldy buf+3,x
    jsr window
    tay
    lda upper,y
    sta index
    lda buf+2,x
    ldy buf+3,x
    clc
    adc #1
    bcc 2f
    iny
2:  jsr window
    asl                 /* hoejre 2, ned 4, venstre 8 */
    ora index
    ldy buf+4,x         /* retningen */
    bmi 3f
    ora #32
3:  ldy cur_s
    clc
    adc src_rule,y
    tay
    lda rules,y
    beq down1
    cmp #5
    beq settle
    sta code
    lsr                 /* 1 og 3 vender den, 1 og 2 er venstre */
    bcc 4f
    lda #0
    sbc buf+4,x         /* C er sat */
    sta buf+4,x
4:  lda code
    cmp #3
    bcs right1
    /* venstre: on = x >= venstre graense */
    lda buf,x
    bne 5f
    dec buf+1,x
5:  dec buf,x
    lda buf,x
    cmp limits
    lda buf+1,x
    sbc limits+1
    bvc 6f
    eor #0x80
6:  bmi off
    sec
    rts
right1:
    inc buf,x
    bne 7f
    inc buf+1,x
7:  lda buf,x
    cmp limits+4
    lda buf+1,x
    sbc limits+5
    jmp under
down1:
    inc buf+2,x
    bne 8f
    inc buf+3,x
8:  lda buf+2,x
    cmp limits+6
    lda buf+3,x
    sbc limits+7
under:
    bvc 9f
    eor #0x80
9:  bpl off
    sec
    rts
settle:
    lda buf,x
    sta t_x
    lda buf+1,x
    sta t_x+1
    lda buf+2,x
    sta t_y
    lda buf+3,x
    sta t_y+1
    jsr pour_pixel
    ldx at_d
off:
    lda #0
    sta buf,x
    sta buf+1,x
    clc
    rts

/* A/Y = raekken: A = de tre faste punkter fra left_x (pc ptr/bit, hvor
 * raekker uden for 0..671 er raekke 0). Roerer ikke X. */
window:
    cpy #2
    bcc 2f
    bne 1f
    cmp #160
    bcc 2f
1:  lda #0
    sta at
    beq 4f
2:  sty hi
    tay
    lda rowlo,y
    sta at
    lda rowhi,y
    ldy hi
    beq 4f
3:  clc
    adc row_stride
    dey
    bne 3b
4:  tay                 /* + (x >> 4) * 2 */
    clc
    lda at
    adc col
    bcc 5f
    iny
5:  jsr word_dma
    /* ordene har lav byte foerst, bit 15 er punktet laengst til venstre */
    ldy win+1
    lda win
    sta lo
    lda left_x
    and #8
    beq 6f
    ldy win
    lda win+3
    sta lo
6:  sty hi
    lda left_x          /* 5 - (x & 7) skridt til hoejre, eller 1-2 til venstre */
    and #7
    eor #7
    sec
    sbc #2
    tay
    beq 8f
    bmi 9f
    lda hi
7:  lsr
    dey
    bne 7b
    and #7
    rts
8:  lda hi
    and #7
    rts
9:  lda hi
1:  asl lo
    rol
    iny
    bne 1b
    and #7
    rts

.section ".rodata", "a", @progbits
/* regelopslagets bit: hoejre 1, hoejre-ned 2, ned 4, venstre-ned 8, venstre 16 */
upper: .byte 0, 1, 0, 1, 16, 17, 16, 17
base_lo: .byte 0x00, 0x80, 0x00, 0x80
base_hi: .byte 0x00, 0x02, 0x05, 0x07

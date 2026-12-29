/* Skuddene (pc: projectile.rs): 6 poster a 32 byte og det, alle skud deler.
 * Arterne ligger i hver sin fil, saa en bane kun faar dem, den har: granaten
 * i lib/bomb.s, bolden i skills/10, snurretoppen i skills/1b, spyd, pil og reb
 * i lib/rope.s. Skud i flugten tegner fx.c; det, der saetter sig i jorden,
 * stemples (masker fra REU'en, image.rs shots()).
 *
 * Posten (ord med lav byte foerst, som pc'ens felter): 0 x, 2 y, 4/6 sted x8
 * eller maal, 8/10 fart, 12/14 taellere eller fortegn, 16/18 spidsen, 20
 * linjefejl, 22 fart, 24 retning 0-31, 26 bevaegelse (0 fri, 1 holdt, 2/3
 * lige, 4 falder), 28 vist, 30 art (0 snurrer, 1 bold, 2 granat, 3 spyd/pil,
 * 4 med reb, 5 andet).
 *
 * Til andre filer:
 *   shots          posterne (ballonen: spidsen i 16/18, naar 26 != 0)
 *   free_shot      A = en fri post, C=1: ingen
 *   drop_shot      A = post: fri
 *   special_shot   C=1: der er et skud af art 5 undervejs
 *   hold_shot      A = post, X = art: holdt
 * Figuren, der holder en post, har maerket 8 i stat og postens nummer i v26;
 * hook_leave slipper den, naar figuren faar en ny tilstand eller er vaek.
 */
.include "layout.inc"
.include "tribe.inc"
.include "lib/shot.inc"

.equ REU_SHOTFRAMES, 0x59000 /* 64 byte pr. billede: dx, dy, raekker, 0, maske */
.equ NSHOTS, 6
.equ NPLANT, 8

.section ".ovl.init", "a", @progbits
    .word shot_init
.section ".ovl.tick", "a", @progbits
    .word shot_tick

/* ---------- data ---------- */
.section ".data", "aw", @progbits
.globl shots, sv, limits, shot_run, hook_ropes
.balign 2
hook_ropes: .word shot_rts
/* art -> trin (arternes filer saetter deres) */
shot_run: .word shot_rts, shot_rts, shot_rts, shot_rts, shot_rts, shot_rts
shots:  .space 32*NSHOTS, 0
sv:     .space SV_SIZE, 0
limits: .space 8, 0               /* venstre, top, hoejre, bund */
.globl s_slot
s_slot: .byte 0
at: .byte 0
n_plant: .byte 0
plants: .space 5*NPLANT, 0        /* x, y, billede */
p_digs: .space NPLANT, 0          /* stempler i koe foer den */

/* ---------- ord i sv ---------- */
.section ".text.shops", "ax", @progbits
.globl shot_rts
shot_rts:
    rts
/* sv[x] = sv[y] */
.globl mov16
mov16:
    lda sv,y
    sta sv,x
    lda sv+1,y
    sta sv+1,x
    rts
.globl add16
add16:
    clc
    lda sv,x
    adc sv,y
    sta sv,x
    lda sv+1,x
    adc sv+1,y
    sta sv+1,x
    rts
.globl sub16
sub16:
    sec
    lda sv,x
    sbc sv,y
    sta sv,x
    lda sv+1,x
    sbc sv+1,y
    sta sv+1,x
    rts
/* sv[x] += A (fortegnsbyte) */
.globl adds
adds:
    ldy #0
    cmp #0x80
    bcc 1f
    dey
1:  clc
    adc sv,x
    sta sv,x
    tya
    adc sv+1,x
    sta sv+1,x
    rts
/* sv[x] = A (fortegnsbyte) */
.globl sets
sets:
    sta sv,x
    ldy #0
    cmp #0x80
    bcc 1f
    dey
1:  tya
    sta sv+1,x
    rts
/* N = sv[x] < 0 */
.globl neg16
neg16:
    sec
    lda #0
    sbc sv,x
    sta sv,x
    lda #0
    sbc sv+1,x
    sta sv+1,x
    rts
/* C sat, hvis sv[x] >= sv[y] (med fortegn) */
.globl ge16
ge16:
    lda sv,x
    cmp sv,y
    lda sv+1,x
    sbc sv+1,y
    bvc 1f
    eor #0x80
1:  eor #0x80
    asl
    rts
/* (t_x, t_y) = (sv[x], sv[y]) */
.globl put_t
put_t:
    lda sv,x
    sta t_x
    lda sv+1,x
    sta t_x+1
    lda sv,y
    sta t_y
    lda sv+1,y
    sta t_y+1
    rts

.section ".text.shinit", "ax", @progbits
shot_init:
    lda #<shots
    sta fx_shots
    lda #>shots
    sta fx_shots+1
    lda #<leave_shot
    sta hook_leave
    lda #>leave_shot
    sta hook_leave+1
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
    jmp reu_transfer

/* ---------- posterne ---------- */
.section ".text.shslot", "ax", @progbits
/* A = post -> X = dens plads i shots */
slot_x:
    asl
    asl
    asl
    asl
    asl
    tax
    rts

.globl load_shot, store_shot
load_shot:
    sta s_slot
    jsr slot_x
    ldy #0
1:  lda shots,x
    sta sv,y
    inx
    iny
    cpy #32
    bne 1b
    rts
store_shot:
    lda s_slot
    jsr slot_x
    ldy #0
1:  lda sv,y
    sta shots,x
    inx
    iny
    cpy #32
    bne 1b
    rts

.globl drop_shot
drop_shot:
    jsr slot_x
    lda #0
    sta shots+26,x
    rts

.globl leave_shot
.globl hold_shot
hold_shot:
    pha
    stx kind
    jsr slot_x
    lda #1
    sta shots+26,x
    lda kind
    sta shots+30,x
    pla
    rts

.globl free_shot
free_shot:
    lda #0
    sta at
1:  lda at
    jsr slot_x
    lda shots+26,x
    beq found
    inc at
    lda at
    cmp #NSHOTS
    bne 1b
    rts                 /* C = 1 */
found:
    lda at
    clc
    rts

/* pc leave: det holdte skud slippes; ellers sigtet (lib/aim). Bevarer Y. */
.weak leave_aim, leave_ptr
leave_shot:
    lda #>leave_ptr         /* skills/2a */
    beq 3f
    jsr leave_ptr
3:
    lda stat
    and #8
    beq 1f
    eor stat
    sta stat
    lda v26
    jmp drop_shot
1:  lda #>leave_aim
    beq 2f
    jmp leave_aim
2:  rts

/* A = figurens nummer: record laeser derefter dens post */
.globl record_at, record
record_at:
    sta record+1
    lda #0
    .rept 4
    asl record+1
    rol
    .endr
    sta record+2
    clc
    lda record+1
    adc #<lems
    sta record+1
    lda record+2
    adc #>lems
    sta record+2
    rts

.globl special_shot
special_shot:
    ldx #0
1:  lda shots+26,x
    beq 2f
    lda shots+30,x
    cmp #5
    beq 3f
2:  txa
    clc
    adc #32
    tax
    cpx #32*NSHOTS
    bne 1b
    clc
    rts
3:  sec
    rts

.section ".data.shrec", "aw", @progbits
record:
    lda 0xffff,y        /* adressen skrives af record_at */
    rts
kind: .byte 0

/* ---------- retning og spids ---------- */
.section ".data.shang", "aw", @progbits
q_x: .byte 0
q_neg: .byte 0
ang: .byte 0
q_a: .byte 0
q_b: .byte 0
q_sx: .byte 0
q_sy: .byte 0
quadrant: .byte 0, 8, 0x18, 0x10   /* (x<0) + 2*(y<0) */
.globl t_tab, ang
t_tab: .word 0

.section ".text.shang", "ax", @progbits
/* A/X = en fart (lav/hoej): A = 0-8, C=1: negativ */
quant:
    stx q_neg
    sta q_x
    ora q_neg
    beq 5f
    ldy #3
1:  txa                 /* aritmetisk >> 3 */
    cmp #0x80
    ror
    tax
    ror q_x
    dey
    bne 1b
    lda q_neg
    bmi 3f
    /* positiv: min(v/8 + 1, 8) */
    txa
    bne 2f
    lda q_x
    cmp #8
    bcs 2f
    adc #1
    clc
    rts
2:  lda #8
    clc
    rts
3:  /* negativ: -max(v >> 3, -8) */
    cpx #0xff
    bne 4f
    lda q_x
    cmp #0xf8
    bcc 4f
    eor #0xff
    adc #0              /* C=1 efter cmp: -v */
    sec
    rts
4:  lda #8
    sec
    rts
5:  clc
    rts

/* A = retningen 0-31 af farten (A_X, A_Y) (pc angle, tabel $4034) */
.globl angle
angle:
    lda sv+A_X
    ldx sv+A_X+1
    jsr quant
    sta q_a
    lda #0
    rol
    sta q_sx
    lda sv+A_Y
    ldx sv+A_Y+1
    jsr quant
    sta q_b
    lda #0
    rol
    sta q_sy
    /* (+,+): b*9+a; (-,+): a*9+b + 8; (+,-): a*9+b + 24; (-,-): b*9+a + 16 */
    lda q_sx
    eor q_sy
    bne 1f
    lda q_b
    ldx q_a
    jmp 2f
1:  lda q_a
    ldx q_b
2:  stx q_x
    sta q_neg
    asl
    asl
    asl
    clc
    adc q_neg
    adc q_x
    clc
    adc #<0x4034
    ldx #>0x4034
    bcc 3f
    inx
3:  ldy #1
    jsr prog_fetch
    lda q_sy
    asl
    ora q_sx
    tax
    lda prog_buf
    clc
    adc quadrant,x
    cmp #32
    bcc 4f
    lda #0
4:  sta ang
    rts

/* (AR_X, AR_Y) += punktet i retningen A fra tabellen t_tab (pc around):
 * (a,b), (-b,a), (-a,-b), (b,-a) */
.globl around
around:
    sta ang
    and #7
    asl
    asl
    clc
    adc t_tab
    ldx t_tab+1
    bcc 1f
    inx
1:  ldy #4
    jsr prog_fetch
    lda prog_buf+1
    sta sv+T0
    lda prog_buf
    sta sv+T0+1
    lda prog_buf+3
    sta sv+T1
    lda prog_buf+2
    sta sv+T1+1
    lda ang
    and #8
    beq 2f
    MOV LX, T0          /* 1 og 3: (-b, a) */
    MOV T0, T1
    ldx #T0
    jsr neg16
    MOV T1, LX
2:  lda ang
    and #16
    beq 3f
    ldx #T0
    jsr neg16
    ldx #T1
    jsr neg16
3:  ADD AR_X, T0
    ADD AR_Y, T1
    rts

/* ---------- kast ---------- */
.section ".data.shthrow", "aw", @progbits
.globl seg
seg: .byte 0

.section ".text.shthrow", "ax", @progbits
/* farten (TH_VX, TH_VY) = (A, X), fortegnsbytes */
.globl throw_speed
throw_speed:
    stx keep_x
    ldx #TH_VX
    jsr sets
    lda keep_x
    ldx #TH_VY
    jmp sets
/* (TH_X, TH_Y) = (t_x, t_y) */
.globl hand
hand:
    lda t_x
    sta sv+TH_X
    lda t_x+1
    sta sv+TH_X+1
    lda t_y
    sta sv+TH_Y
    lda t_y+1
    sta sv+TH_Y+1
    rts
/* posten kastes fra TH_X, TH_Y med farten TH_VX, TH_VY (pc throw) */
.globl throw_s
throw_s:
    MOV S_X, TH_X
    MOV S_AX, TH_X
    MOV S_Y, TH_Y
    MOV S_AY, TH_Y
    MOV S_VX, TH_VX
    MOV S_VY, TH_VY
    ldx #3
1:  asl sv+S_AX
    rol sv+S_AX+1
    asl sv+S_AY
    rol sv+S_AY+1
    asl sv+S_VX
    rol sv+S_VX+1
    asl sv+S_VY
    rol sv+S_VY+1
    dex
    bne 1b
    lda seg
    sta sv+S_CX
    lda sv+TH_VY        /* |vy| (lille) */
    bpl 2f
    eor #0xff
    clc
    adc #1
2:  jsr gravity_byte
    sta sv+S_CY
    rts
/* A = sb($4012, A) */
.globl gravity_byte
gravity_byte:
    clc
    adc #<0x4012
    ldx #>0x4012
    bcc 1f
    inx
1:  ldy #1
    jsr prog_fetch
    lda prog_buf
    rts

/* seg = 9, kast, retning og spids (t_tab) i (AR_X, AR_Y) og S_TX/S_TY */
.globl throw_tip
throw_tip:
    lda #9
    sta seg
    jsr throw_s
    MOV A_X, S_VX
    MOV A_Y, S_VY
    jsr angle
    ldx #S_DIR
    jsr sets
    MOV AR_X, TH_X
    MOV AR_Y, TH_Y
    lda ang
    jsr around
    MOV S_TX, AR_X
    MOV S_TY, AR_Y
    rts

.section ".data.shkeep", "aw", @progbits
keep_x: .byte 0

/* ---------- flugten ---------- */
.section ".text.shfall", "ax", @progbits
/* posten falder et trin; seg = bremsens taeller (pc fall_shot) */
.globl fall_shot
fall_shot:
    ADD S_AX, S_VX
    clc                 /* |vx| <= 8? */
    lda sv+S_VX
    adc #8
    tax
    lda sv+S_VX+1
    adc #0
    bne 1f
    cpx #17
    bcc 4f
1:  dec sv+S_CX
    bpl 4f
    lda seg
    sta sv+S_CX
    ldx #S_VX
    lda sv+S_VX+1
    bmi 2f
    lda #(-8 & 0xff)
    jsr adds
    jmp 4f
2:  lda #8
    jsr adds
4:  ADD S_AY, S_VY
    dec sv+S_CY
    bpl 6f
    /* vy = min(vy + 8, $40) */
    ADDI S_VY, 8
    lda sv+S_VY+1
    bmi 7f
    bne 8f
    lda sv+S_VY
    cmp #0x40
    bcc 7f
8:  lda #0x40
    ldx #S_VY
    jsr sets
7:  /* sb($4012, |vy >> 3|) + |vx| >> 4 */
    MOV T0, S_VY
    jsr shift3_t0
    jsr gravity_byte
    sta sv+S_CY
    lda sv+S_VX
    ldx sv+S_VX+1
    cpx #0x80
    bcc 9f
    eor #0xff
    clc
    adc #1
9:  lsr
    lsr
    lsr
    lsr
    clc
    adc sv+S_CY
    sta sv+S_CY
6:  /* x, y = sted >> 3 */
    MOV T0, S_AX
    jsr asr3
    MOV S_X, T0
    MOV T0, S_AY
    jsr asr3
    MOV S_Y, T0
    jmp check_bounds
/* T0 >>= 3 (aritmetisk) */
.globl asr3
asr3:
    ldx #3
1:  lda sv+T0+1
    cmp #0x80
    ror sv+T0+1
    ror sv+T0
    dex
    bne 1b
    rts
/* A = |T0 >> 3| */
shift3_t0:
    jsr asr3
    lda sv+T0+1
    bpl 2f
    ldx #T0
    jsr neg16
2:  lda sv+T0
    rts

.section ".text.shbounds", "ax", @progbits
.globl check_bounds
check_bounds:
    ldx #4              /* hoejre + 8 <= x */
    ldy #8
    jsr limit
    ldx #S_X
    ldy #T0
    jsr ge16
    bcs stop_shot
    ldx #0              /* x <= venstre - 8 */
    ldy #(-8 & 0xff)
    jsr limit
    ldx #T0
    ldy #S_X
    jsr ge16
    bcs stop_shot
    ldx #6
    ldy #8
    jsr limit
    ldx #S_Y
    ldy #T0
    jsr ge16
    bcs stop_shot
    ldx #2
    ldy #(-8 & 0xff)
    jsr limit
    ldx #T0
    ldy #S_Y
    jsr ge16
    lda #5
    bcs 1f
    lda sv+S_MOV
1:  sta sv+S_SHOWN
    rts
.globl stop_shot
stop_shot:
    lda #0
    sta sv+S_MOV
    sta sv+S_SHOWN
    rts
/* T0 = limits[X] + Y (fortegnsbyte) */
limit:
    lda limits,x
    sta sv+T0
    lda limits+1,x
    sta sv+T0+1
    tya
    ldx #T0
    jmp adds

.section ".text.shrun", "ax", @progbits
/* C=1: stadig undervejs og paa banen (pc alive) */
.globl alive
alive:
    lda sv+S_MOV
    beq 1f
    lda sv+S_SHOWN
    cmp #5
    beq 1f
    sec
    rts
1:  clc
    rts

/* C=1: skuddet gik i vandet og er stoppet */
.globl sinks
sinks:
    PUT S_X, S_Y
    jsr liquid
    cmp #1
    bne 1f
    jsr stop_shot
    lda #1
    jsr fx_add          /* plasket (fx.c) */
    sec
    rts
1:  clc
    rts

.globl turn_shot
turn_shot:
    MOV A_X, S_VX
    MOV A_Y, S_VY
    jsr angle
    ldx #S_DIR
    jmp sets

/* Et skud, der falder og vender spidsen (seg = 9). C=1: videre. */
.globl fly_turn
fly_turn:
    lda #9
    sta seg
    jsr fall_shot
    jsr turn_shot
    jsr alive
    bcc 1f
    jsr sinks
    bcs 2f
    sec
    rts
2:  clc
1:  rts

/* ---------- trinnet ---------- */
.section ".text.shtick", "ax", @progbits
.weak s_how
shot_tick:
    lda #0
    sta tick_at
1:  lda tick_at
    jsr load_shot
    lda sv+S_MOV
    bne 2f
    sta sv+S_SHOWN
    beq 4f
2:  ldx #>s_how             /* superlemmens stadie er dens posts bevaegelse */
    beq 5f
    ldx sv+S_TYPE
    cpx #5
    bne 5f
    lda s_how
    sta sv+S_MOV
5:  sta fx_live         /* fx.c skal tegne */
    lda sv+S_SHOWN
    cmp #5
    beq 3f
    lda sv+S_MOV
    sta sv+S_SHOWN
3:  lda sv+S_MOV
    cmp #1
    beq 4f
    lda sv+S_TYPE
    asl
    tax
    lda shot_run,x
    sta call_at
    lda shot_run+1,x
    sta call_at+1
    jsr call_it
4:  jsr store_shot
    inc tick_at
    lda tick_at
    cmp #NSHOTS
    bne 1b
    lda hook_ropes
    sta call_at
    lda hook_ropes+1
    sta call_at+1
    jsr call_it
    jmp flush_plants
call_it:
    .byte 0x4c             /* jmp; en (vektor) paa $xxFF laeser forkert */
call_at: .word 0

/* ---------- det, der saetter sig i jorden ---------- */
.section ".text.shplant", "ax", @progbits
/* A = billede: tegnes ved (LFX, LFY), naar trinnets stempler skylles
 * (pc plant: queue(.., DRAW)) */
.globl plant
plant:
    ldx n_plant
    cpx #NPLANT
    bcs 9f
    sta p_img
    lda dig_count
    sta p_digs,x
    inc n_plant
    lda n_plant
    asl
    asl
    clc
    adc n_plant
    tax                 /* 5 * antallet: pladsen efter den nye */
    lda sv+LFX
    sta plants-5,x
    lda sv+LFX+1
    sta plants-4,x
    lda sv+LFY
    sta plants-3,x
    lda sv+LFY+1
    sta plants-2,x
    lda p_img
    sta plants-1,x
9:  rts

.globl flush_plants
flush_plants:
    lda n_plant
    bne 1f
    rts
1:  jsr flush_digs
    lda dig_last
    sta p_last
    jsr steel_scan          /* common/redraw */
    lda #0
    sta p_at
2:  lda p_at
    asl
    asl
    clc
    adc p_at
    tax
    lda plants,x
    sta p_x
    lda plants+1,x
    sta p_x+1
    lda plants+2,x
    sta p_y
    lda plants+3,x
    sta p_y+1
    lda plants+4,x
    jsr draw_frame
    jsr again
    inc p_at
    lda p_at
    cmp n_plant
    bne 2b
    lda #0
    sta n_plant
    rts

/* Stemplerne, der kom i koe efter det satte (rebkasterens udpakkede), skal ogsaa
 * ligge oven paa det: de skrives igen. */
again:
    ldx p_at
    ldy p_digs,x
    ldx #0
1:  cpy p_last
    bcs 2f
    lda dig_kind,y
    sta dig_kind,x
    lda dig_x,y
    sta dig_x,x
    lda dig_page,y
    sta dig_page,x
    lda dig_y,y
    sta dig_y,x
    lda dig_ypage,y
    sta dig_ypage,x
    inx
    iny
    bne 1b
2:  stx dig_count
    txa
    beq 3f
    sta p_last
    /* de naeste taeller fra det, der nu er flyttet ned */
    ldx p_at
    ldy p_digs,x
    sty p_img
4:  inx
    cpx n_plant
    bcs 5f
    lda p_digs,x
    sec
    sbc p_img
    sta p_digs,x
    jmp 4b
5:  jmp flush_digs
3:  rts
/* A = billede, i (p_x, p_y) */
draw_frame:
    pha
    lsr
    lsr
    clc
    adc #>REU_SHOTFRAMES
    sta reu_addr+1
    pla
    .rept 6
    asl
    .endr
    sta reu_addr
    lda #(REU_SHOTFRAMES >> 16)
    sta reu_addr+2
    lda #<frame_buf
    sta reu_c64
    lda #>frame_buf
    sta reu_c64+1
    lda #36
    sta reu_len
    lda #0
    sta reu_len+1
    lda #0x91
    sta reu_cmd
    jsr reu_transfer
    lda frame_buf+2
    bne 8f
    rts
8:  sta f_rows
    /* hjoernet: + (dx, dy) */
    ldx #0
    lda frame_buf
    bpl 1f
    dex
1:  clc
    adc p_x
    sta p_x
    txa
    adc p_x+1
    sta p_x+1
    ldx #0
    lda frame_buf+1
    bpl 2f
    dex
2:  clc
    adc p_y
    sta p_y
    txa
    adc p_y+1
    sta p_y+1
    lda #4
    sta f_at
3:  ldx f_at
    lda frame_buf,x
    sta f_bits
    lda frame_buf+1,x
    sta f_bits+1
    lda p_x
    sta f_x
    lda p_x+1
    sta f_x+1
    lda #16
    sta f_left
4:  asl f_bits
    rol f_bits+1
    bcc 5f
    lda f_x
    sta t_x
    lda f_x+1
    sta t_x+1
    lda p_y
    sta t_y
    lda p_y+1
    sta t_y+1
    jsr pour_pixel
5:  inc f_x
    bne 6f
    inc f_x+1
6:  dec f_left
    bne 4b
    inc p_y
    bne 7f
    inc p_y+1
7:  inc f_at
    inc f_at
    dec f_rows
    bne 3b
9:  rts

.section ".data.shplant", "aw", @progbits
p_img: .byte 0
p_at: .byte 0
p_last: .byte 0
p_x: .word 0
p_y: .word 0
f_rows: .byte 0
f_at: .byte 0
f_left: .byte 0
f_bits: .word 0
f_x: .word 0
tick_at: .byte 0
frame_buf: .space 36, 0

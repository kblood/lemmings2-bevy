/* Sigtet og de lige skud (bueskytten og rebkasteren; pc: launch, launch_spear,
 * fly_straight, run_spear, game.rs click). aiming (tribe.s): den figur, der
 * sigter, $ff ingen; aim_lock: et klik giver ikke andet. Et skud, der sigtes til, kommer
 * fra museklikket (.ovl.input). */
/* needs: lib/shot, lib/strike */
.include "layout.inc"
.include "tribe.inc"
.include "lib/shot.inc"

.equ REU_SLOPE, 0x5ac00      /* programmets $38206, 1024 byte: haeldningen er hoejst 813 */

.section ".ovl.init", "a", @progbits
    .word aim_init
.section ".ovl.input", "a", @progbits
    .word aim_click

.section ".data", "aw", @progbits
.globl rope_vec

.section ".text.g.sigt.aiminit", "ax", @progbits
aim_init:
    lda #<run_spear
    sta shot_run+6
    lda #>run_spear
    sta shot_run+7
    rts

/* ---------- sigtet ---------- */
.section ".text.g.skud.aimown", "ax", @progbits
/* C=1: ingen sigter */
.globl aim_none
aim_none:
    lda aiming
    cmp #0xff
    beq 3f
    clc
    rts
3:  sec
    rts
/* (lib/shot.s leave_shot) pc leave: en figur med sigtemaerket gaar i en ny tilstand: sigtet slippes
 * for alle, ogsaa naar det nu er en andens */
.globl leave_aim
leave_aim:
    lda xrec+X_STAT
    and #16
    beq 9f
    jsr aim_off
    lda #0xff
    sta aiming
    lda #0
    sta aim_lock
9:  rts
/* figurens sigtemaerke vaek */
.globl aim_off
aim_off:
    lda xrec+X_STAT
    and #0xef
    sta xrec+X_STAT
    rts
.globl aim_done
aim_done:
    jsr aim_off
    lda #0xff
    sta aiming
    lda #0
    sta aim_lock
    sec
    rts
/* indgang i 5 og 0x2d: figuren slipper et gammelt sigte og laaser */
.globl aim_begin
aim_begin:
    lda aiming
    cmp tick_index
    bne 1f
    lda #0xff
    sta aiming
1:  lda #1
    sta aim_lock
    lda xrec+X_STAT
    ora #16
    sta xrec+X_STAT
    rts

/* A/X = tabel, Y = tillaeg: billedet efter musens retning (pc aim_frame) */
.section ".text.g.skud.aimframe", "ax", @progbits
.globl aim_frame
aim_frame:
    sta f_tab
    stx f_tab+1
    sty f_add
    sec
    lda kmouse_x
    sbc px
    sta sv+A_X
    lda kmouse_x+1
    sbc px+1
    sta sv+A_X+1
    sec
    lda kmouse_y
    sbc py
    sta sv+A_Y
    lda kmouse_y+1
    sbc py+1
    sta sv+A_Y+1
    ADDI A_Y, 8
    jsr angle
    and #0xfe
    clc
    adc f_tab
    ldx f_tab+1
    bcc 1f
    inx
1:  ldy #2
    jsr prog_fetch
    clc
    lda prog_buf+1
    adc f_add
    sta frame
    lda prog_buf
    adc #0
    sta frame+1
    rts

.section ".data.aimframe", "aw", @progbits
f_tab: .word 0
f_add: .byte 0

/* ---------- klikket (pc click) ---------- */
.section ".text.res.click", "ax", @progbits
aim_click:
    lda kmouse_click
    beq 1f
    jmp aim_clicked
1:  rts
.section ".text.g.sigt.click", "ax", @progbits
aim_clicked:
    jsr aim_none
    bcs 9f
    lda aiming
    sta tick_index
    jsr record_at
    ldy #15
1:  jsr record
    sta current,y
    dey
    bpl 1b
    jsr xrec_fetch
    lda state
    cmp #0x2d
    bne 3f
    jsr call_rope
    bcc 5f
    dec v2c              /* (6 forsoeg) */
    jmp 7f
3:  jsr launch_spear
    bcc 5f
    dec v2a
    jmp 7f
5:  lda #0xff
    sta aiming
7:  jmp xrec_store
9:  rts
/* i .data: vektoren overlever, at koden hentes igen (lib/seg) */
.section ".data.callrope", "aw", @progbits
call_rope:
    .byte 0x4c
rope_vec: .word shot_rts     /* lib/rope.s */

/* C=1: ikke affyret (pc launch_spear) */
.section ".text.g.sigt.spear", "ax", @progbits
launch_spear:
    jsr free_shot
    bcs 9f
    jsr load_shot
    lda #1
    sta sv+S_MOV
    lda #3
    sta sv+S_TYPE
    lda #(-8 & 0xff)
    jsr from_hand
    jsr aim_at_mouse
    jsr launch
    bcc 2f
    lda #0
    sta sv+S_MOV
    sta sv+S_TYPE
    jsr store_shot
    sec
    rts
2:  jsr store_shot
    clc
9:  rts
/* S_X, S_Y = (px, py + A) */
.globl from_hand
from_hand:
    pha
    lda px
    sta sv+S_X
    lda px+1
    sta sv+S_X+1
    lda py
    sta sv+S_Y
    lda py+1
    sta sv+S_Y+1
    pla
    ldx #S_Y
    jmp adds
.globl aim_at_mouse
aim_at_mouse:
    ldx #3
1:  lda kmouse_x,x
    sta sv+LTX,x
    dex
    bpl 1b
    rts

/* ---------- affyringen (pc launch) ---------- */
.section ".text.g.sigt.launch", "ax", @progbits
/* posten fra (S_X, S_Y) mod (LTX, LTY); C=1: for taet paa eller spidsen i
 * jorden. seg: farten (rebets laengde). */
.globl launch
launch:
    MOV T0, LTX
    SUB T0, S_X           /* dx */
    MOV T1, LTY
    SUB T1, S_Y           /* dy */
    ldx #T0
    jsr small
    bcs 1f
    ldx #T1
    jsr small
    bcs 1f
    sec
    rts
1:  /* dist = rod(dx*dx + dy*dy); square = dy*dy */
    ldx #T1
    jsr square
    ldx #3
2:  lda mp,x
    sta sq,x
    dex
    bpl 2b
    ldx #T0
    jsr square
    clc
    ldx #0
    ldy #4
3:  lda mp,x
    adc sq,x
    sta dn,x
    inx
    dey
    bne 3b
    jsr sqrt
    /* hældningen: (square & $ffff0000 | |dy| << 8) / dist */
    lda sv+T1
    bit sv+T1+1
    bpl 8f
    eor #0xff
    clc
    adc #1
8:  sta dn+1
    lda #0
    sta dn
    lda sq+2
    sta dn+2
    lda sq+3
    sta dn+3
    lda root
    sta dd
    lda root+1
    sta dd+1
    jsr div32
    /* vinklen: sb($38206, haeldningen) >> 2; raekkevidden: sb($401c, v) */
    lda dn
    sta reu_addr
    lda dn+1
    and #3
    clc
    adc #>REU_SLOPE
    sta reu_addr+1
    lda #(REU_SLOPE >> 16)
    sta reu_addr+2
    lda #<reach
    sta reu_c64
    lda #>reach
    sta reu_c64+1
    lda #1
    sta reu_len
    lda #0
    sta reu_len+1
    lda #0x91
    sta reu_cmd
    jsr reu_transfer
    /* (langt over eller under er tallet negativt, og pc'en slaar op i $7fxx) */
    ldx #>0x401c
    lda reach
    bpl 3f
    ldx #>(0x401c + 0x3f00)
3:  lsr
    lsr
    cpx #>0x401c
    beq 3f
    ora #0xc0
3:  clc
    adc #<0x401c
    bcc 4f
    inx
4:  ldy #1
    jsr prog_fetch
    lda prog_buf
    sta reach
    /* fart = dist, hoejst 64; derover forkortes (dx, dy) */
    lda root+1
    bne 5f
    lda root
    cmp #0x41
    bcc 6f
5:  ldx #T0
    jsr shorten
    ldx #T1
    jsr shorten
    lda #0x40
    sta root
    lda #0
    sta root+1
6:  lda root
    sta seg
    lsr
    lsr
    lsr
    sta sv+S_SPD
    lda #0
    sta sv+S_SPD+1
    ldx #T0
    jsr scale
    ldx #T1
    jsr scale
    MOV S_AX, S_X
    ADD S_AX, T0
    MOV S_AY, S_Y
    ADD S_AY, T1
    MOV S_VX, T0
    MOV S_VY, T1
    lda sv+T0+1
    ldx #S_CX
    jsr signof
    lda sv+T1+1
    ldx #S_CY
    jsr signof
    /* flad: |dx| > |dy| */
    ldx #T0
    jsr absx
    ldx #T1
    jsr absx
    ldx #T1
    ldy #T0
    jsr ge16
    lda #2
    ldx #T0
    bcc 7f
    lda #3
    ldx #T1
7:  sta sv+S_MOV
    lda sv+1,x
    lsr
    sta sv+S_ERR+1
    lda sv,x
    ror
    sta sv+S_ERR
    jsr turn_shot
    lda #0x86            /* tabellen $4086 */
    sta t_tab
    lda #0x40
    sta t_tab+1
    MOV AR_X, S_X
    MOV AR_Y, S_Y
    lda sv+S_DIR
    jsr around
    PUT AR_X, AR_Y
    jsr solid_at
    bne 8f
    MOV S_TX, AR_X
    MOV S_TY, AR_Y
    clc
    rts
8:  lda #0
    sta sv+S_MOV
    sec
    rts

.section ".text.g.sigt.aimmath", "ax", @progbits
/* C=1: |sv[x]| >= 16 */
small:
    clc
    lda sv,x
    adc #15
    tay
    lda sv+1,x
    adc #0
    bne 1f
    cpy #31
    bcc 2f
1:  sec
    rts
2:  clc
    rts
/* sv[x] = |sv[x]|, A = lav byte */
absx:
    lda sv+1,x
    bpl 1f
    jsr neg16
1:  lda sv,x
    rts
/* mp = sv[x]^2 */
square:
    lda sv,x
    sta mx
    lda sv+1,x
    sta mx+1
    bpl 1f
    sec
    lda #0
    sbc mx
    sta mx
    lda #0
    sbc mx+1
    sta mx+1
1:  lda mx
    sta my
    lda mx+1
    sta my+1
    jmp mul16
/* S_CX-ord = -1 eller 1 efter fortegnet i A */
signof:
    cmp #0x80
    lda #1
    bcc 1f
    lda #0xff
1:  jmp sets
/* sv[x] = sv[x] * 64 / fart */
shorten:
    stx who
    lda sv+1,x
    sta sign
    jsr absx
    lda #0
    sta dn+3
    lda sv,x
    sta dn
    lda sv+1,x
    sta dn+1
    lda #0
    sta dn+2
    ldy #6
1:  asl dn
    rol dn+1
    rol dn+2
    dey
    bne 1b
    lda root
    sta dd
    lda root+1
    sta dd+1
    jsr div32
    ldx who
    lda dn
    sta sv,x
    lda dn+1
    sta sv+1,x
    lda sign
    bpl 2f
    jmp neg16
2:  rts
/* sv[x] = (sv[x] * reach) >> 6 (16 bit) */
scale:
    stx who
    lda sv+1,x
    eor reach
    sta sign
    jsr absx
    sta mx
    lda sv+1,x
    sta mx+1
    lda reach
    bpl 1f
    eor #0xff
    clc
    adc #1
1:  sta my
    lda #0
    sta my+1
    jsr mul16
    ldx who
    lda mp
    sta sv,x
    lda mp+1
    sta sv+1,x
    lda sign
    bpl 2f
    jsr neg16
2:  ldy #6
3:  lda sv+1,x
    cmp #0x80
    ror sv+1,x
    ror sv,x
    dey
    bne 3b
    rts

.section ".data.aimmath", "aw", @progbits
who: .byte 0
sign: .byte 0
reach: .byte 0
sq: .space 4, 0
.globl mx, my, mp, dn, dd, dr
mx: .space 2, 0
my: .space 2, 0
mp: .space 4, 0
dn: .space 4, 0
dd: .space 2, 0
dr: .space 2, 0
root: .space 2, 0
rem: .space 3, 0
trial: .space 3, 0

.section ".text.g.sigt.mul", "ax", @progbits
/* mp = mx * my (uden fortegn) */
mul16:
    lda #0
    sta mp+2
    sta mp+3
    ldx #16
1:  lsr my+1
    ror my
    bcc 2f
    clc
    lda mp+2
    adc mx
    sta mp+2
    lda mp+3
    adc mx+1
    sta mp+3
    jmp 3f
2:  clc
3:  ror mp+3
    ror mp+2
    ror mp+1
    ror mp
    dex
    bne 1b
    rts

.section ".text.g.sigt.div", "ax", @progbits
/* dn = dn / dd, dr = resten (uden fortegn) */
div32:
    lda #0
    sta dr
    sta dr+1
    ldx #32
1:  asl dn
    rol dn+1
    rol dn+2
    rol dn+3
    rol dr
    rol dr+1
    bcs 2f
    lda dr
    cmp dd
    lda dr+1
    sbc dd+1
    bcc 3f
2:  sec
    lda dr
    sbc dd
    sta dr
    lda dr+1
    sbc dd+1
    sta dr+1
    inc dn
3:  dex
    bne 1b
    rts

.section ".text.g.sigt.sqrt", "ax", @progbits
/* root = isqrt(dn) (dn aendres) */
sqrt:
    ldx #2
    lda #0
    sta root
    sta root+1
1:  sta rem,x
    dex
    bpl 1b
    ldy #16
2:  ldx #2           /* de to oeverste bit over i resten */
3:  asl dn
    rol dn+1
    rol dn+2
    rol dn+3
    rol rem
    rol rem+1
    rol rem+2
    dex
    bne 3b
    asl root
    rol root+1
    /* proeve = 2 * roden + 1 */
    lda root
    asl
    sta trial
    lda root+1
    rol
    sta trial+1
    lda #0
    rol
    sta trial+2
    inc trial
    sec
    lda rem
    sbc trial
    sta trial
    lda rem+1
    sbc trial+1
    sta trial+1
    lda rem+2
    sbc trial+2
    bcc 4f
    sta rem+2
    lda trial+1
    sta rem+1
    lda trial
    sta rem
    inc root
4:  dey
    bne 2b
    rts

/* ---------- lige flugt (pc fly_straight) ---------- */
.section ".text.g.sigt.straight", "ax", @progbits
.globl fly_straight
fly_straight:
    MOV T0, S_VX
    ldx #T0
    jsr absx
    MOV T1, S_VY
    ldx #T1
    jsr absx
    ldy sv+S_SPD
    iny
    sty steps
1:  lda sv+S_MOV
    cmp #2
    bne 3f
    ADD S_X, S_CX
    SUB S_ERR, T1
    lda sv+S_ERR+1
    bpl 5f
    ADD S_Y, S_CY
    ADD S_ERR, T0
    jmp 5f
3:  ADD S_Y, S_CY
    SUB S_ERR, T0
    lda sv+S_ERR+1
    bpl 5f
    ADD S_X, S_CX
    ADD S_ERR, T1
5:  dec steps
    bne 1b
    lda sv+S_TYPE
    cmp #5
    beq 9f
    jmp check_bounds
9:  rts

/* ---------- spyd, pil og reb i luften (pc run_spear) ---------- */
.section ".text.g.skud.runspear", "ax", @progbits
.globl run_spear
run_spear:
    lda sv+S_MOV
    cmp #4
    bne 1f
    lda #0x13
    sta seg
    jsr fall_shot
    jsr alive
    bcs 2f
    rts
2:  jsr turn_shot
    jmp 4f
1:  jsr fly_straight
    lda sv+S_MOV
    bne 2f
    rts
2:  /* forbi maalet: begynd at falde */
    ldx #S_X
    ldy #S_AX
    lda sv+S_CX+1
    jsr past
    bcc 3f
    ldx #S_Y
    ldy #S_AY
    lda sv+S_CY+1
    jsr past
    bcc 3f
    lda #0x13
    sta seg
    MOV TH_X, S_X
    MOV TH_Y, S_Y
    MOV T0, S_VX
    jsr asr3
    MOV TH_VX, T0
    MOV T0, S_VY
    jsr asr3
    MOV TH_VY, T0
    jsr throw_s
    lda #4
    sta sv+S_MOV
3:  lda sv+S_SHOWN
    cmp #5
    beq 9f
4:  jsr sinks
    bcs 9f
    lda #0x86
    sta t_tab
    lda #0x40
    sta t_tab+1
    jsr strike
    bcc 9f
    lda sv+S_DIR
    ldx sv+S_TYPE
    cpx #4
    bne 8f
    clc
    adc #IMG_ROPE
8:  jmp plant
9:  rts
/* C=1: sv[x] er naaet til sv[y] (fortegnet A) */
past:
    cmp #0x80
    bcc 1f
    stx past_x
    sty past_y
    ldx past_y
    ldy past_x
1:  jmp ge16

.section ".data.straight", "aw", @progbits
steps: .byte 0
past_x: .byte 0
past_y: .byte 0

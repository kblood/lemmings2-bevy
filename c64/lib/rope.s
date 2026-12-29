/* Rebene (pc: launch_rope, run_ropes, line_points): 4 reb a hoejst 64 punkter.
 * Punkterne ligger i REU'en; rebet bliver til jord, naar spidsen har sat sig.
 * Det prikkede reb i luften tegner fx.c. */
/* needs: lib/aim */
.include "layout.inc"
.include "tribe.inc"
.include "lib/shot.inc"

.equ REU_ROPES, 0x5a800      /* 4 reb a 256 byte */
.equ NROPES, 4
.equ NLINE, 32

.section ".ovl.init", "a", @progbits
    .word rope_init

.section ".data", "aw", @progbits
/* r_*: et reb pr. plads */
r_used: .space NROPES, 0
r_n:    .space NROPES, 0
r_max:  .space NROPES, 0
r_shot: .space NROPES, 0
r_pos:  .space 4*NROPES, 0   /* sidste ende: x, y */
line:   .space 4*NLINE, 0    /* pc $ce250: punkterne i sidste linje */
ri: .byte 0
nk: .byte 0
nnew: .byte 0
full: .byte 0
pix: .space 4, 0
far: .word 0
shifts: .byte 0
slot: .byte 0

.section ".text.g.sigt.ropeinit", "ax", @progbits
rope_init:
    lda #<r_used
    sta fx_ropes
    lda #>r_used
    sta fx_ropes+1
    lda #<launch_rope
    sta rope_vec
    lda #>launch_rope
    sta rope_vec+1
    lda #<run_ropes
    sta hook_ropes
    lda #>run_ropes
    sta hook_ropes+1
    lda #<run_spear             /* art 4 flyver som spyddet */
    sta shot_run+8
    lda #>run_spear
    sta shot_run+9
    rts

/* C=1: ikke affyret (pc launch_rope). Figuren i current og xrec. */
.section ".text.g.sigt.ropelaunch", "ax", @progbits
launch_rope:
    jsr free_shot
    bcc 1f
    rts
1:  sta slot
    ldx #0
2:  lda r_used,x
    beq 3f
    inx
    cpx #NROPES
    bne 2b
    jmp no_rope
3:  stx ri
    lda slot
    jsr load_shot
    lda #1
    sta sv+S_MOV
    lda #4
    sta sv+S_TYPE
    lda #(-1 & 0xff)
    jsr from_hand
    jsr aim_at_mouse
    jsr widen
    jsr launch
    bcs no_rope
    lda slot
    sta v26
    lda #0
    sta v26+1
    ldx #LTX            /* rebet til venstre: figuren vender tilbage */
    ldy #S_X
    jsr ge16
    bcs 4f
    lda #1
    sta v2a
    lda #0
    sta v2a+1
4:  jsr store_shot
    ldx ri
    lda #1
    sta r_used,x
    lda #0
    sta r_n,x
    lda seg
    sta r_max,x
    lda slot
    sta r_shot,x
    txa
    asl
    asl
    tax
    lda px
    sta r_pos,x
    lda px+1
    sta r_pos+1,x
    sec
    lda py
    sbc #1
    sta r_pos+2,x
    lda py+1
    sbc #0
    sta r_pos+3,x
    clc
    rts
no_rope:
    lda #0
    sta v26
    sta v26+1
    lda slot
    jsr load_shot
    lda #0
    sta sv+S_MOV
    sta sv+S_TYPE
    jsr store_shot
    sec
    rts
/* naere maal flyttes laengere ud i samme retning ($3a70) */
.section ".text.g.sigt.widen", "ax", @progbits
widen:
    MOV T0, LTX
    SUB T0, S_X
    MOV T1, LTY
    SUB T1, S_Y
    MOV LFX, T0         /* dx, dy beholdes */
    MOV LFY, T1
    lda sv+T0+1
    bpl 1f
    ldx #T0
    jsr neg16
1:  lda sv+T1+1
    bpl 2f
    ldx #T1
    jsr neg16
2:  ldx #T0
    ldy #T1
    jsr ge16
    bcs 3f
    MOV T0, T1
3:  lda sv+T0+1
    bne 9f
    lda sv+T0
    cmp #16
    bcc 9f
    cmp #64
    bcs 9f
    sta far
    lda #0
    sta shifts
4:  asl far
    inc shifts
    lda far
    cmp #64
    bcc 4b
    ldy shifts
5:  asl sv+LFX
    rol sv+LFX+1
    asl sv+LFY
    rol sv+LFY+1
    dey
    bne 5b
    MOV LTX, S_X
    ADD LTX, LFX
    MOV LTY, S_Y
    ADD LTY, LFY
9:  rts

.section ".text.g.skud.ropes", "ax", @progbits
run_ropes:
    lda #0
    sta ri
each:
    ldx ri
    lda r_used,x
    bne 1f
    jmp next
1:  lda r_shot,x
    asl
    asl
    asl
    asl
    asl
    tax
    stx srec
    lda shots+S_SHOWN,x
    beq 2f
    cmp #5
    bne 3f
2:  ldx ri
    lda #0
    sta r_used,x
    jmp next
3:  /* linjen fra rebets ende til skuddet */
    lda ri
    asl
    asl
    tay
    ldx #0
4:  lda r_pos,y
    sta sv+LX,x
    iny
    inx
    cpx #4
    bne 4b
    ldx srec
    ldy #0
5:  lda shots+S_X,x
    sta sv+LTX,y
    inx
    iny
    cpy #4
    bne 5b
    lda ri
    asl
    asl
    tax
    ldy #0
6:  lda sv+LTX,y
    sta r_pos,x
    inx
    iny
    cpy #4
    bne 6b
    jsr line_points
    ldx ri
    lda #0
    sta full
    sta nk
7:  ldx ri
    lda nk
    asl
    asl
    clc
    adc #<line
    sta reu_c64
    lda #>line
    adc #0
    sta reu_c64+1
    lda r_n,x
    jsr point_dma_stash
    ldx ri
    inc r_n,x
    lda r_n,x
    cmp r_max,x
    bcs 8f
    inc nk
    lda nk
    cmp nnew
    bne 7b
    /* ikke fuldt: sidder skuddet, bliver rebet til jord */
    ldx srec
    lda shots+S_MOV,x
    bne next
    jsr draw_rope
8:  ldx srec
    lda #0
    sta shots+S_SHOWN,x
    ldx ri
    sta r_used,x
next:
    inc ri
    lda ri
    cmp #NROPES
    beq 9f
    jmp each
9:  rts

draw_rope:
    lda #0
    sta nk
1:  lda #<pix
    sta reu_c64
    lda #>pix
    sta reu_c64+1
    lda nk
    jsr point_dma_fetch
    lda pix
    sta t_x
    lda pix+1
    sta t_x+1
    lda pix+2
    sta t_y
    lda pix+3
    sta t_y+1
    jsr pour_pixel
    inc nk
    ldx ri
    lda nk
    cmp r_n,x
    bcc 1b
    rts

/* A = punktnummer i rebet ri (reu_c64 sat) */
.section ".text.g.skud.ropedma", "ax", @progbits
point_dma_stash:
    ldx #0x90
    bne point_dma
point_dma_fetch:
    ldx #0x91
point_dma:
    stx pd_cmd
    asl
    asl
    sta reu_addr
    lda ri
    clc
    adc #>REU_ROPES
    sta reu_addr+1
    lda #(REU_ROPES >> 16)
    sta reu_addr+2
    lda #4
    sta reu_len
    lda #0
    sta reu_len+1
    lda pd_cmd
    sta reu_cmd
    jmp reu_transfer

/* punkterne paa linjen (LX, LY) -> (LTX, LTY) uden starten; nnew = antallet,
 * mindst 1 (en tom linje tager, hvad der stod der i forvejen) */
.section ".text.g.skud.linepts", "ax", @progbits
line_points:
    jsr line_init
    lda #0
    sta nnew
    tay
1:  sty ly_at
    jsr line_step
    bcc 2f
    ldy ly_at
    lda sv+LX
    sta line,y
    lda sv+LX+1
    sta line+1,y
    lda sv+LY
    sta line+2,y
    lda sv+LY+1
    sta line+3,y
    iny
    iny
    iny
    iny
    inc nnew
    lda nnew
    cmp #NLINE
    bne 1b
2:  lda nnew
    bne 3f
    inc nnew
3:  rts

.section ".data.rope2", "aw", @progbits
srec: .byte 0
pd_cmd: .byte 0
ly_at: .byte 0

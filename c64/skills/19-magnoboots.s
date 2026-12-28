/* Magnoboots (surface.rs magnetic, enter.rs 0x19): gaar rundt om alt.
 * v28: retningen 0-7, v2a: billedets forskydning (hoej), v2c-v2e: hvor den
 * sidst kom videre, og hvor laenge den ikke har.
 * pc'ens jordpeger er altid stedet uden billedets fod, saa den gemmes ikke
 * (foden for billede 0 er 0,0). Afvisningen af andre tilstande, mens figuren
 * vender, staar i asm/tribe.s. */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x19
    .word step19, enter19

.section ".ovl2.text", "ax", @progbits
enter19:
    lda #0x19
    jsr load_anim
    lda #0
    sta v2a+1
    sta v28
    sta v28+1
    sta frame
    sta frame+1
    rts

/* prog_buf = fodens forskydning (dx, dy) for billedet: $68c6 + (f/8)*4 */
foot:
    lda frame
    lsr
    and #0xfc
    clc
    adc #<0x68c6
    ldx #>0x68c6
    bcc 1f
    inx
1:  ldy #4
    jmp prog_fetch
add_foot:
    jsr foot
    clc
    lda px
    adc prog_buf+1
    sta px
    lda px+1
    adc prog_buf
    sta px+1
    clc
    lda py
    adc prog_buf+3
    sta py
    lda py+1
    adc prog_buf+2
    sta py+1
    rts
sub_foot:
    sec
    lda px
    sbc prog_buf+1
    sta px
    lda px+1
    sbc prog_buf
    sta px+1
    sec
    lda py
    sbc prog_buf+3
    sta py
    lda py+1
    sbc prog_buf+2
    sta py+1
    rts

/* ét punkt fra tabellen A/X + Y, i prog_buf */
byte_at:
    sty tmp
    clc
    adc tmp
    bcc 1f
    inx
1:  ldy #1
    jsr prog_fetch
    lda prog_buf
    rts

step19:
    jsr foot            /* det gamle billedes fod */
    lda frame
    clc
    adc #1
    and #7
    sta frame
    jsr sub_foot
    jsr probe
    bne on
drop:
    jsr add_foot
    ldy #0              /* skal den vende, naar den falder af? */
    bit dir+1
    bpl 1f
    ldy #8
1:  sty tmp
    lda v28+1
    clc
    adc tmp
    tay
    lda #<0x6c6c
    ldx #>0x6c6c
    jsr byte_at
    beq 2f
    jsr reverse
2:  lda #0
    sta frame
    sta frame+1
    lda #0x40
    jmp enter_state

on:
    lda v28
    and #7
    bit dir+1
    bpl 1f
    ora #8
1:  sta way
    asl                 /* de fire drejninger: $6876 + vej*4 */
    asl
    clc
    adc #<0x6876
    ldx #>0x6876
    bcc 2f
    inx
2:  ldy #4
    jsr prog_fetch
    ldx #3
3:  lda prog_buf,x
    sta turns,x
    dex
    bpl 3b
    lda frame
    and #7
    sta tmp2
    lda v28
    and #4
    beq 4f
    lda #8
4:  ora tmp2
    tay
    lda #<0x68b6
    ldx #>0x68b6
    jsr byte_at
    bne 5f
    jmp walk_on
    /* kommer den nogen vegne? (v2c, v2e hoej: stedet; v2e lav: antal) */
5:  sec
    lda px
    sbc v2c
    and #0xfc
    bne 6f
    sec
    lda py
    sbc v2e+1
    and #0xfc
    bne 6f
    lda v2e
    clc
    adc #1
    cmp #15
    bne 7f
    jmp drop
7:  sta v2e
    jmp 8f
6:  lda px
    sta v2c
    lda px+1
    sta v2c+1
    lda py
    sta v2e+1
    lda #0
    sta v2e
8:  /* retningens vektorer: hen ad og op */
    ldx way
    lda along_x,x
    sta ax
    lda along_y,x
    sta ay
    lda way
    and #7
    tax
    lda up_x,x
    sta ux
    lda up_y,x
    sta uy
    lda #0
    sta turning
    sta turning+1
    ldx #1              /* solid(hen + op)? */
    ldy #1
    jsr solid_rel
    beq no_up
    ldx #1
    ldy #2
    jsr solid_rel
    beq 9f
    ldx #1              /* drej paa stedet, evt. et skridt frem */
    ldy #0
    jsr solid_rel
    beq 10f
    lda #1
    ldy #0
    jmp 11f
10: lda #0
    tay
11: sta na
    sty nu
    lda turns+3
    sta v28
    lda #0
    sta v28+1
    lda turns+2
    jsr set_turning
    jmp place
9:  ldx #2
    ldy #2
    jsr solid_rel
    beq 12f
    ldx #2
    ldy #3
    jsr solid_rel
    bne 12f
    lda turns+2
    sta v28
    jsr orient
    jmp stay
12: lda #1              /* op og hen */
    sta na
    sta nu
    jmp place
no_up:
    ldx #1
    ldy #0
    jsr solid_rel
    beq 1f
    lda #1
    sta na
    lda #0
    sta nu
    jmp place
1:  ldx #1
    ldy #(-1 & 0xff)
    jsr solid_rel
    bne 2f
    lda turns+1
    sta v28
    lda turns
    jsr set_turning
    jmp stay
2:  ldx #2
    ldy #(-1 & 0xff)
    jsr solid_rel
    bne 3f
    lda turns
    sta v28
    jsr orient
    jmp stay
3:  lda #1
    sta na
    lda #(-1 & 0xff)
    sta nu
    jmp place
stay:
    lda #0
    sta na
    sta nu
place:
    ldx na
    ldy nu
    jsr rel
    lda t_x
    sta px
    lda t_x+1
    sta px+1
    lda t_y
    sta py
    lda t_y+1
    sta py+1
    lda turning+1
    beq walk_on
    lda turning
    asl
    asl
    asl
    ora frame
    sta frame
    jsr add_foot
    jmp orient

walk_on:
    clc
    lda frame
    adc v2a+1
    sta frame
    lda frame+1
    adc #0
    sta frame+1
    jmp add_foot

set_turning:
    sta turning
    lda #1
    sta turning+1
    rts
/* v2a hoej = v28 << 3 */
orient:
    lda v28
    asl
    asl
    asl
    sta v2a+1
    rts

/* t = figuren + X * hen + Y * op (X 0-2, Y -1..3) */
rel:
    stx rx
    sty ry
    lda #0
    sta dx
    sta dy
    ldx rx
    beq 2f
1:  clc
    lda dx
    adc ax
    sta dx
    clc
    lda dy
    adc ay
    sta dy
    dex
    bne 1b
2:  ldx ry
    beq 5f
    bpl 4f
    sec
    lda dx
    sbc ux
    sta dx
    sec
    lda dy
    sbc uy
    sta dy
    jmp 5f
4:  clc
    lda dx
    adc ux
    sta dx
    clc
    lda dy
    adc uy
    sta dy
    dex
    bne 4b
5:  lda dx
    ldy dy
    jmp point
solid_rel:
    jsr rel
    jsr solid_at
    cmp #0
    rts

.section ".ovl2.rodata", "a", @progbits
along_x: .byte 1, 0, -1, 0, 1, -1, -1, 1, -1, 0, 1, 0, -1, 1, 1, -1
along_y: .byte 0, 1, 0, -1, 1, 1, -1, -1, 0, -1, 0, 1, -1, -1, 1, 1
up_x: .byte 0, 1, 0, -1, 1, 1, -1, -1
up_y: .byte -1, 0, 1, 0, -1, 1, 1, -1

.section ".ovl2.data", "aw", @progbits
way: .byte 0
tmp: .byte 0
tmp2: .byte 0
ax: .byte 0
ay: .byte 0
ux: .byte 0
uy: .byte 0
na: .byte 0
nu: .byte 0
rx: .byte 0
ry: .byte 0
dx: .byte 0
dy: .byte 0
turning: .byte 0, 0
turns: .space 4, 0

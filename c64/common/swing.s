/* Gynger og kaeder (swing.rs, objects.rs release_swing, states_b.rs hang): de
 * svinger foer lemmingerne i hvert trin, griber en figur i luften (catch ->
 * tilstand 0x4f) og slipper den ved et klik. Hoveder ($cda90) og led
 * ($cdb1c) ligger i REU'en, hvor banebilledet har pc'ens udgangsstand; leddene
 * skrives ogsaa i objektets dele. Viften bestemmer, hvor vidt de svinger
 * (swing_wide). */
/* kun: 14 */
/* needs: lib/click, lib/wind */
.include "layout.inc"
.include "tribe.inc"
.zeropage __rc4

.equ REU_HEADS, 0x4fa4       /* bank 4: SWINGS, 0x1c byte pr. gynge */
.equ REU_BLOCKS, 0x5030      /* leddenes blokke, 0x140 byte */
.equ LINK_REU, 0x7514        /* pc-adressens lave ord + dette = plads i bank 4 */
.equ LINK_LOW, 0xdb3c        /* foerste led i gynge 0 (lavt ord; hoejt 0x000c) */
.equ REU_SWING, 0x7b200      /* skridt pr. vinkel, +$300 boelgen */
.equ OBJ_BASE, 0xa8fc
.equ ST_COUNT, 8

.section ".ovl.init", "a", @progbits
    .word swing_init
.section ".ovl.input", "a", @progbits
    .word swing_input
.section ".ovl.states", "a", @progbits
    .byte 0x4f
    .word hang, load_anim

.section ".data", "aw", @progbits
count: .byte 0
id: .byte 0
link: .byte 0
links: .byte 0
i: .byte 0
obj: .word 0                 /* postens plads */
rec: .space 8, 0
sh: .space 0x1c, 0           /* gyngens hoved */
bh: .space 0x20, 0           /* blokkens hoved */
ent: .space 0x20, 0          /* et led */
prev: .space 4, 0            /* forrige leds +$18 */
step: .space 4, 0            /* dx, dy */
wave: .byte 0
ang: .word 0
prod: .word 0
mul: .word 0
swx: .word 0
swy: .word 0
part: .word 0                /* delens plads */
gauge: .space 4, 0
pos: .space 4, 0
done_n: .byte 0
done_lo: .space 9, 0         /* led (lavt ord), der har sluppet en figur */
done_hi: .space 9, 0
left: .byte 0
base_lo: .byte 0x00, 0x40, 0x80, 0xc0, 0x00
base_hi: .byte 0x00, 0x01, 0x02, 0x03, 0x05
head_at: .byte 0, 0x1c, 0x38, 0x54, 0x70

.section ".text", "ax", @progbits
/* gyngerne nummereres i posternes raekkefoelge (art 0), hoejst 5 */
swing_init:
    lda #0
    sta count
    sta obj
    sta obj+1
1:  lda obj
    ldx obj+1
    jsr obj_at
    lda #<rec
    ldx #>rec
    ldy #8
    jsr fetch
    lda rec
    ora rec+1
    beq 3f
    lda rec+4
    ora rec+5
    bne 2f
    lda count
    cmp #5
    bcs 2f
    inc count
2:  clc
    lda obj
    adc rec+2
    sta obj
    lda obj+1
    adc rec+3
    sta obj+1
    jmp 1b
3:  lda #<swing_tick
    sta hook_pre
    lda #>swing_tick
    sta hook_pre+1
    lda #<catch
    sta hook_catch
    lda #>catch
    sta hook_catch+1
    rts

/* reu_addr: A/X = plads i bank 4 */
obj_at:
    sta reu_addr
    stx reu_addr+1
    lda #(REU_OBJECTS >> 16)
    sta reu_addr+2
    rts
/* A/X = buffer, Y = antal */
fetch:
    pha
    lda #0x91
    sta reu_cmd
    pla
    jmp dma
store:
    pha
    lda #0x90
    sta reu_cmd
    pla
dma:
    sta reu_c64
    stx reu_c64+1
    sty reu_len
    lda #0
    sta reu_len+1
    jmp reu_transfer

/* reu_addr = gyngens hoved */
head_addr:
    ldx id
    clc
    lda head_at,x
    adc #<REU_HEADS
    sta reu_addr
    lda #>REU_HEADS
    adc #0
    sta reu_addr+1
    lda #(REU_OBJECTS >> 16)
    sta reu_addr+2
    rts
/* reu_addr = gyngens blok */
block_addr:
    ldx id
    clc
    lda base_lo,x
    adc #<REU_BLOCKS
    sta reu_addr
    lda base_hi,x
    adc #>REU_BLOCKS
    sta reu_addr+1
    lda #(REU_OBJECTS >> 16)
    sta reu_addr+2
    rts
/* reu_addr = led nr. link */
link_addr:
    jsr block_addr
    lda link
    clc
    adc #1
    ldx #0
    stx mul+1
    ldx #5
1:  asl
    rol mul+1
    dex
    bne 1b
    clc
    adc reu_addr
    sta reu_addr
    lda mul+1
    adc reu_addr+1
    sta reu_addr+1
    rts

/* A = hvor vidt den skal svinge (pc run_swings): min(vind vandret >> 3, $43)
 * + 4 i gyngens ophaeng. px/py maa bruges: figurerne hentes bagefter. */
swing_wide:
    lda sh
    sta px
    lda sh+1
    sta px+1
    lda sh+2
    sta py
    lda sh+3
    sta py+1
    lda #0x26
    jsr wind
    lda w_x+1
    ldx #3
1:  lsr
    ror w_x
    dex
    bne 1b
    cmp #0
    bne 2f
    lda w_x
    cmp #0x43
    bcc 3f
2:  lda #0x43
3:  clc
    adc #4
    rts

/* ---------- hvert trin, foer lemmingerne ($2d34) ---------- */
swing_tick:
    lda #0
    sta id
1:  lda id
    cmp count
    bcc 2f
    rts
2:  jsr run_swing
    inc id
    bne 1b

run_swing:
    jsr head_addr
    lda #<sh
    ldx #>sh
    ldy #0x1c
    jsr fetch
    jsr block_addr
    lda #<bh
    ldx #>bh
    ldy #0x20
    jsr fetch
    jsr swing_wide
    sta sh+0x14
    lda #0
    sta sh+0x15
    /* foerste leds del; tre dele foer den viser styrken (tegnes i redraw.s) */
    sec
    lda sh+0x1a
    sbc #<OBJ_BASE
    sta part
    lda sh+0x1b
    sbc #>OBJ_BASE
    sta part+1
    lda bh+0x1b
    sta gauge+1
    lda bh+0x1a
    lsr gauge+1
    ror
    lsr gauge+1
    ror
    lsr gauge+1
    ror
    sta gauge
    sec
    lda part
    sbc #<(0x18-6)
    tax
    lda part+1
    sbc #0
    stx reu_addr
    sta reu_addr+1
    lda #(REU_OBJECTS >> 16)
    sta reu_addr+2
    lda #<gauge
    ldx #>gauge
    ldy #2
    jsr store

    lda bh+0x1a
    cmp sh+0x14
    beq turn
    dec sh+0x16
    bne slow
    lda sh+0x14
    cmp bh+0x1a
    bcs 1f
    lda bh+0x1a
    sec
    sbc #2
    jmp 2f
1:  lda bh+0x1a
    clc
    adc #8
    cmp #0x43
    bcc 2f
    lda #0x43
2:  sta bh+0x1a
    lda #8
    sta sh+0x16
    lda #0
    sta sh+0x17
slow:
    /* +$18 = (styrke - 4) >> 5 med fortegn */
    sec
    lda bh+0x1a
    sbc #4
    sta bh+0x18
    lda bh+0x1b
    sbc #0
    ldx #5
3:  cmp #0x80
    ror
    ror bh+0x18
    dex
    bne 3b
    sta bh+0x19
turn:
    /* fasen -= +$18 * 2 + farten */
    lda bh+0x18
    asl
    sta prod
    lda bh+0x19
    rol
    sta prod+1
    clc
    lda prod
    adc sh+0x10
    sta prod
    lda prod+1
    adc sh+0x11
    sta prod+1
    sec
    lda sh+0xe
    sbc prod
    sta sh+0xe
    lda sh+0xf
    sbc prod+1
    sta sh+0xf

    ldx #3
4:  lda bh+0x18,x
    sta prev,x
    dex
    bpl 4b
    lda bh+4
    sta swx
    lda bh+5
    sta swx+1
    lda bh+6
    sta swy
    lda bh+7
    sta swy+1
    lda bh+0x16
    sta ang
    lda bh+0x17
    sta ang+1
    /* 1 til 9 led */
    lda sh+0x12
    bne 5f
    lda #1
5:  cmp #9
    bcc 6f
    lda #9
6:  sta links
    lda #0
    sta link
7:  jsr run_link
    clc
    lda part
    adc #8
    sta part
    bcc 8f
    inc part+1
8:  inc link
    lda link
    cmp links
    bcc 7b
    jsr head_addr
    lda #<sh
    ldx #>sh
    ldy #0x1c
    jsr store
    jsr block_addr
    lda #<bh
    ldx #>bh
    ldy #0x20
    jmp store

.section ".text.link", "ax", @progbits
run_link:
    jsr link_addr
    lda #<ent
    ldx #>ent
    ldy #0x20
    jsr fetch
    /* boelgen: (link * 8 + fase >> 1) & $ff */
    lda sh+0xf
    lsr
    lda sh+0xe
    ror
    sta wave
    lda link
    asl
    asl
    asl
    clc
    adc wave
    sta reu_addr
    lda #>(REU_SWING + 0x300)
    sta reu_addr+1
    lda #(REU_SWING >> 16)
    sta reu_addr+2
    lda #<wave
    ldx #>wave
    ldy #1
    jsr fetch
    /* -15..15: leddet tager forrige leds vaerdier */
    lda wave
    clc
    adc #15
    cmp #31
    bcs 1f
    ldx #3
2:  lda prev,x
    sta ent+0x18,x
    dex
    bpl 2b
1:  jsr get_step
    clc
    lda swx
    adc step
    sta swx
    lda swx+1
    adc step+1
    sta swx+1
    clc
    lda swy
    adc step+2
    sta swy
    lda swy+1
    adc step+3
    sta swy+1
    /* vinklen: (link << +$18) + +$1a */
    lda link
    sta mul
    lda #0
    sta mul+1
    lda ent+0x18
    and #15
    tax
    beq 4f
3:  asl mul
    rol mul+1
    dex
    bne 3b
4:  clc
    lda mul
    adc ent+0x1a
    sta mul
    lda mul+1
    adc ent+0x1b
    sta mul+1
    /* * boelgen (med fortegn), de lave 16 bit */
    lda #0
    sta prod
    sta prod+1
    lda wave
    bpl 5f
    eor #0xff
    clc
    adc #1
5:  ldx #8
6:  asl prod
    rol prod+1
    asl
    bcc 7f
    tay
    clc
    lda prod
    adc mul
    sta prod
    lda prod+1
    adc mul+1
    sta prod+1
    tya
7:  dex
    bne 6b
    lda wave
    bpl 8f
    sec
    lda #0
    sbc prod
    sta prod
    lda #0
    sbc prod+1
    sta prod+1
8:  /* ((p >> 6) + 4) & $1fc */
    ldx #6
9:  lsr prod+1
    ror prod
    dex
    bne 9b
    clc
    lda prod
    adc #4
    and #0xfc
    sta ang
    lda prod+1          /* menten fra +4 */
    adc #0
    and #1
    sta ang+1
    jsr get_step
    clc
    lda swx
    adc step
    sta swx
    lda swx+1
    adc step+1
    sta swx+1
    clc
    lda swy
    adc step+2
    sta swy
    lda swy+1
    adc step+3
    sta swy+1
    lda ang
    sta ent+0x16
    lda ang+1
    sta ent+0x17
    /* vinklens historie rykker et ord */
    ldx #0
10: lda ent+0xe,x
    sta ent+0xc,x
    inx
    cpx #8
    bne 10b
    lda ang+1
    sta mul+1
    lda ang
    lsr mul+1
    ror
    lsr mul+1
    ror
    lsr mul+1
    ror
    sta ent+0x14
    sta gauge           /* delens billede */
    lda #0
    sta ent+0x15
    sta gauge+1
    /* farten og stedet */
    sec
    lda swx
    sbc ent+4
    sta ent+8
    lda swx+1
    sbc ent+5
    sta ent+9
    sec
    lda swy
    sbc ent+6
    sta ent+0xa
    lda swy+1
    sbc ent+7
    sta ent+0xb
    lda swx
    sta ent+4
    lda swx+1
    sta ent+5
    lda swy
    sta ent+6
    lda swy+1
    sta ent+7
    /* (x >> 7) + gyngens x */
    lda swx
    asl
    lda swx+1
    ldx #0
    rol
    bcc 11f
    dex
11: clc
    adc sh
    sta ent
    sta pos
    txa
    adc sh+1
    sta ent+1
    sta pos+1
    lda swy
    asl
    lda swy+1
    ldx #0
    rol
    bcc 12f
    dex
12: clc
    adc sh+2
    sta ent+2
    sta pos+2
    txa
    adc sh+3
    sta ent+3
    sta pos+3
    jsr link_addr
    lda #<ent
    ldx #>ent
    ldy #0x20
    jsr store
    ldx #3
13: lda ent+0x18,x
    sta prev,x
    dex
    bpl 13b
    /* delen: x, y og billedet */
    lda part
    ldx part+1
    jsr obj_at
    lda #<pos
    ldx #>pos
    ldy #4
    jsr store
    clc
    lda part
    adc #6
    ldx part+1
    bcc 14f
    inx
14: jsr obj_at
    lda #<gauge
    ldx #>gauge
    ldy #2
    jmp store

/* step = tabellens to ord for vinklen ang (0..$1fc) */
get_step:
    clc
    lda ang
    adc #<REU_SWING
    sta reu_addr
    lda ang+1
    adc #>REU_SWING
    sta reu_addr+1
    lda #(REU_SWING >> 16)
    sta reu_addr+2
    lda #<step
    ldx #>step
    ldy #4
    jmp fetch

.section ".text.catch", "ax", @progbits
/* ---------- grib (find_swing): figuren er i luften i (px, py) ---------- */
catch:
    lda #0
    sta id
next_swing:
    lda id
    cmp count
    bcc 1f
    rts
1:  jsr head_addr
    lda #<sh
    ldx #>sh
    ldy #0x1c
    jsr fetch
    /* inden for kassen: x >= +8, y >= +$a, x <= +4, y <= +6 */
    ldy #8
    ldx #0
    jsr ge_head
    bcc 0f
    ldy #0xa
    ldx #2
    jsr ge_head
    bcc 0f
    ldy #4
    ldx #0
    jsr le_head
    bcc 0f
    ldy #6
    ldx #2
    jsr le_head
    bcc 0f
    jmp 1f
0:  jmp miss
1:
    lda sh+0x14
    lsr
    lsr
    lsr
    lsr
    sta wave            /* bredden */
    lda sh+0x12
    bne 2f
    lda #1
2:  sta links
    lda #0
    sta link
3:  jsr link_addr
    lda #<ent
    ldx #>ent
    ldy #4
    jsr fetch
    /* x - ex - 5 + bredden i 0..6 + 2 * bredden */
    sec
    lda px
    sbc ent
    sta mul
    lda px+1
    sbc ent+1
    sta mul+1
    sec
    lda mul
    sbc #5
    sta mul
    lda mul+1
    sbc #0
    sta mul+1
    clc
    lda mul
    adc wave
    sta mul
    lda mul+1
    adc #0
    bne 5f
    lda wave
    asl
    clc
    adc #6
    cmp mul
    bcc 5f
    /* y - ey - 10 i 0..12 */
    sec
    lda py
    sbc ent+2
    sta mul
    lda py+1
    sbc ent+3
    sta mul+1
    sec
    lda mul
    sbc #10
    sta mul
    lda mul+1
    sbc #0
    bne 5f
    lda mul
    cmp #13
    bcc grab
5:  inc link
    lda link
    cmp links
    bcs miss
    jmp 3b
miss:
    inc id
    jmp next_swing

grab:
    /* v28/v2a = leddets adresse, v2c = gyngen */
    lda link
    clc
    adc #0
    sta mul
    lda #0
    sta mul+1
    ldx #5
1:  asl mul
    rol mul+1
    dex
    bne 1b
    ldx id
    clc
    lda mul
    adc base_lo,x
    sta mul
    lda mul+1
    adc base_hi,x
    sta mul+1
    clc
    lda mul
    adc #<LINK_LOW
    sta v2a
    lda mul+1
    adc #>LINK_LOW
    sta v2a+1
    lda #0x0c
    sta v28
    lda #0
    sta v28+1
    sta v2c+1
    lda id
    sta v2c
    jsr hang
    lda #0x4f
    jmp enter_state

/* C sat, hvis figurens px/py (X = 0/2) >= hovedets ord Y */
ge_head:
    lda px,x
    cmp sh,y
    lda px+1,x
    sbc sh+1,y
    bvc 1f
    eor #0x80
1:  eor #0x80
    asl
    rts
le_head:
    lda sh,y
    cmp px,x
    lda sh+1,y
    sbc px+1,x
    bvc 1f
    eor #0x80
1:  eor #0x80
    asl
    rts

/* reu_addr = leddet i figurens v2a, + A */
held_addr:
    clc
    adc v2a
    tax
    lda v2a+1
    adc #0
    tay
    txa
    clc
    adc #<LINK_REU
    sta reu_addr
    tya
    adc #>LINK_REU
    sta reu_addr+1
    lda #(REU_OBJECTS >> 16)
    sta reu_addr+2
    rts

/* ---------- tilstand 0x4f (hang, $6408) ---------- */
hang:
    lda #0
    jsr held_addr
    lda #<ent
    ldx #>ent
    ldy #0xe
    jsr fetch
    lda ent+0xd
    lsr
    sta frame+1
    lda ent+0xc
    ror
    sta frame
    /* punktet paa $642e + billede * 4 (hoej byte foerst) */
    lda frame+1
    sta mul+1
    lda frame
    asl
    rol mul+1
    asl
    rol mul+1
    clc
    adc #<0x642e
    pha
    lda mul+1
    adc #>0x642e
    tax
    pla
    ldy #4
    jsr prog_fetch
    clc
    lda ent
    adc #7
    sta px
    lda ent+1
    adc #0
    sta px+1
    clc
    lda px
    adc prog_buf+1
    sta px
    lda px+1
    adc prog_buf
    sta px+1
    clc
    lda ent+2
    adc #12
    sta py
    lda ent+3
    adc #0
    sta py+1
    clc
    lda py
    adc prog_buf+3
    sta py
    lda py+1
    adc prog_buf+2
    sta py+1
    rts

.section ".text.release", "ax", @progbits
/* ---------- klik (release_swing) ---------- */
swing_input:
    lda kmouse_click
    beq 9f
    jsr click_link
    bcc 9f
    cmp #14
    bne 9f
    clc
    lda click_obj
    adc #6
    tay
    lda click_obj+1
    adc #0
    tax
    tya
    jsr obj_at
    lda #<rec
    ldx #>rec
    ldy #2
    jsr fetch
    lda rec
    sta id
    jmp release
9:  rts

release:
    lda #0x2f
    jsr snd
    lda #0
    sta done_n
    sta tick_index
    lda core_state+ST_COUNT
    sta left
    bne 0f
    rts
0:  jsr first_record
1:  ldy #15
2:  lda (__rc4),y
    sta current,y
    dey
    bpl 2b
    lda state
    cmp #0x4f
    bne 7f
    jsr xrec_fetch
    lda v2c
    cmp id
    bne 7f
    lda v2c+1
    bne 7f
    ldx done_n
3:  dex
    bmi 4f
    lda done_lo,x
    cmp v2a
    bne 3b
    lda done_hi,x
    cmp v2a+1
    bne 3b
    beq 7f
4:  ldx done_n
    cpx #9
    bcs 5f
    lda v2a
    sta done_lo,x
    lda v2a+1
    sta done_hi,x
    inc done_n
5:  lda #8              /* leddets fart, >> 7 */
    jsr held_addr
    lda #<step
    ldx #>step
    ldy #4
    jsr fetch
    lda #0x41
    jsr enter_state
    lda step+2
    asl
    lda step+3
    rol
    tax
    lda step
    asl
    lda step+1
    rol
    jsr set_velocity
    jsr store_record
    jsr xrec_store
    lda #0x1c
    jsr snd
7:  inc tick_index
    jsr next_record
    dec left
    beq 9f
    jmp 1b
9:  rts

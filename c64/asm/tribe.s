/* Det faelles for alle stammer: banens maal, tabellerne over tilstande,
 * overlayet og det almindelige trin (spejler l2-sim: game.rs run_ticks,
 * contact.rs, enter.rs). Classic (stamme 0) gaar sin egen vej i core.s og
 * bruger kun tabellerne og maalene herfra. */
.include "layout.inc"
.include "tribe.inc"

.equ ST_ENTRANCES, 14
.equ ST_TOTAL, 10
.equ ST_RATE, 12
.equ ST_SECONDS, 2
.equ ST_GIVE, 18
.equ ST_COUNT, 8

/* hent/gem med konstant adresse */
.macro dma cmd, c64, reu, len
    lda #<(\c64)
    sta reu_c64
    lda #>(\c64)
    sta reu_c64+1
    lda #<(\reu)
    sta reu_addr
    lda #>(\reu)
    sta reu_addr+1
    lda #((\reu) >> 16)
    sta reu_addr+2
    lda #<(\len)
    sta reu_len
    lda #>(\len)
    sta reu_len+1
    lda #\cmd
    sta reu_cmd
    jsr reu_transfer
.endm

.section ".zp.bss", "aw", @nobits
lptr: .space 2

/* Banestart ligger i startstykket (link.ld: .startov). */
.section ".text.start.tribe", "ax", @progbits

/* Kaldes sidst i core_init. */
.globl tribe_init
tribe_init:
    lda #0
    sta core_missing
    sta assigned
    sta tribe
    sta dig_past            /* terrain.s: nye stempler i en ny bane */
    sta fx_live             /* effekterne: overlayet saetter pegerne */
    sta fx_count
    ldx #5
6:  sta fx_shots,x
    dex
    bpl 6b
    /* krogene: overlayet (common/) saetter sine egne ved banestart */
    lda #1
    sta xrec_in             /* Classic henter den aldrig */
    ldx #MAX_LEMS-1
    lda #0x0f               /* passer ingen celle, heller ikke i x < 0 ($ff) */
5:  sta seen_x,x
    dex
    bpl 5b
    ldx #hook_count*2-2
8:  lda #<no_object
    sta hooks,x
    lda #>no_object
    sta hooks+1,x
    dex
    dex
    bpl 8b
    ldx #8
7:  lda #<no_hook
    sta hook_pre,x
    lda #>no_hook
    sta hook_pre+1,x
    dex
    dex
    bpl 7b
    lda #<no_ice
    sta hook_ice
    lda #>no_ice
    sta hook_ice+1
    lda #<no_explode
    sta hook_explode
    lda #>no_explode
    sta hook_explode+1
    ldx #kmouse_end-kmouse_x-1
    lda #0
9:  sta kmouse_x,x
    dex
    bpl 9b
    sta aim_lock
    lda #0xff
    sta aiming
    lda #<no_music
    sta hook_music
    lda #>no_music
    sta hook_music+1
    dma 0x91, level_header, REU_LEVEL, 20
    ldx #3
1:  lda level_header,x
    cmp level_magic,x
    bne no_header
    dex
    bpl 1b
    lda level_header+4
    sta map_cols
    lda level_header+5
    sta map_rows
    lda level_header+6
    sta tribe
    lda level_header+7
    sta core_state+ST_RATE
    lda level_header+8
    sta core_state+ST_SECONDS
    lda level_header+9
    sta core_state+ST_ENTRANCES
    lda level_header+10
    sta core_state+ST_TOTAL
    jmp tables
/* gamle billeder og proever uden hoved: en Classic-bane */
no_header:
    lda #82
    sta map_cols
    lda #24
    sta map_rows
    /* ingen graenser uden hoved, kun bunden */
    ldx #7
1:  lda no_limits,x
    sta level_header+12,x
    dex
    bpl 1b

/* rowlo/rowhi[i] = i * cols*2 (ord -> byte), cellrow[i] = i * cols*16 */
tables:
    lda map_cols
    asl
    sta row_stride
    ldx #0
    lda #0
    sta lptr
    sta lptr+1
1:  lda lptr
    sta rowlo,x
    clc
    adc row_stride
    sta lptr
    lda lptr+1
    sta rowhi,x
    adc #0
    sta lptr+1
    inx
    bne 1b
    /* cols*16 = stride*8 */
    lda row_stride
    sta map_w
    lda #0
    sta map_w+1
    .rept 3
    asl map_w
    rol map_w+1
    .endr
    lda map_rows
    sta map_h
    lda #0
    sta map_h+1
    .rept 3
    asl map_h
    rol map_h+1
    .endr
    lda #0
    sta lptr
    sta lptr+1
    tax
2:  lda lptr
    sta cellrow_lo,x
    clc
    adc map_w
    sta lptr
    lda lptr+1
    sta cellrow_hi,x
    adc map_w+1
    sta lptr+1
    inx
    cpx #CELL_ROWS
    bne 2b
    dma 0x91, mask_first, REU_MASKFIRST, 16

    /* alle tilstande: ikke flyttet */
    ldx #NSTATES
3:  lda #<step_missing
    sta step_lo-1,x
    lda #>step_missing
    sta step_hi-1,x
    lda #<enter_missing
    sta enter_lo-1,x
    lda #>enter_missing
    sta enter_hi-1,x
    dex
    bne 3b
    lda #<res_states
    ldx #>res_states
    jsr apply_list
    lda #<res_enters
    ldx #>res_enters
    jsr apply_list
    lda tribe
    bne 4f
    jmp load_overlay         /* Classic: kun common/anim.s */
4:  lda #<tribe_states
    ldx #>tribe_states
    jsr apply_list
    jmp load_overlay

/* A/X = liste af {tilstand, trin, indgang}, slut ved $FF; 0 = lad staa. */
apply_list:
    sta lptr
    stx lptr+1
apply_next:
    ldy #0
    lda (lptr),y
    cmp #0xff
    beq apply_done
    tax
    ldy #1
    lda (lptr),y
    iny
    ora (lptr),y
    beq 1f
    lda (lptr),y
    sta step_hi,x
    dey
    lda (lptr),y
    sta step_lo,x
1:  ldy #3
    lda (lptr),y
    iny
    ora (lptr),y
    beq 2f
    lda (lptr),y
    sta enter_hi,x
    dey
    lda (lptr),y
    sta enter_lo,x
2:  clc
    lda lptr
    adc #5
    sta lptr
    bcc apply_next
    inc lptr+1
    bne apply_next
apply_done:
    rts

/* Kopierer stammens kode fra REU'en og melder den til. */
load_overlay:
    dma 0x91, ovl_header, REU_OVERLAY, 16
    ldx #3
1:  lda ovl_header,x
    cmp ovl_magic,x
    bne 2f
    lda ovl_header+6,x
    cmp ovl_id,x
    bne 2f
    dex
    bpl 1b
    lda ovl_header+4
    cmp tribe
    beq 3f
2:  lda tribe                /* Classic klarer sig uden */
    beq 9f
    lda #MISSING_OVERLAY
    jmp missing
9:  rts
/* de tre dele ligger efter hinanden i REU'en, laengderne fra hovedets byte 10 */
3:  lda #<(REU_OVERLAY+16)
    sta reu_addr
    lda #>(REU_OVERLAY+16)
    sta reu_addr+1
    lda #(REU_OVERLAY >> 16)
    sta reu_addr+2
    ldx #0
4:  lda part_at,x
    sta reu_c64
    lda part_at+1,x
    sta reu_c64+1
    lda ovl_header+10,x
    sta reu_len
    lda ovl_header+11,x
    sta reu_len+1
    ora reu_len
    beq 6f
    lda #0x91
    sta reu_cmd
    jsr reu_transfer
    clc
    lda reu_addr
    adc reu_len
    sta reu_addr
    lda reu_addr+1
    adc reu_len+1
    sta reu_addr+1
6:  inx
    inx
    cpx #6
    bne 4b
5:  lda OVL1
    ldx OVL1+1
    jsr apply_list
    ldx #2
    jmp run_list

.section ".text.kern", "ax", @progbits
/* X = listens plads i hovedet (2 start, 4 trin, 6 mus). Classic har ingen
 * regler i sit overlay, og uden overlay er hovedet ikke hentet. */
rule_list:
    lda tribe
    beq 2f
    lda core_missing
    cmp #MISSING_OVERLAY
    beq 2f
/* listen af rutiner, slut ved 0 */
run_list:
    lda OVL1,x
    sta list_at
    lda OVL1+1,x
    sta list_at+1
1:  lda list_at
    sta lptr
    lda list_at+1
    sta lptr+1
    ldy #0
    lda (lptr),y
    sta call_vec
    iny
    lda (lptr),y
    sta call_vec+1
    ora call_vec
    beq 2f
    clc
    lda list_at
    adc #2
    sta list_at
    bcc 3f
    inc list_at+1
3:  jsr call
    jmp 1b
2:  rts
call:
    jmp (call_vec)

/* ---------- indgang i en tilstand (PC: start_state) ---------- */
/* A = tilstanden/evnen. assigned = 1, naar spilleren giver den; ent_ok
 * nulstilles af rutinen, hvis den afvises. */
.globl enter_state
enter_state:
    sta ent_state
    jsr xrec_need
    tax
    lda #0
    sta snd_own
    lda #1
    sta ent_ok
    /* magnoboots (0x19), mens figuren vender (billede > 7): kun drukning,
     * bombe og 0x80 faar den ud af dem */
    lda state
    cmp #0x19
    bne 1f
    lda frame
    cmp #8
    bcc 1f
    cpx #0x5d
    beq 1f
    cpx #0x18
    beq 1f
    cpx #0x80
    beq 1f
    lda #0
    sta ent_ok
    rts
1:  cpx #NSTATES
    bcs enter_missing
    lda enter_lo,x
    sta enter_vec
    lda enter_hi,x
    sta enter_vec+1
    txa
    jmp (enter_vec)
enter_missing:
    lda #0
    sta ent_ok
    lda ent_state
    jmp missing
step_missing:
    lda state
/* Foerste mangel huskes. */
.globl missing
missing:
    ldx core_missing
    bne 1f
    sta core_missing
1:  rts

e_walk:
    jmp enter_walk
e_plain:
    jmp load_anim
e_fall:
    jmp enter_fall
e_climb:
    ldy #8
    ldx assigned
    bne grant
    jmp load_anim
e_float:
    ldy #4
    ldx assigned
    bne grant
    ldx #0
    stx v28
    stx v28+1
    stx counter         /* float_step's plads i tabellen (pc: v28) */
    jmp load_anim
/* PC grant(): en permanent evne; afvises, hvis den allerede haves. */
.globl grant
grant:
    sty grant_bit
    tya
    and abilities
    beq 1f
    lda #0
    sta ent_ok
1:  lda abilities
    ora grant_bit
    sta abilities
    rts
e_build:
    ldx #12
    stx counter
    stx v28
    jmp load_anim
e_explode:
    ldx assigned
    beq e_plain
    ldx tick_index
    lda fuses,x
    bne 1f
    lda #75
    sta fuses,x
    rts
1:  lda #0
    sta ent_ok
    rts
e_stun:
    ldx #1
    stx v28+1
    jmp load_anim
e_exit:
    lda tribe
    clc
    adc #0x50
    jmp load_anim
/* $47a4: vandoverfladen er det oeverste vandpunkt hoejst 8 over punktet. */
e_water:
    lda #0
    sta surf_n
1:  lda px
    sta t_x
    lda px+1
    sta t_x+1
    sec
    lda py
    sbc surf_n
    sta t_y
    lda py+1
    sbc #0
    sta t_y+1
    jsr cell_fetch
    lda cell_buf+1
    and #0x18
    cmp #0x10
    bne 2f
    inc surf_n
    lda surf_n
    cmp #9
    bne 1b
    jmp enter_walk
2:  lda surf_n
    bne 3f
    jmp enter_walk
3:  sec
    lda py
    sbc surf_n
    sta py
    lda py+1
    sbc #0
    sta py+1
    inc py
    bne 4f
    inc py+1
4:  lda #0x5d
    jmp load_anim

/* Faelles for alle stammer undtagen Classic: drukning (PC 0x5d). */
drown_tribe:
    lda frame
    cmp #15
    bcc 1f
    inc gone
    inc no_contact
    rts
1:  inc frame
    jsr beside
    lda dir
    asl
    asl
    ldy #0
    jsr point
    jsr liquid
    cmp #1
    beq 2f
    jmp reverse
2:  rts

/* ---------- hjaelpere til stammernes kode ---------- */
/* Som point, men dx spejles, naar figuren gaar til venstre (x + dx*dir). */
.globl point_dir
point_dir:
    bit dir+1
    bpl point
    eor #0xff
    clc
    adc #1
/* t_x = px + A, t_y = py + Y (begge fortegnsbytes) */
.globl point
point:
    ldx #0
    cmp #0x80
    bcc 1f
    dex
1:  clc
    adc px
    sta t_x
    txa
    adc px+1
    sta t_x+1
    ldx #0
    tya
    bpl 2f
    dex
2:  clc
    adc py
    sta t_y
    txa
    adc py+1
    sta t_y+1
    rts

/* cell_buf = cellen ved (t_x, t_y), som PC cell(): raekker over 89 er
 * raekke 0; udenfor banen er den tom. */
.globl cell_fetch
cell_fetch:
    /* raekken = y >> 3 */
    ldx t_y+1
    cpx #3              /* >= 768: som negative tal, raekke 0 */
    bcs cell_row0
    lda t_y
    lsr
    lsr
    lsr
    ora shl5,x
    cmp map_rows
    bcs cell_none
    tax
    .byte 0x2c          /* spring ldx over */
cell_row0:
    ldx #0
    /* (raekke * soejler * 16 + x) / 4, uden x' lave bits */
    lda t_x+1
    bmi cell_none
    lda t_x
    and #0xf0
    clc
    adc cellrow_lo,x
    sta lptr
    lda cellrow_hi,x
    adc t_x+1
    lsr
    ror lptr
    lsr
    ror lptr
    clc
    adc #>REU_CELLS
    sta reu_addr+1
    lda lptr
    sta reu_addr
    lda #(REU_CELLS >> 16)
    sta reu_addr+2
    lda #<cell_buf
    sta reu_c64
    lda #>cell_buf
    sta reu_c64+1
    lda #4
    sta reu_len
    lda #0
    sta reu_len+1
    lda #0xb1
    sta 0xDF01
    rts
cell_none:
    lda #0
    ldx #3
1:  sta cell_buf,x
    dex
    bpl 1b
    rts

/* A = vaeskens art ved (t_x, t_y): 0 doedelig, 1 vand, 2 is; $FF ingen. */
.globl liquid
liquid:
    jsr cell_fetch
    lda cell_buf+1
    and #0x18
    cmp #0x10
    bne 1f
    jmp cell_link
1:  lda #0xff
    rts
/* bit 22-27: cellens laenke */
.globl cell_link
cell_link:
    lda cell_buf+3
    and #0x0f
    sta lptr
    lda cell_buf+2
    asl
    rol lptr
    asl
    rol lptr
    lda lptr
    rts

/* A/X = programadresse ($4000-$CFFF), Y = antal (hoejst 16) -> prog_buf.
 * Ord i programmet har hoej byte foerst. */
.globl prog_fetch
prog_fetch:
    sta reu_addr
    txa
    clc
    adc #>(REU_PROG - 0x4000)
    sta reu_addr+1
    lda #((REU_PROG - 0x4000) >> 16)
    adc #0
    sta reu_addr+2
    sty reu_len
    lda #0
    sta reu_len+1
    lda #<prog_buf
    sta reu_c64
    lda #>prog_buf
    sta reu_c64+1
    lda #0x91
    sta reu_cmd
    jmp reu_transfer

/* PC steel(): A/X = tabel med punkter (dx, dy), Y = antal. A = 1, hvis et
 * af dem rammer staal (dx spejles, naar figuren gaar til venstre). */
.globl steel_table
steel_table:
    sta steel_at_prog
    stx steel_at_prog+1
    sty steel_left
steel_point:
    lda steel_at_prog
    ldx steel_at_prog+1
    ldy #4
    jsr prog_fetch
    bit dir+1
    bmi 1f
    clc
    lda px
    adc prog_buf+1
    sta t_x
    lda px+1
    adc prog_buf
    sta t_x+1
    jmp 2f
1:  sec
    lda px
    sbc prog_buf+1
    sta t_x
    lda px+1
    sbc prog_buf
    sta t_x+1
2:  clc
    lda py
    adc prog_buf+3
    sta t_y
    lda py+1
    adc prog_buf+2
    sta t_y+1
    jsr cell_fetch
    lda cell_buf+3
    and #0x50          /* NOT_SOLID, STEEL */
    cmp #0x10
    beq steel_hit
    clc
    lda steel_at_prog
    adc #4
    sta steel_at_prog
    bcc 3f
    inc steel_at_prog+1
3:  dec steel_left
    bne steel_point
    lda #0
    rts
steel_hit:
    lda #6
    jsr snd
    lda #1
    rts

/* ---------- kontakt (PC contact) ---------- */
/* C sat, hvis a >= b (16 bit med fortegn) */
.macro ge a, b
    lda \a
    cmp \b
    lda \a+1
    sbc \b+1
    bvc 9f
    eor #0x80
9:  eor #0x80
    asl
.endm

/* C sat, hvis figuren er ude over banens graenser (PC contact). */
.globl off_map
off_map:
    ge level_header+12, px        /* x <= venstre */
    bcs 1f
    ge level_header+14, py        /* y <= top */
    bcs 1f
    ge px, level_header+16        /* x >= hoejre */
    bcs 1f
    ge py, level_header+18        /* y >= bund */
1:  rts

.globl contact
contact:
    /* samme celle som sidst, og den var tom og helt inden for graenserne */
    ldx tick_index
    lda px
    and #0xf0
    ora px+1
    cmp seen_x,x
    bne contact_full
    lda py
    and #0xf8
    ora py+1
    cmp seen_y,x
    bne contact_full
    lda state
    bne 1f
    jmp (hook_music)    /* en gaaende kan hoere en attractor */
1:  rts
contact_full:
    jsr off_map
    bcs lost
    lda state
    cmp #0x42
    beq contact_done
    cmp #0x5e
    beq contact_done
    cmp #0
    bne 1f
    jsr music
    bcs contact_done
1:  jsr probe_coords
    jsr cell_fetch
    lda cell_buf+1
    and #0x18
    bne 2f
    jmp contact_empty
2:  jsr exact
    bcc contact_done
    lda cell_buf+1
    and #0x18
    cmp #0x10
    beq touch_liquid
    cmp #0x08
    beq touch_object
contact_done:
    rts
lost:
    inc gone
lost_sound:
    lda #0x0b
    jmp snd
touch_liquid:
    jsr cell_link
    beq to_exit
    cmp #1
    beq to_water
    cmp #2
    bne contact_done
    jsr xrec_need
    jmp (hook_ice)
to_exit:
    lda state
    cmp #0x50
    bcc 1f
    cmp #0x5c
    bcc contact_done
1:  lda #0x50
    jmp enter_state
to_water:
    lda state
    cmp #0x0b
    beq contact_done
    cmp #0x26
    beq contact_done
    lda abilities
    and #2
    beq 1f
    lda #0x0c
    bne 2f
1:  lda #0x5d
2:  cmp state
    beq contact_done
    jmp enter_state
/* Faelder og andre objekter (PC: touch_kind): common/objects.s. */
touch_object:
    lda state
    cmp #0x5f
    beq contact_done
    cmp #0x7e
    bcc 1f
    cmp #0x81
    bcc contact_done
1:  jsr xrec_need
    jmp (hook_object)
no_object:
    lda #MISSING_OBJECT
    jmp missing
no_ice:
    lda #MISSING_ICE
    jmp missing
no_explode:
    lda #MISSING_EXPLODE
    jmp missing
/* C=1: figuren begyndte at danse (skills/06-attractor.s). */
music:
    jmp (hook_music)
no_music:
    clc
no_hook:
    rts
/* kroge: foer lemmingerne og efter stemplerne (gynger, terraenets animation) */
call_pre:
    jmp (hook_pre)
call_draw:
    jmp (hook_draw)
/* view.c: efter udsnittet, foer figurerne (asm/anim.s) */
.globl call_view, call_draw
call_view:
    jmp (hook_view)
.globl call_leave
call_leave:
    jmp (hook_leave)

/* Cellen er tom: den huskes, hvis ingen af banens graenser gaar gennem den. */
.section ".text.contact", "ax", @progbits
contact_empty:
    lda px
    pha
    and #0xf0
    sta px
    lda py
    pha
    and #0xf8
    sta py
    jsr off_map
    bcs 1f
    lda px
    ora #15
    sta px
    lda py
    ora #7
    sta py
    jsr off_map
1:  pla
    sta py
    pla
    sta px
    bcs 2f
    ldx tick_index
    and #0xf0
    ora px+1
    sta seen_x,x
    lda py
    and #0xf8
    ora py+1
    sta seen_y,x
2:  rts
.section ".text.kern", "ax", @progbits

/* Nogle celler virker kun taet paa et af deres punkter ($9aaa). C = virker. */
exact:
    lda cell_buf+2
    lsr
    lsr
    lsr
    lsr
    and #3
    beq exact_yes
    tax
    lda near_of-1,x
    sta near
    /* (x & 15) - (c >> 13 & 15) */
    lda cell_buf+2
    lsr
    lda cell_buf+1
    ror
    lsr
    lsr
    lsr
    lsr
    sta lptr
    lda px
    and #15
    jsr within
    bcc exact_no
    /* (y & 7) - (c >> 17 & 7) */
    lda cell_buf+2
    lsr
    and #7
    sta lptr
    lda py
    and #7
    jsr within
    rts
exact_yes:
    sec
exact_no:
    rts
/* C sat, hvis |A - lptr| <= near */
within:
    sec
    sbc lptr
    bpl 1f
    eor #0xff
    clc
    adc #1
1:  sta lptr
    lda near
    cmp lptr
    rts

/* ---------- et trin for stamme 1-11 ---------- */
.globl tribe_ticks
tribe_ticks:
    jsr hash_init
    jsr call_pre
    jsr first_record
    lda #0
    sta changed
    sta core_active
    sta tick_index
    lda core_state+ST_COUNT
    sta remaining
    beq ticks_end
tick:
    ldy #13
    lda (__rc4),y       /* vaek */
    bne next
    jsr load_record
    lda state           /* en gaaende bruger sjaeldent xrec: hentes foerst, naar */
    sta xrec_in         /* noget kalder xrec_need */
    beq 1f
    jsr xrec_fetch
1:  inc changed
    lda #0
    sta no_contact
    jsr step
    lda gone
    bne 4f
    lda no_contact
    bne burn_it
    jsr contact
burn_it:
    jsr burn_tribe
    lda gone
    bne 2f
    inc core_active
    bne 3f
2:  jsr xrec_need
    jsr call_leave      /* vaek: slipper skud og sigte (pc: enter(-1)) */
3:  jsr store_record
    lda xrec_in
    lsr                 /* kun 1: hentet og maaske aendret */
    bcc next
    jsr xrec_store
next:
    inc tick_index
    jsr next_record
    dec remaining
    bne tick
    beq ticks_end               /* altid */
/* Gled eller loeb ud over kanten midt i sit trin: pc'en spoerger om kontakten igen
 * bagefter for disse fire, og lyden kommer to gange. */
4:  lda state
    cmp #0x1e
    beq 5f
    cmp #0x0d
    beq 5f
    cmp #0x10
    beq 5f
    cmp #0x1b
    bne burn_it
5:  jsr off_map
    bcc burn_it
    jsr lost_sound
    jmp burn_it
ticks_end:
    ldx #4
    jsr rule_list
    jsr flush_digs
    jsr call_draw
    jsr give_tribe
    jsr take_mouse
    lda hash_on
    beq hashed
    /* hash til sidst: evnen gives efter alle trin, som paa pc'en */
    jsr first_record
    lda core_state+ST_COUNT
    sta remaining
    beq hashed
2:  jsr load_record
    jsr fold
    jsr next_record
    dec remaining
    bne 2b
hashed:
    lda #0
    sta core_state+ST_GIVE
    rts

/* Musen, efter trin og tildeling (pc: game.rs take_input, uden panelet, som
 * spillet selv tager sig af). Viftens styrke gaelder fra naeste trin. */
.globl take_mouse
take_mouse:
    lda kmouse_keys
    and #MOUSE_LEFT
    tax
    eor kmouse_held
    and kmouse_keys          /* kun naar den gaar ned */
    and #MOUSE_LEFT
    sta kmouse_click
    stx kmouse_held
    lda fan_on
    beq 3f
    /* viften: blaeses op, mens knappen holdes, og falder ellers */
    txa
    beq 1f
    lda fan
    cmp #8
    bcs 4f
    inc fan
    bne 4f
1:  lda fan
    beq 4f
    dec fan
    jmp 4f
3:  txa
    beq 4f
    ldx #6
    jsr rule_list
4:  lda kmouse_keys
    and #MOUSE_FAN
    beq 5f
    lda #1
5:  cmp fan_on
    beq 6f
    sta fan_on
    lda #0
    sta fan
6:  ldx #3
7:  lda kmouse_x,x           /* cellen under musen ses et trin senere */
    sta kmouse_px,x
    dex
    bpl 7b
    rts

burn_tribe:
    ldx tick_index
    lda fuses,x
    beq 1f
    lda gone
    bne 1f
    dec fuses,x
    bne 1f
    jsr xrec_need
    jmp (hook_explode)
1:  rts

/* xrec for lemming nr. tick_index (roerer kun A) */
.globl xrec_fetch, xrec_store, xrec_need
/* Hent den, hvis det ikke er sket for figuren i current. Bevarer A, X og Y.
 * Kode, der koerer i en gaaendes trin og bruger xrec uden om enter_state,
 * enter_walk og load_anim, skal kalde den foerst. */
xrec_need:
    pha
    lda xrec_in
    bne 1f
    jsr xrec_fetch
1:  lda #1
    sta xrec_in
    pla
    rts
xrec_fetch:
    lda #1
    sta xrec_in
    lda #0xb1
    .byte 0x2c
xrec_store:
    lda #0xb0
    pha
    lda tick_index
    asl
    asl
    asl
    asl
    sta reu_addr
    lda tick_index
    lsr
    lsr
    lsr
    lsr
    ora #>(REU_XREC & 0xffff)
    sta reu_addr+1
    lda #(REU_XREC >> 16)
    sta reu_addr+2
    lda #<xrec
    sta reu_c64
    lda #>xrec
    sta reu_c64+1
    lda #16
    sta reu_len
    lda #0
    sta reu_len+1
    pla
    sta 0xDF01
    rts

/* core_give: efter trinnene, foer hash (PC: assign). Tabellen paa $b104
 * siger, hvilke evner hver tilstand kan faa. */
.globl give_tribe
give_tribe:
    lda core_state+ST_GIVE
    beq give_end
    sec
    sbc #1
    sta tick_index
    tax
    jsr first_record
    cpx #0
    beq 2f
1:  jsr next_record
    dex
    bne 1b
2:  jsr load_record
    jsr xrec_fetch
    lda requested_skill
    jsr can_take
    beq give_end
    lda #1
    sta assigned
    lda requested_skill
    jsr enter_state
    jsr snd_given
    lda #0
    sta assigned
    jsr store_record
    jsr xrec_store
give_end:
    rts

/* Lyden, naar en figur har faaet en evne: evnens egen (snd_own) eller den faelles. */
.globl snd_given
snd_given:
    lda ent_ok
    beq give_end
    lda snd_own
    bne 1f
    lda #13
1:  jmp snd

/* A = en ny tilstand fra 0x42 og op: lyden, pc'ens start_state giver den (load_anim). */
.globl snd_state
snd_state:
    ldx #3
1:  cmp snd_states,x
    beq 2f
    dex
    bpl 1b
    sec
    sbc #0x50               /* udgangen: 0x50 + stammen */
    cmp #12
    bcs give_end
    lda #0x0a
    bne 3f
2:  lda snd_of,x
3:  jmp snd
snd_states: .byte 0x42, 0x5d, 0x5e, 0x5f
snd_of:     .byte 0x0e, 0x11, 0x0f, 0x33

/* A = evne: A != 0, hvis tilstanden kan faa den. */
.globl can_take
can_take:
    sta grant_bit
    /* $b104 + state*8, +4 for evne < 32 */
    lda state+1
    sta lptr+1
    lda state
    asl
    rol lptr+1
    asl
    rol lptr+1
    asl
    rol lptr+1
    ldx grant_bit
    cpx #32
    bcs 1f
    ora #4
1:  clc
    adc #<0xb104
    pha
    lda lptr+1
    adc #>0xb104
    tax
    pla
    ldy #4
    jsr prog_fetch
    lda grant_bit
    and #7
    tax
    lda bits,x
    sta lptr
    lda grant_bit
    and #31
    lsr
    lsr
    lsr
    eor #3
    tax
    lda prog_buf,x
    and lptr
    rts

.section ".rodata.tribe", "a", @progbits
.globl bits
bits: .byte 1,2,4,8,16,32,64,128
near_of: .byte 0,2,4
/* kun ved banestart */
.section ".rodata.start.tribe", "a", @progbits
level_magic: .ascii "L2RL"
ovl_magic: .ascii "L2OV"
part_at: .word OVL1, OVL2, OVL3
no_limits: .word 0x8000, 0x8000, 0x7fff, 184
/* faelles indgange: tilstand, trin (0 = lad staa), indgang */
.macro in id, rout
    .byte \id
    .word 0, \rout
.endm
res_enters:
    in 0x00, e_walk
    in 0x11, e_plain
    in 0x12, e_climb
    in 0x13, e_build
    in 0x14, e_plain
    in 0x15, e_plain
    in 0x16, e_float
    in 0x18, e_explode
    in 0x40, e_fall
    in 0x41, e_plain
    in 0x42, e_stun
    in 0x50, e_exit
    in 0x5d, e_water
    in 0x5e, e_plain
    in 0x6b, e_plain
    in 0x7b, e_plain
    in 0x7d, e_plain
    .byte 0xff
tribe_states:
    .byte 0x5d
    .word drown_tribe, 0
    .byte 0xff

/* "L2OV"-bygningsnummeret; c64/ovl.py skriver det i prg'en og overlayene. */
.section ".data.ovl_id", "aw", @progbits
.globl ovl_id
ovl_id: .byte 0, 0, 0, 0

.section ".bss.tribe", "aw", @nobits
.globl core_missing, tribe, assigned, ent_ok, no_contact, cell_buf, prog_buf, xrec
core_missing: .space 1
tribe: .space 1
assigned: .space 1
ent_ok: .space 1
ent_state: .space 1
.globl snd_own
snd_own: .space 1            /* evnens egen lyd (pc own_sound, fx) */
no_contact: .space 1
grant_bit: .space 1
surf_n: .space 1
near: .space 1
cell_buf: .space 4
prog_buf: .space 16
xrec: .space 16
/* 0: figurens xrec er ikke hentet i dette trin (xrec_need); 1: hentet;
 * 2: hentet, men trinnet aendrede den ikke, saa den gemmes ikke */
.globl xrec_in
xrec_in: .space 1
/* den sidste tomme celle, hver figur stod i (contact) */
seen_x: .space MAX_LEMS
seen_y: .space MAX_LEMS
.globl level_header
level_header: .space 20
ovl_header: .space 16
list_at: .space 2
steel_at_prog: .space 2
steel_left: .space 1
.balign 2
call_vec: .space 2
enter_vec: .space 2
.globl step_vec
step_vec: .space 2
.equ hook_count, 4
.balign 2
.globl hook_object, hook_ice, hook_explode, hook_music
hooks:
hook_object: .space 2
hook_ice: .space 2
hook_explode: .space 2
/* musen (core.h): x, y (banens punkter) og taster saettes foer core_pass */
.globl kmouse_x, kmouse_y, kmouse_keys, kmouse_click, kmouse_held, kmouse_px, kmouse_py, fan_on, fan
kmouse_x: .space 2
kmouse_y: .space 2
kmouse_keys: .space 1
kmouse_click: .space 1
kmouse_held: .space 1
kmouse_px: .space 2
kmouse_py: .space 2
/* billedudsnittet (pc: Sim::scroll): terraenets animation tegnes kun dér.
 * Overlayet saetter banens start; spillet saetter det foer core_pass. */
.globl kview_x, kview_y
kview_x: .space 2
kview_y: .space 2
fan_on: .space 1
fan: .space 1
kmouse_end:
/* trin, der endnu er tilbage af omgangen: 0, og i hurtig fart 2, 1, 0 (main.c turn) */
.globl ticks_left
ticks_left: .space 1
/* lib/aim.s: den figur, der sigter ($ff ingen), og laasen; spillet laeser dem */
.globl aiming, aim_lock
aiming: .space 1
aim_lock: .space 1
.balign 2                    /* jmp (vektor) paa $xxFF laeser forkert */
hook_music: .space 2
/* hook_catch: figuren er i luften og kan gribe en gynge (walk.s) */
.globl hook_pre, hook_draw, hook_catch, hook_leave
.balign 2
hook_pre: .space 2
hook_draw: .space 2
hook_catch: .space 2
/* hook_leave: en ny tilstand (walk.s load_anim; pc leave) */
hook_leave: .space 2
hook_view: .space 2          /* skal staa lige efter hook_leave (nulstilles sammen) */
.globl hook_view
/* view.c: udsnittets sted i celler (8 x 8 punkter) */
.globl view_cam_x, view_cam_y
view_cam_x: .space 2
view_cam_y: .space 2
.globl enter_hi
enter_hi: .space NSTATES

/* banens maal (terrain.s) */
.globl row_stride, map_cols, map_rows, map_w, map_h, mask_first
.globl rowlo, rowhi, cellrow_lo, cellrow_hi
row_stride: .space 1
map_cols: .space 1
map_rows: .space 1
map_w: .space 2
map_h: .space 2
mask_first: .space 16
.section ".bss.screen0", "aw", @nobits
rowlo: .space 256
rowhi: .space 256
/* rutinerne pr. tilstand (fyldes ved banestart); $0600-$07FF har plads til dem */
.globl step_lo, step_hi, enter_lo
step_lo: .space NSTATES
step_hi: .space NSTATES
enter_lo: .space NSTATES
.equ CELL_ROWS, 84
.section ".bss.tape", "aw", @nobits
cellrow_lo: .space CELL_ROWS
cellrow_hi: .space CELL_ROWS

/* ---------- effekterne (fx.c, STAMMER.md) ---------- */
/* A = art (0 eksplosion, 1 plask), stedet i (t_x, t_y). Roerer A og X. Koen
 * toemmes, naar billedet tegnes; er den fuld, tabes resten. */
.section ".text.fxadd", "ax", @progbits
.globl fx_add
fx_add:
    ldx fx_count
    cpx #4
    bcs 9f
    sta fx_type,x
    inc fx_count
    txa
    asl
    tax
    lda t_x
    sta fx_x,x
    lda t_x+1
    sta fx_x+1,x
    lda t_y
    sta fx_y,x
    lda t_y+1
    sta fx_y+1,x
9:  rts

/* ---------- lydene (irq.s: snd_pump; MUSIK.md) ---------- */
/* A = lydens nummer som pc'ens sound(). Bevarer X og Y. Koen toemmes af snd_pump;
 * er den fuld, tager den nyeste den sidste plads. Ligger i programmet: ogsaa menuerne
 * kalder den. */
.section ".text.snd", "ax", @progbits
.globl snd
snd:
    sty snd_y
    ldy snd_n
    cpy #8
    bcc 1f
    dey
1:  sta snd_q,y
    iny
    sty snd_n
    ldy snd_y
    rts

.section ".bss.snd", "aw", @nobits
.globl snd_n, snd_q
snd_n: .space 1
snd_q: .space 8
snd_y: .space 1

.section ".bss.fx", "aw", @nobits
.globl fx_live
fx_live: .space 1
.globl fx_fresh, fx_clock, fx_shots, fx_ropes, fx_pour, fx_count, fx_type, fx_x, fx_y
fx_fresh: .space 1
fx_clock: .space 1
fx_shots: .space 2
fx_ropes: .space 2
fx_pour: .space 2
fx_count: .space 1
fx_type: .space 4
fx_x: .space 8
fx_y: .space 8

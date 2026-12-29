/* Working record: x, y, dir, state, frame, fall (words), turned, gone.
 * For Classic 0 the terrain pointer is reconstructed from x,y at each
 * probe. No moving objects or catch in the thin walk path. */
.include "layout.inc"
.include "tribe.inc"

.section ".text.kern", "ax", @progbits
.globl step
step:
    ldx state
    bne dispatch
    jmp step_walk
dispatch:
    cpx #0x50
    bcc dispatch_table
    cpx #0x5c
    bcc exit_step
dispatch_table:
    cpx #NSTATES
    bcs 1f
    lda step_lo,x
    sta step_vec
    lda step_hi,x
    sta step_vec+1
    jmp (step_vec)
1:  txa
    jmp missing
exit_step:
    lda frame
    clc
    adc #1
    cmp door+4
    beq saved
    sta frame
    rts
saved:
    inc gone
    inc status+4
    rts

.globl check_exit
check_exit:
    lda py
    cmp door+2
    bne water_contact
    lda px
    cmp door
    bne water_contact       /* vandet kan ligge i doerens raekke (bane 5) */
    lda px+1
    cmp door+1
    bne water_contact
    lda state
    cmp #0x42
    beq no_exit
    cmp #0x5e
    beq no_exit
    sec
    sbc #0x50
    cmp #12
    bcc no_exit
    lda door+3
    jmp load_anim
no_exit:
    rts
water_contact:
    lda py
    ldx door+13
    beq fire_contact
    cmp door+13
    bcc fire_contact
    lda state
    cmp #0x5d
    beq no_exit
    cmp #0x5e
    beq no_exit
    cmp #0x42
    beq no_exit
    lda px
    jsr water_at
    bcc fire_contact
    lda py
    and #0xf8
    sta py
    lda #0x5d
    jmp load_anim

/* Baalet paa bane 6 og 7 (pc touch_kind, link-art 8): door+54 er dets top, hoejde, foerste
 * kolonne og bredde i celler (image.rs); det braender kun paa billederne fra..til. */
fire_contact:
    lda py
    sec
    sbc door+54
    cmp door+55             /* 0: intet baal */
    bcs no_fire
    lda state
    cmp #0x5f
    beq no_fire
    cmp #0x5e
    beq no_fire
    cmp #0x42
    beq no_fire
    lda px+1
    sta water_hi
    lda px
    .rept 4
    lsr water_hi
    ror
    .endr
    sec
    sbc door+56
    cmp door+57
    bcs no_fire
    lda door+58             /* postens billedtaeller */
    sta reu_addr
    lda door+59
    sta reu_addr+1
    lda #(REU_OBJECTS >> 16)
    sta reu_addr+2
    lda #<fire_frame
    sta reu_c64
    lda #>fire_frame
    sta reu_c64+1
    lda #1
    sta reu_len
    lda #0
    sta reu_len+1
    lda #0x91
    sta reu_cmd
    jsr reu_transfer
    lda fire_frame
    cmp door+60
    bcc no_fire
    lda door+61
    cmp fire_frame
    bcc no_fire
    lda #0x5f
    jmp load_anim
burning:
    jsr advance_frame
    bne no_fire
    inc gone
no_fire:
    rts
fire_frame: .byte 0

/* A = low x, X = high x (from px for contact). */
water_at:
    ldx px+1
water_probe:
    stx water_hi
    lsr water_hi
    ror
    lsr water_hi
    ror
    lsr water_hi
    ror
    lsr water_hi
    ror
    sta water_col
    lda py
    and #0xf8
    ldx #0
water_run:
    ldy door+13,x
    beq dry
    cmp door+13,x
    bne next_run
    ldy water_col
    pha
    tya
    cmp door+14,x
    bcc miss_run
    cmp door+15,x
    bcs miss_run
    pla
    sec
    rts
miss_run:
    pla
next_run:
    inx
    inx
    inx
    bne water_run
dry:
    clc
    rts

drown:
    lda frame
    cmp #15
    bcc drift
    inc gone
    rts
drift:
    inc frame
    jsr beside
    lda dir
    asl
    asl
    clc
    adc px
    pha
    lda px+1
    adc dir+1
    tax
    pla
    jsr water_probe
    bcs still_wet
    jmp reverse
still_wet:
    rts
stunned:
    jsr probe
    bne recover
    jmp enter_fall
recover:
    /* v28 high starts at one, so frame 22 never loops. */
    inc frame
    lda frame
    cmp #35
    bne done
    jmp enter_walk
splat:
    inc frame
    lda frame
    cmp #16
    bcc done
    inc gone
done:
    rts
trapped:
    jsr advance_frame
    jsr up
    jsr probe
    bne done
    jsr down
    jmp enter_walk

/* De faelles tilstande: tribe.s laegger dem i tabellen ved banestart,
 * stammens overlay oven i. Poster: tilstand, trin, indgang (0 = lad staa). */
.section ".rodata.start.states", "a", @progbits
.globl res_states
res_states:
    .byte 0x11
    .word dig, 0
    .byte 0x12
    .word climb, 0
    .byte 0x13
    .word build, 0
    .byte 0x14
    .word bash, 0
    .byte 0x15
    .word mine, 0
    .byte 0x16
    .word float_step, 0
    .byte 0x18
    .word explode, 0
    .byte 0x33
    .word block, 0
    .byte 0x40
    .word fall_step, 0
    .byte 0x41
    .word step41, 0
    .byte 0x42
    .word stunned, 0
    .byte 0x5d
    .word drown, 0
    .byte 0x5e
    .word splat, 0
    .byte 0x5f
    .word burning, 0
    .byte 0x6b
    .word trapped, 0
    .byte 0x7b
    .word once, 0
    .byte 0x7d
    .word once, 0
    .byte 0xff
.section ".text.kern", "ax", @progbits

.globl advance_frame
advance_frame:
    inc frame
    lda frame
    and #7
    sta frame
    rts
.globl beside
beside:
    clc
    lda px
    adc dir
    sta px
    lda px + 1
    adc dir + 1
    sta px + 1
    rts
step_walk:
    jsr advance_frame
    jsr beside
    /* Cache a known solid foot pixel with air directly above it.
     * Each terrain write invalidates its column in erase_word. */
    ldx px
    lda py+1
    bne walk_probe
    lda flat_y,x
    beq walk_probe
    cmp py
    bne walk_probe
    lda flat_page,x
    cmp px+1
    bne walk_probe
    jmp ground
walk_probe:
    lda py
    sta old_y
    lda py + 1
    sta old_y + 1
    jsr up
    jsr probe
    bne 1f
    jmp below
1:
    lda #4
    sta tries
higher:
    jsr up
    jsr probe
    beq crest
    dec tries
    bne higher
    lda old_y
    sta py
    lda old_y + 1
    sta py + 1
    lda abilities
    and #0x20
    beq no_rock
    lda #0x2a
    jmp enter_state
no_rock:
    lda abilities
    and #8
    beq no_climb
    lda #0x12
    jsr load_anim
    sec                 /* gaaende staar jordpegeren et skridt tilbage */
    lda px
    sbc dir
    sta ptr_x
    rts
no_climb:
    lda turned
    beq turn
    jsr beside
    lda #0x6b
    jmp load_anim
turn:
    jsr reverse
    lda #0xff
    sta turned
    jmp beside
.globl reverse
reverse:
    lda dir
    eor #0xfe
    sta dir
    lda dir + 1
    eor #0xff
    sta dir + 1
    rts
crest:
    jsr down
ground:
    lda #0
    sta turned
    rts
remember_floor:
    lda py+1
    bne ground
    ldx px
    lda py
    sta flat_y,x
    lda px+1
    sta flat_page,x
    jmp ground
below:
    lda #4
    sta tries
lower:
    jsr down
    jsr probe
    bne remember_floor
    dec tries
    bne lower
    jsr ground
    lda abilities
    and #0x10
    beq 1f
    lda #0x29
    jmp enter_state
1:  jmp enter_fall

.globl up
up:
    lda py
    bne up_low
    dec py + 1
up_low:
    dec py
    rts
.globl down
down:
    inc py
    bne down_done
    inc py + 1
down_done:
    rts
.globl probe
probe:
    jsr probe_coords
    jmp solid_at
.globl probe_coords
probe_coords:
    lda px
    sta t_x
    lda px + 1
    sta t_x + 1
    lda py
    sta t_y
    lda py + 1
    sta t_y + 1
    rts

/* probe, men med den gamle jordpegers forskydning, naar der er en. En loeber, der
 * sprang ud over en kant, har en peger ind i programmet (step.rs run_step): falder
 * den med den, lander den paa det foerste punkt, for ordet der rammer altid. */
fall_probe:
    lda ptr_odd
    bne fall_hit
    ldx tick_index
    lda stale_dx,x
    ora stale_dy,x
    bne 1f
    jmp probe
1:  lda stale_dx,x
    ldy #0
    cmp #0x80
    bcc 2f
    dey
2:  clc
    adc px
    sta t_x
    tya
    adc px+1
    sta t_x+1
    lda stale_dy,x      /* -64..191 */
    ldy #0
    cmp #0xc0
    bcc 3f
    dey
3:  clc
    adc py
    sta t_y
    tya
    adc py+1
    sta t_y+1
    jmp solid_at
fall_hit:
    rts

fall_step:
    inc frame
    lda frame
    and #3
    sta frame
    lda #3
    sta tries
drop:
    inc fall
    bne drop_pixel
    inc fall + 1
drop_pixel:
    jsr down
    jsr fall_probe
    bne land
    dec tries
    bne drop
    lda fall
    cmp #16
    bcc falling
    lda abilities
    and #0x40
    beq 1f
    lda #0x28
    jmp enter_state
1:  lda abilities
    and #4
    beq falling
    lda #0
    sta counter
    lda #0x16
    jmp load_anim
falling:
    jmp (hook_catch)    /* pc catch: en gynge inden for raekkevidde */
land:
    lda fall + 1
    bne fatal
    lda fall
    cmp #65
    bcc enter_walk
    cmp #100
    bcs fatal
    lda #0x42
    bne load_anim
fatal:
    lda #0x5e
    bne load_anim
.globl enter_fall
enter_fall:
    lda #3
    sta fall
    lda #0
    sta fall + 1
    lda #0x40
    bne load_anim
.globl enter_walk
enter_walk:
    jsr xrec_need
    lda #0
    sta turned
    sta xrec+X_V28
    sta xrec+X_V28+1
    lda abilities
    and #1
    asl
.globl load_anim
load_anim:
    /* ANIMS[n*20], only frame and state affect walk-only rules. */
    sta anim_index
    jsr xrec_need        /* bevarer A */
    cmp #0x42
    bcc 1f
    jsr snd_state        /* bevarer Y */
1:
    jsr keep_ptr
    jsr call_leave       /* bevarer Y */
    lda #1
    sta ent_ok           /* pc start_state: ok, til en evne afvises (pick.c) */
    /* enhver ny tilstand faar en frisk jordpeger */
    ldx tick_index
    lda #0
    sta stale_dx,x
    sta stale_dy,x
    /* n * 20 = (n * 4 + n) * 4 */
    lda #0
    sta old_y
    lda anim_index
    asl
    rol old_y
    asl
    rol old_y
    clc
    adc anim_index
    bcc 1f
    inc old_y
1:  asl
    rol old_y
    asl
    rol old_y
    clc
    adc #<REU_ANIMS
    sta reu_addr
    lda old_y
    adc #>REU_ANIMS
    sta reu_addr + 1
    lda #7
    sta reu_addr + 2
    lda #0x91
    sta reu_cmd
    lda #<anim_buf
    sta reu_c64
    lda #>anim_buf
    sta reu_c64 + 1
    lda #16
    sta reu_len
    lda #0
    sta reu_len + 1
    jsr reu_transfer
    lda anim_buf+2
    sta xrec+X_HOTX
    lda anim_buf+4
    sta xrec+X_HOTY
    ldx #1
anim_copy:
    lda anim_buf, x
    sta frame, x
    lda anim_buf + 14, x
    sta state, x
    dex
    bpl anim_copy
    rts

/* En figur, der gik, loeb eller faldt, faar en ny tilstand: jordpegeren bliver
 * staaende der (pc's Lem.ptr), til den falder igen. Bevarer Y. */
keep_ptr:
    lda anim_index      /* den nye: faldet faar en frisk peger */
    cmp #0x40
    bne 2f
    lda #0
    sta ptr_odd
2:  lda state
    beq 1f
    cmp #2
    beq 1f
    cmp #0x40
    bne 9f
    lda ptr_odd
    bne 9f
1:  lda #0
    sta ptr_odd
    ldx tick_index
    clc
    lda px
    adc stale_dx,x
    sta ptr_x
    clc
    lda py
    adc stale_dy,x
    sta climb_y,x
9:  rts
/* En klatrer uden noget under sig falder med den gamle jordpeger (enter.rs, 0x7d):
 * stale_dx og stale_dy flytter faldets proever derhen. Classic gemmer ikke xrec;
 * dér begynder en klatring altid fra gang. */
.globl drop_ptr
drop_ptr:
    lda ptr_odd
    pha
    lda #0x40
    jsr load_anim
    pla
    sta ptr_odd
    ldx tick_index
    sec
    lda tribe
    beq 1f
    lda ptr_x
    sbc px
    jmp 2f
1:  sbc dir
2:  sta stale_dx,x
    sec
    lda climb_y,x
    sbc py
    sta stale_dy,x
    rts

.section ".bss", "aw", @nobits
.globl flat_y, flat_page
flat_y: .space 256
flat_page: .space 256
water_hi: .space 1
water_col: .space 1
old_y: .space 2
tries: .space 1
anim_index: .space 1
anim_buf: .space 16
/* pr. lemming: jordpegerens y, da figuren sidst gik, loeb eller faldt, og dens forskydning */
climb_y: .space MAX_LEMS
.globl stale_dx, stale_dy
stale_dx: .space MAX_LEMS
stale_dy: .space MAX_LEMS

.section ".text.kern", "ax", @progbits
dig:
    inc frame
    lda frame
    and #15
    sta frame
    and #7
    bne dig_idle
    jsr queue_dig
    beq dig_down
    lda #6              /* staal */
    jsr snd
    jmp enter_walk
dig_down:
    jsr down
    lda #0
    sta tries
dig_probe:
    ldx tries
    clc
    lda px
    adc dig_dx,x
    sta t_x
    lda px+1
    adc dig_hi,x
    sta t_x+1
    lda py
    sta t_y
    lda py+1
    sta t_y+1
    jsr solid_at
    bne dig_done
    inc tries
    lda tries
    cmp #5
    bne dig_probe
    jmp enter_fall
/* Paa de billeder, hvor en graver, minoer eller basher staar stille, roerer
 * pc'en ikke ved noget (trinnet giver false): heller ikke en blokering. */
dig_idle:
    inc no_contact
dig_done:
    rts
dig_dx: .byte 0,1,2,254,255
dig_hi: .byte 0,0,0,255,255

.globl assign_skill
assign_skill:
    ldx #0
    stx snd_own
    inx
    stx ent_ok
    jsr assign_one
    jmp snd_given
assign_one:
    ldx gone
    bne rejected
    ldx state
    cpx #0x5e
    beq rejected
    cmp state
    beq rejected
    cmp #0x18
    bne assign_float
    ldx tick_index
    lda fuses,x
    bne rejected
    lda #75
    sta fuses,x
    rts
assign_float:
    cmp #0x16
    bne assign_climber
    lda #4
    bne grant
assign_climber:
    cmp #0x12
    bne assign_ground
    lda #8
grant:
    bit abilities
    bne rejected
    ora abilities
    sta abilities
    rts
assign_ground:
    ldx state
    beq on_ground
    cpx #0x7b
    beq on_ground
    cpx #0x11
    beq on_ground
    cpx #0x13
    bcc rejected
    cpx #0x16
    bcs rejected
on_ground:
    cmp #0x33
    bne check_builder
    jmp mark_blocker
check_builder:
    cmp #0x13
    bne other_ground
    ldx #12
    stx counter
    jmp load_anim
other_ground:
    cmp #0x15
    beq accept
    cmp #0x14
    beq accept
    cmp #0x11
    beq accept
/* ent_ok = 0: figuren sagde nej, saa evnen bruges ikke (pick.c) */
rejected:
    lda #0
    sta ent_ok
    rts
accept:
    jmp load_anim

/* Klatreren løfter sig på de sidste fire billeder. */
climb:
    jsr advance_frame
    cmp #4
    bcc edge
    jsr up
    jsr reverse
    jsr beside
    lda #8
    jsr above
    bne ceiling
    jsr reverse
    jmp beside
ceiling:
    jsr beside
    jmp enter_fall
edge:
    clc
    adc #7
    jsr above
    bne stay
    lda frame
    clc
    adc #6
    sta tries
lift:
    jsr up
    dec tries
    bne lift
    lda #4
    sta tries
seek_top:
    jsr probe
    bne top
    jsr down
    dec tries
    bne seek_top
    jmp drop_ptr        /* intet under */
top:
    lda #0x7d
    jmp load_anim
once:
    jsr probe
    bne standing
    jmp enter_fall
standing:
    inc frame
    lda frame
    cmp #8
    bcc stay
    jmp enter_walk
stay:
    rts
/* Test A pixel over fødderne uden at flytte figuren. */
above:
    sta tries
    jsr probe_coords
    sec
    lda py
    sbc tries
    sta t_y
    lda py+1
    sbc #0
    sta t_y+1
    jmp solid_at

build:
    inc frame
    lda frame
    and #15
    sta frame
    beq build_step
    cmp #9
    beq build_brick
    cmp #10
    bne stay
    lda counter         /* de sidste tre klodser */
    cmp #4
    bcs stay
    lda #0x10
    jmp snd
build_brick:
    jmp queue_brick
build_step:
    jsr up
    jsr beside
    lda #1
    jsr above
    bne build_wall
    jsr beside
    lda #1
    jsr above
    bne build_wall
    dec counter
    beq last_brick
    jsr beside
    jsr beside
    lda #9
    jsr above
    pha
    jsr reverse
    jsr beside
    jsr beside
    jsr reverse
    pla
    beq build_done
build_wall:
    jsr reverse
    jmp enter_walk
last_brick:
    lda dir
    bpl shrug
    jsr reverse
    jsr beside
    jsr reverse
shrug:
    lda #0x7b
    jmp load_anim
build_done:
    rts

/* Vandret gravning. Kun første halvdel af cyklussen tester væggen. */
bash:
    inc frame
    lda frame
    and #31
    sta frame
    and #15
    cmp #11
    bcs bash_move
    cmp #2
    bcc bash_done
    cmp #6
    bcs bash_done
    ldx dir
    bpl bash_queue
    clc
    adc #4
bash_queue:
    jsr queue_mask
    jsr probe_coords
    lda #1
    jsr steel_up
    bne steel_bash
    lda #9
    jsr steel_up
    bne steel_bash
    jsr forward_seven
    lda #6
    jsr steel_up
    bne steel_bash
    lda frame
    cmp #5
    bne idle
    lda #3
    sta tries
bash_check:
    jsr forward_pixel
    jsr solid_at
    bne idle
    dec tries
    bne bash_check
stop_bash:
    jmp enter_walk
steel_bash:
    lda #6
    jsr snd
    jmp enter_walk
bash_move:
    jsr beside
    lda #3
    sta tries
bash_drop:
    jsr probe
    bne bash_done
    jsr down
    dec tries
    bne bash_drop
    jmp enter_fall
bash_done:
    rts
forward_seven:
    ldx #7
forward_loop:
    jsr forward_pixel
    dex
    bne forward_loop
    rts
forward_pixel:
    clc
    lda t_x
    adc dir
    sta t_x
    lda t_x+1
    adc dir+1
    sta t_x+1
moved:
    rts
idle:
    jmp dig_idle

/* Skrå gravning med to maskebilleder og to skridt pr. cyklus. */
mine:
    inc frame
    lda frame
    cmp #24
    bne mine_frame
    lda #0
    sta frame
    jmp down
mine_frame:
    cmp #3
    beq mine_down
    cmp #15
    beq mine_move
    cmp #3
    bcs idle
    clc
    adc #9
    ldx dir
    bpl mine_queue
    adc #2
mine_queue:
    jsr queue_mask
    jsr probe_coords
    lda #1
    jsr steel_up
    bne stop_mine
    ldx #6
    jsr forward_loop
    lda #6
    jsr steel_up
    bne stop_mine
    lda #1
    jsr steel_up
    beq idle
stop_mine:              /* staal */
    lda #6
    jsr snd
    jmp enter_walk
mine_down:
    jsr down
mine_move:
    jsr beside
    jsr beside
    jsr probe
    bne moved
    jmp enter_fall

/* Faldskærmens tabel ved 0x9fca, ét indeks pr. par af ord. */
float_step:
    ldx counter
    lda float_frame,x
    sta frame
    lda float_dy,x
    inc counter
    cpx #15
    bne float_delta
    ldx #8
    stx counter
float_delta:
    cmp #0
    beq float_done
    bmi float_rise
    sta tries
float_drop:
    jsr probe
    bne float_land
    jsr down
    dec tries
    bne float_drop
float_done:
    rts
float_land:
    jmp enter_walk
float_rise:
    jmp up
float_frame: .byte 1,2,3,5,5,5,5,5,5,6,7,7,6,5,4,4
float_dy: .byte 3,3,3,3,255,0,1,1,2,2,2,2,2,2,2,2

/* Lunten tæller efter bevægelsen og før en ny tildeling. */
.globl burn
burn:
    ldx tick_index
    lda fuses,x
    beq burn_done
    lda gone                    /* naaede ud i samme trin */
    bne burn_done
    dec fuses,x
    bne burn_done
    lda state
    pha
    cmp #0x33
    bne burst_state
    jsr unmark
burst_state:
    lda #0x18
    jsr load_anim
    pla
    cmp #0x40
    beq air_burst
    cmp #0x16
    beq air_burst
    cmp #0x5d                   /* drukner */
    beq air_burst
    cmp #0x5f                   /* braender */
    beq air_burst
    lda core_state+17           /* atombomben (ST_NUKE): uden lyd */
    bne burn_done
    lda #0x21
    jmp snd
air_burst:
    lda #16
    sta frame
burn_done:
    rts
explode:
    lda frame
    cmp #15
    bcc burst_drop
    bne burst_wait
    lda #14
    jsr queue_mask
    lda #9
    jsr snd
burst_wait:
    lda frame
    cmp #68
    beq burst_end
    inc frame
    rts
burst_end:
    inc gone
    rts
burst_drop:
    inc frame
    lda #3
    sta tries
burst_pixel:
    jsr probe
    bne burn_done
    jsr down
    dec tries
    bne burst_pixel
    rts

/* Hver blokering dækker 3 gange 3 felter på 4 pixel.
 * Gem øverste venstre hjørne i stedet for hele styretabellen. */
.section ".bss", "aw", @nobits
.globl blocker_count
blocker_count: .space 1
block_id: .space MAX_LEMS
.section ".bss.gap", "aw", @nobits
block_x: .space MAX_LEMS
block_page: .space MAX_LEMS
block_y: .space MAX_LEMS
.section ".text.kern", "ax", @progbits
block:
    inc frame
    lda frame
    and #15
    sta frame
    jsr probe
    bne block_done
    jsr unmark
    jmp enter_walk
unmark:
    ldx blocker_count
find_block:
    dex
    bmi block_done
    lda block_id,x
    cmp tick_index
    bne find_block
    dec blocker_count
    ldy blocker_count
    lda block_id,y
    sta block_id,x
    lda block_x,y
    sta block_x,x
    lda block_page,y
    sta block_page,x
    lda block_y,y
    sta block_y,x
block_done:
    rts
mark_blocker:
    sec
    lda px
    sbc #4
    and #0xfc
    sta t_x
    lda px+1
    sbc #0
    sta t_x+1
    sec
    lda py
    sbc #6
    and #0xfc
    sta t_y
    ldx blocker_count
overlap:
    dex
    bmi mark
    sec
    lda t_y
    sbc block_y,x
    clc
    adc #8
    cmp #20
    bcs overlap
    sec
    lda t_x
    sbc block_x,x
    tay
    lda t_x+1
    sbc block_page,x
    sta t_y+1
    tya
    clc
    adc #8
    tay
    lda t_y+1
    adc #0
    bne overlap
    cpy #20
    bcs overlap
    jmp rejected
mark:
    ldx blocker_count
    lda t_x
    sta block_x,x
    lda t_x+1
    sta block_page,x
    lda t_y
    sta block_y,x
    lda tick_index
    sta block_id,x
    inc blocker_count
    lda #0x33
    jmp load_anim

.globl steer
steer:
    lsr no_contact          /* sat: en graver, der staar stille */
    bcs steer_done
    ldx blocker_count
    beq steer_done
    lda state
    cmp #0x42
    beq steer_done
    cmp #0x5e
    beq steer_done
steer_next:
    dex
    bmi steer_done
    lda py
    sec
    sbc block_y,x
    cmp #12
    bcs steer_next
    lda px
    sec
    sbc block_x,x
    tay
    lda px+1
    sbc block_page,x
    bne steer_next
    cpy #12
    bcs steer_next
    cpy #8
    bcs steer_right
    cpy #4
    bcs steer_done
    lda #0xff
    sta dir
    sta dir+1
    rts
steer_right:
    lda #1
    sta dir
    lda #0
    sta dir+1
steer_done:
    rts

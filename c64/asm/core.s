/* Classic 0, one tick per pass. __rc2/3 is the llvm-mos out pointer,
 * __rc4/5 the current 16-byte RAM record. */
.zeropage __rc2
.zeropage __rc3
.zeropage __rc4
.zeropage __rc5
.include "layout.inc"

/* ---- core_state layout (offsetter) ---- */
.equ ST_REFRESHES, 0      /* i16 */
.equ ST_SECONDS,   2      /* u8 + padding */
.equ ST_MINUTES,   3      /* u8 */
.equ ST_RELEASE_IN,4      /* i16 */
.equ ST_NEXT_ENT,  6      /* u8 index */
.equ ST_COUNT,     8      /* u16 aktive+brugte poster */
.equ ST_TOTAL,     10     /* u16 */
.equ ST_RATE,      12     /* u16 release_rate */
.equ ST_ENTRANCES, 14     /* u16 antal indgange */
.equ ST_STATE,     16     /* 0 = koerer, 1 = over */
.equ ST_NUKE,      17     /* 0 = nej; ellers 1 + naeste lemming, der faar lunten */
.equ ST_GIVE,      18     /* one-based index, zero = no request */
.equ ST_SIZE,      19

/* Lemming-record: 16 byte: x(i16) y(i16) dir(i16) state(i16) frame(i16)
 * + fald(i16), vendt, væk, evner og tæller. */
.equ LEM_SIZE, 16
.equ LEM_X, 0
.equ LEM_Y, 2
.equ LEM_DIR, 4
.equ LEM_STATE, 6
.equ LEM_FRAME, 8

/* Banestart: koeres fra startstykket (link.ld: .startov), ikke fra kernen. */
.section ".text.start.core", "ax", @progbits

.globl core_init
core_init:
    lda #1
    sta hash_on
    lda #0
    sta blocker_count
    tax
clear_floor:
    sta flat_y,x
    inx
    bne clear_floor
    ldx #ST_SIZE
clear_state:
    dex
    sta core_state, x
    bne clear_state
    ldx #12
clear_status:
    dex
    sta status, x
    bne clear_status
    lda #44
    sta core_state + ST_RELEASE_IN
    lda #60
    sta core_state + ST_TOTAL
    lda #5
    sta core_state + ST_MINUTES
    lda #1
    sta core_state + ST_ENTRANCES
    lda #0xff
    sta so_cache_at
    sta so_cache_at + 1
    lda #0x91
    sta reu_cmd
    lda #1
    sta reu_addr
    lda #0xf0
    sta reu_addr+1
    lda #7
    sta reu_addr+2
    lda #<door
    sta reu_c64
    lda #>door
    sta reu_c64+1
    lda #62
    sta reu_len
    lda #0
    sta reu_len+1
    jsr reu_transfer
    lda #0
    sta snd_n               /* lydene (tribe.s) */
    sta snd_second
    sta snd_frame
    jsr tribe_init
    jsr hash_init
    jsr clear_out
    ldy #2
    lda #4
    sta (__rc2), y
    rts

.weak g_minutes
.globl core_set_minutes
core_set_minutes:
    lda g_minutes
    sta core_state + ST_MINUTES
    rts

.section ".text.kern", "ax", @progbits
.globl core_give
core_give:
    stx requested_skill
    cmp core_state + ST_COUNT
    bcs give_done
    clc
    adc #1
    sta core_state + ST_GIVE
give_done:
    rts

clear_out:
    lda #0
    ldy #7
clear_byte:
    sta (__rc2), y
    dey
    bpl clear_byte
    rts

.globl core_status
core_status:
    lda #<status
    sta __rc2
    lda #>status
    sta __rc3
    rts

.globl core_pass
core_pass:
    jsr clear_out
    lda core_state + ST_STATE
    bne pass_over
    /* 4x clock */
    ldx #4
clock_loop:
    jsr clock_one
    dex
    bne clock_loop
    jsr release_one
    jsr run_ticks
    ldy #0
    lda changed
    sta (__rc2), y
    lda core_state + ST_MINUTES
    ora core_state + ST_SECONDS
    beq finish
    lda changed
    bne still_out
    lda core_state + ST_NUKE    /* alle er vaek: der kommer ikke flere */
    bne finish
    lda core_state + ST_COUNT
    cmp core_state + ST_TOTAL
    bne pass_over
finish:
    lda #1
    sta core_state + ST_STATE
    sta status + 8
    bne pass_over
still_out:
    lda core_state + ST_NUKE
    beq pass_over
    lda ticks_left              /* een pr. omgang, ogsaa i hurtig fart */
    bne pass_over
    jsr nuke_one
pass_over:
    jsr events
    ldy #4
    lda status + 8
    sta (__rc2), y
    rts

clock_one:
    lda core_state + ST_REFRESHES
    sec
    sbc #1
    sta core_state + ST_REFRESHES
    bpl clock_ret              /* >= 0: færdig */
    lda #50                     /* SECOND */
    sta core_state + ST_REFRESHES
    sta snd_second
    dec core_state + ST_SECONDS
    bpl clock_ret
    lda #59
    sta core_state + ST_SECONDS
    dec core_state + ST_MINUTES
    bpl clock_ret
    lda #0
    sta core_state + ST_SECONDS
    sta core_state + ST_MINUTES
clock_ret:
    rts

/* Atombomben (game.rs events): én lemming faar lunten, straks ved trykket (mellem to
 * trin) og saa sidst i hver omgang. */
.globl core_nuke
core_nuke:
    lda #1
    sta core_state + ST_NUKE
nuke_one:
    jsr first_record
    ldx #0
1:  cpx core_state + ST_COUNT
    beq 4f
    inx
    cpx core_state + ST_NUKE
    bcc 2f                      /* har haft sin tur */
    inc core_state + ST_NUKE
    ldy #13
    lda (__rc4),y
    beq 3f                      /* ikke vaek */
2:  jsr next_record
    jmp 1b
3:  lda fuses-1,x
    bne 4f
    lda #75
    sta fuses-1,x
4:  rts
/* Lydene fra pc'ens events(): "let's go", klappen og de sidste ti sekunder. snd_frame
 * er pc'ens frame_no + 1 og bliver staaende paa 46; musikken begynder ved 45 (main.c). */
events:
    lda status + 8
    ora core_state + ST_NUKE    /* pc'ens frame_no staar stille efter atombomben */
    bne clock_ret
    ldx snd_frame
    cpx #46
    beq 3f
    inx
    stx snd_frame
    cpx #15
    bne 1f
    lda #12
    jmp snd
1:  cpx #31
    bne 2f
    lda #8
    ldx tribe
    cpx #2
    bne 4f
    lda #0x19
4:  jmp snd
2:  cpx #45
    beq clock_ret
    cpx #10
    bcc clock_ret
3:  lda snd_second
    beq clock_ret
    lda #0
    sta snd_second
    lda core_state + ST_MINUTES
    bne clock_ret
    lda core_state + ST_SECONDS
    cmp #11
    bcs clock_ret
    lda #7
    jmp snd

/* Release: spejler game.rs release(). */
release_one:
    lda core_state + ST_NUKE
    bne release_none
    lda core_state + ST_COUNT
    cmp core_state + ST_TOTAL
    bcc rel_go                  /* lems.len() < total */
release_none:
    jmp rel_ret
rel_go:
    lda core_state + ST_RELEASE_IN
    sec
    sbc #1
    sta core_state + ST_RELEASE_IN
    bmi rel_go2
    jmp rel_ret
rel_go2:
    /* release_in = 21 - rate */
    lda #21
    sec
    sbc core_state + ST_RATE
    sta core_state + ST_RELEASE_IN
    /* e = ENTRANCES + next*8 (24-bit; next er u8) */
    lda core_state + ST_NEXT_ENT
    sta t_lo
    lda #0
    sta t_hi
    asl t_lo
    rol t_hi
    asl t_lo
    rol t_hi
    asl t_lo
    rol t_hi
    lda t_lo
    clc
    adc #<REU_ENTRANCES
    sta reu_addr
    lda t_hi
    adc #>REU_ENTRANCES
    sta reu_addr + 1
    lda #0
    adc #4
    sta reu_addr + 2
    /* FETCH 4 byte til buf */
    lda #0x91
    sta reu_cmd
    lda #<rel_buf
    sta reu_c64
    lda #>rel_buf
    sta reu_c64 + 1
    lda #4
    sta reu_len
    lda #0
    sta reu_len + 1
    jsr reu_transfer
    /* next++ med wrap */
    inc core_state + ST_NEXT_ENT
    lda core_state + ST_NEXT_ENT
    cmp core_state + ST_ENTRANCES
    bne rel_wrap_ret
    lda #0
    sta core_state + ST_NEXT_ENT
rel_wrap_ret:
    /* add_lemming(w(rel_buf), w(rel_buf+2)) */
    jsr first_record
    ldx core_state + ST_COUNT
    beq new_record
seek:
    jsr next_record
    dex
    bne seek
new_record:
    ldx core_state + ST_COUNT
    lda #0
    sta fuses,x
    ldx #15
    lda #0
clear_record:
    sta current, x
    dex
    bpl clear_record
    ldx #3
copy_pos:
    lda rel_buf, x
    sta current, x
    dex
    bpl copy_pos
    inc current + LEM_DIR
    ldx #15
    lda #0
clear_xrec:
    sta xrec, x
    dex
    bpl clear_xrec
    lda core_state + ST_COUNT
    sta tick_index
    lda #1
    sta xrec_in
    jsr enter_walk
    jsr store_record
    lda tribe
    beq 1f
    lda #0x14                   /* v28 = 0x1400 */
    sta xrec + 1
    jsr xrec_store
1:  inc core_state + ST_COUNT
rel_ret:
    rts

first_record:
    lda #<lems
    sta __rc4
    lda #>lems
    sta __rc5
    rts
next_record:
    clc
    lda __rc4
    adc #LEM_SIZE
    sta __rc4
    bcc next_done
    inc __rc5
next_done:
    rts
/* Byte 7 (tilstandens hoeje byte) er altid 0 og springes over. */
.macro record op
    ldy #15
    .irp at, 15, 14, 13, 12, 11, 10, 9, 8
    \op \at
    dey
    .endr
    dey
    .irp at, 6, 5, 4, 3, 2, 1
    \op \at
    dey
    .endr
    \op 0
.endm
.macro put at
    lda current+\at
    sta (__rc4), y
.endm
.macro get at
    lda (__rc4), y
    sta current+\at
.endm
store_record:
    record put
    rts
.globl load_record
load_record:
    record get
    rts

/* solve.rs assigns a slot before release and movement. */
.globl core_plan
core_plan:
    cmp core_state + ST_COUNT
    bcs plan_done
    cpx #8
    bcs plan_done
    sta tick_index
    lda door+5,x
    sta requested_skill
    jsr first_record
    ldx tick_index
    beq plan_load
plan_next:
    jsr next_record
    dex
    bne plan_next
plan_load:
    jsr load_record
    lda requested_skill
    jsr assign_skill
    jmp store_record
plan_done:
    rts

run_ticks:
    lda tribe
    beq classic_ticks
    jmp tribe_ticks
classic_ticks:
    jsr hash_init
    jsr first_record
    lda #0
    sta changed
    sta core_active
    sta tick_index
    lda core_state + ST_COUNT
    sta remaining
    bne tick
    jmp ticks_done
tick:
    lda core_fast
    bne fast_record
    jmp full_record
fast_record:
    ldy #13
    lda (__rc4),y
    beq live_record
    jmp skip_record
live_record:
    /* Flat walk without side effects: update x, frame and turned in
     * place. Defer contacts, blockers and timers to the full step. */
    ldy #LEM_STATE
    lda (__rc4),y
    ora blocker_count
    ldx tick_index
    ora fuses,x
    bne full_record
    ldy #LEM_Y
    lda (__rc4),y
    beq full_record
    cmp #184
    bcs full_record
    ldx door+13
    beq flat_candidate
    cmp door+13
    bcs full_record
flat_candidate:
    ldy #LEM_Y
    lda (__rc4),y
    sec
    sbc door+54                 /* baalet */
    cmp door+55
    bcc full_record
    ldy #LEM_DIR
    lda (__rc4),y
    ldy #0
    clc
    adc (__rc4),y
    tax
    ldy #LEM_DIR+1
    lda (__rc4),y
    ldy #1
    adc (__rc4),y
    cmp flat_page,x
    bne full_record
    cpx door
    beq full_record
    ldy #LEM_Y
    lda (__rc4),y
    cmp flat_y,x
    bne full_record
    ldy #0
    txa
    sta (__rc4),y
    iny
    lda flat_page,x
    sta (__rc4),y
    ldy #LEM_FRAME
    lda (__rc4),y
    clc
    adc #1
    and #7
    sta (__rc4),y
    ldy #12
    lda #0
    sta (__rc4),y
    inc changed
    inc core_active
    jmp skip_record
full_record:
    jsr load_record
    lda current + 13
    bne skip_record
    inc changed
    jsr step
    /* ude over en kant: vaek, uden blokering, udgang eller lunte */
    jsr off_map
    bcs lost_lem
    jsr steer
    jsr check_exit
    jsr burn
    jmp save_tick
lost_lem:
    inc current + 13
    lda #0x0b
    jsr snd
save_tick:
    jsr store_record
    lda current + 13
    bne skip_record
    inc core_active
skip_record:
    inc tick_index
    jsr next_record
    dec remaining
    beq ticks_done
    jmp tick
/* Som paa pc'en: stemplerne, saa tildelingen (efter alle figurers trin, saa
 * fx en ny blocker ikke vender dem, der staar senere i listen), saa hashen. */
ticks_done:
    jsr flush_digs
    jsr call_draw               /* overlayet: jordens og objekternes billeder */
    jsr give_classic
    jsr take_mouse
    lda hash_on
    beq hashed_all
    jsr first_record
    lda core_state + ST_COUNT
    sta remaining
    beq hashed_all
hash_next:
    jsr load_record
    jsr fold
    jsr next_record
    dec remaining
    bne hash_next
hashed_all:
    lda #0
    sta core_state + ST_GIVE
    rts

/* Mellem to trin: giv den evne, core_give fik, nu (pick.c). Pc'en giver den ogsaa
 * efter trinnets bevaegelser. ST_GIVE skal slettes bagefter. */
.globl core_give_now
core_give_now:
    lda tribe
    beq give_classic
    jmp give_tribe
/* core_give: figuren ST_GIVE - 1 (vaek eller ej; assign_skill afgoer det). */
give_classic:
    ldx core_state + ST_GIVE
    beq give_none
    dex
    stx tick_index
    jsr first_record
    ldx tick_index
    beq 2f
1:  jsr next_record
    dex
    bne 1b
2:  jsr load_record
    lda requested_skill
    jsr assign_skill
    jmp store_record
give_none:
    rts

hash_init:
    ldx #3
seed_loop:
    lda seed, x
    sta status, x
    dex
    bpl seed_loop
    rts
seed:
    .byte 0xc5,0x9d,0x1c,0x81

/* state_hash: multiply by 0x01000193 modulo 2^32, then XOR. */
fold:
    lda status
    sta product + 3
    lda #0
    sta product
    sta product + 1
    sta product + 2
    lda #0x93
    sta factor
    ldx #9
mul_bit:
    lsr factor
    bcs add_term
    cpx #1
    bne shift_term
add_term:
    clc
    lda product + 0
    adc status + 0
    sta product + 0
    lda product + 1
    adc status + 1
    sta product + 1
    lda product + 2
    adc status + 2
    sta product + 2
    lda product + 3
    adc status + 3
    sta product + 3
shift_term:
    asl status
    rol status + 1
    rol status + 2
    rol status + 3
    dex
    bne mul_bit
    lda product
    eor current
    sta status
    lda product + 1
    eor current + 1
    eor current + LEM_STATE
    sta status + 1
    lda product + 2
    eor current + LEM_Y
    sta status + 2
    lda product + 3
    eor current + LEM_Y + 1
    eor current + LEM_FRAME
    sta status + 3
    rts

.globl hash_init, fold, first_record, next_record, store_record, changed, remaining, requested_skill
.section ".bss", "aw", @nobits
.globl core_state
core_state:
    .space ST_SIZE
.globl lems
lems:
    .space MAX_LEMS * LEM_SIZE
rel_buf:
    .space 4
t_lo:
    .space 1
t_hi:
    .space 1
.globl current
current: .space 16
.globl core_active
core_active: .space 1
.globl snd_frame
snd_frame: .space 1
snd_second: .space 1      /* et sekund er gaaet (pc last_seconds) */
.globl core_fast
core_fast: .space 1
.globl hash_on
hash_on: .space 1
changed: .space 1
remaining: .space 1
.globl status, door
status: .space 12
/* REU 0x7f001: x (word), y, animation, frame limit, eight skills,
 * then up to 16 water runs terminated by a zero row. */
door: .space 62
product: .space 4
factor: .space 1

.section ".bss", "aw", @nobits
requested_skill: .space 1
.globl tick_index
tick_index: .space 1
.globl fuses
fuses: .space MAX_LEMS

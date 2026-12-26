/* Working record: x, y, dir, state, frame, fall (words), turned, gone.
 * For Classic 0 the terrain pointer is reconstructed from x,y at each
 * probe. No moving objects or catch in the thin walk path. */
.include "layout.inc"
.equ px, current
.equ py, current + 2
.equ dir, current + 4
.equ state, current + 6
.equ frame, current + 8
.equ fall, current + 10
.equ turned, current + 12
.equ gone, current + 13

.section ".text", "ax", @progbits
.globl step
step:
    lda state
    beq step_walk
    cmp #0x11
    bne check_fall
    jmp dig
check_fall:
    cmp #0x40
    bne not_falling
    jmp fall_step
not_falling:
    cmp #0x42
    bne not_stunned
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
not_stunned:
    cmp #0x5e
    bne trapped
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

advance_frame:
    inc frame
    lda frame
    and #7
    sta frame
    rts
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
    lda py
    sta old_y
    lda py + 1
    sta old_y + 1
    jsr up
    jsr probe
    beq below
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
    lda turned
    beq turn
    jsr beside
    lda #0x6b
    jmp load_anim
turn:
    lda dir
    eor #0xfe
    sta dir
    lda dir + 1
    eor #0xff
    sta dir + 1
    lda #0xff
    sta turned
    jmp beside
crest:
    jsr down
ground:
    lda #0
    sta turned
    rts
below:
    lda #4
    sta tries
lower:
    jsr down
    jsr probe
    bne ground
    dec tries
    bne lower
    jsr ground
    jmp enter_fall

up:
    lda py
    bne up_low
    dec py + 1
up_low:
    dec py
    rts
down:
    inc py
    bne down_done
    inc py + 1
down_done:
    rts
probe:
    lda px
    sta t_x
    lda px + 1
    sta t_x + 1
    lda py
    sta t_y
    lda py + 1
    sta t_y + 1
    jmp solid_at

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
    jsr probe
    bne land
    dec tries
    bne drop
    rts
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
enter_fall:
    lda #3
    sta fall
    lda #0
    sta fall + 1
    lda #0x40
    bne load_anim
.globl enter_walk
enter_walk:
    lda #0
    sta turned
.globl load_anim
load_anim:
    /* ANIMS[n*20], only frame and state affect walk-only rules. */
    sta anim_index
    lda #<REU_ANIMS
    sta reu_addr
    lda #>REU_ANIMS
    sta reu_addr + 1
    lda #7
    sta reu_addr + 2
    ldx anim_index
    beq fetch_anim
anim_offset:
    clc
    lda reu_addr
    adc #20
    sta reu_addr
    bcc anim_next
    inc reu_addr + 1
anim_next:
    dex
    bne anim_offset
fetch_anim:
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
    ldx #1
anim_copy:
    lda anim_buf, x
    sta frame, x
    lda anim_buf + 14, x
    sta state, x
    dex
    bpl anim_copy
    rts

.section ".bss", "aw", @nobits
old_y: .space 2
tries: .space 1
anim_index: .space 1
anim_buf: .space 16

.section ".text", "ax", @progbits
dig:
    inc frame
    lda frame
    and #15
    sta frame
    and #7
    bne dig_done
    jsr queue_dig
    beq dig_down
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
dig_done:
    rts
dig_dx: .byte 0,1,2,254,255
dig_hi: .byte 0,0,0,255,255

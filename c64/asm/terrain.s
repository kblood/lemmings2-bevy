/* PLAN-C64 runde 66/71: M1 step 2a: terrænsondering i asm.
 * spejler l2-sim/src/terrain.rs ptr()/word()/bit() for solid-planet:
 *   row(y)  = y*COLS*2  naar 0 <= y < 672, ellers 0   (rowtab)
 *   at      = (x>>4)*2 + row          (byte-offset i planet)
 *   word    = u16 LE paa REU_PLANES + 4*PLANE_SIZE + at   (solid-planet)
 *   bit     = 0x8000 >> (x&15)                    (masktab)
 * Resultat (0/1) i A og so_res. Ord-cache (sidste at) holder DMA
 * nede naar sonderingen staar fast (Astra §3).
 */

.include "layout.inc"

.equ SOLID_PLANE_OFF, 4 * PLANE_SIZE   /* 125952 = 0x1EC00 */

.section ".text", "ax", @progbits

.globl solid_at
solid_at:
    /* ---- row(y) ---- */
    lda t_y + 1
    cmp #2
    bcc valid_row
    bne so_norow
    lda t_y
    cmp #160
    bcs so_norow
valid_row:
    ldx t_y
    lda rowlo, x
    sta t_at
    lda rowhi, x
    ldx t_y + 1
    beq row_done
row_page:
    clc
    adc #164
    dex
    bne row_page
row_done:
    sta t_at + 1
    jmp so_at
so_norow:
    lda #0
    sta t_at
    sta t_at + 1
so_at:
    /* ---- at += (x>>4)*2 ---- */
    lda t_x
    sta t_rlo
    lda t_x + 1
    sta t_rhi
    ldx #4
so_shr:
    lsr t_rhi
    ror t_rlo
    dex
    bne so_shr
    /* *2 */
    asl t_rlo
    rol t_rhi
    clc
    lda t_at
    adc t_rlo
    sta t_at
    lda t_at + 1
    adc t_rhi
    sta t_at + 1
    /* ---- ord-cache ---- */
    lda t_at
    cmp so_cache_at
    bne so_fetch
    lda t_at + 1
    cmp so_cache_at + 1
    bne so_fetch
    jmp so_hit
so_fetch:
    lda #0x91
    sta reu_cmd
    lda #<so_word
    sta reu_c64
    lda #>so_word
    sta reu_c64 + 1
    lda #2
    sta reu_len
    lda #0
    sta reu_len + 1
    lda t_at
    clc
    adc #<SOLID_PLANE_OFF
    sta reu_addr
    lda t_at + 1
    adc #>SOLID_PLANE_OFF
    sta reu_addr + 1
    lda #1
    ldx t_at + 1
    bpl positive_offset
    lda #0
positive_offset:
    adc #0
    sta reu_addr + 2
    jsr reu_transfer
    lda t_at
    sta so_cache_at
    lda t_at + 1
    sta so_cache_at + 1
so_hit:
    /* ---- maske = 0x8000 >> (x&15) ---- */
    lda t_x
    and #0x0f
    asl
    tax
    lda masktab, x
    sta t_mask
    lda masktab + 1, x
    sta t_mask + 1
    /* ---- word & mask ---- */
    lda so_word
    and t_mask
    sta t_rlo
    lda so_word + 1
    and t_mask + 1
    ora t_rlo
    beq so_zero
    lda #1
    sta so_res
    rts
so_zero:
    lda #0
    sta so_res
    rts

.section ".data", "a", @progbits
rowlo:
    .set row, 0
    .rept 256
    .byte <(row * 164)
    .set row, row + 1
    .endr
rowhi:
    .set row, 0
    .rept 256
    .byte >(row * 164)
    .set row, row + 1
    .endr
/* masktab: 0x8000 >> n for n i 0..15 (LE) */
masktab:
    .byte 0x00, 0x80, 0x00, 0x40, 0x00, 0x20, 0x00, 0x10
    .byte 0x00, 0x08, 0x00, 0x04, 0x00, 0x02, 0x00, 0x01
    .byte 0x80, 0x00, 0x40, 0x00, 0x20, 0x00, 0x10, 0x00
    .byte 0x08, 0x00, 0x04, 0x00, 0x02, 0x00, 0x01, 0x00

.section ".bss", "aw", @nobits
.globl t_x
t_x:
    .space 2
.globl t_y
t_y:
    .space 2
.globl so_res
so_res:
    .space 1
t_at:
    .space 2
t_rlo:
    .space 1
t_rhi:
    .space 1
t_mask:
    .space 2
so_word:
    .space 2
.globl so_cache_at
so_cache_at:
    .space 2
/* Mask 8: hot_x=-8, dx=4, three rows of 0xff80. Apply after
 * all steps so every lemming sees the same surface this tick. */
dig_count: .space 1
dig_index: .space 1
dig_kind: .space MAX_LEMS
paint: .space 1
dig_x: .space MAX_LEMS
dig_page: .space MAX_LEMS
dig_y: .space MAX_LEMS
rows_left: .space 1
pixels_left: .space 1
plane: .space 1
.section ".text", "ax", @progbits
.globl queue_dig
queue_dig:
    ldx dig_count
    lda #0
    sta dig_kind,x
    sec
    lda current
    sbc #4
    sta dig_x,x
    lda current+1
    sbc #0
    sta dig_page,x
    sec
    lda current+2
    sbc #2
    sta dig_y,x
    inc dig_count
    /* Steel probes at -4, 0, +4 span at most two 16-pixel cells.
     * The two endpoints therefore cover the centre as well. */
    lda dig_x,x
    sta t_x
    lda dig_page,x
    sta t_x+1
    jsr steel_at
    bne steel_done
    clc
    lda t_x
    adc #8
    sta t_x
    bcc steel_at
    inc t_x+1
steel_at:
    lda current+2
.globl steel_row
steel_row:
    lsr
    lsr
    lsr
    tax
    lda t_x+1
    asl
    asl
    asl
    asl
    sta t_rlo
    lda t_x
    lsr
    lsr
    lsr
    lsr
    ora t_rlo
    clc
    adc rowlo,x
    sta reu_addr
    lda rowhi,x
    adc #>REU_TILES
    sta reu_addr+1
    lda #2
    sta reu_addr+2
    lda #<so_res
    sta reu_c64
    lda #>so_res
    sta reu_c64+1
    lda #1
    sta reu_len
    lda #0
    sta reu_len+1
    lda #0x91
    sta reu_cmd
    jsr reu_transfer
    lda so_res
steel_done:
    rts
.globl flush_digs
flush_digs:
    lda dig_count
    bne stamp
    rts
stamp:
    /* Samme rækkefølge som flush_stamps i Rust. På bane 2 graver
     * figur 11 i et trin, som figur 10 bygger i samme pass. */
    ldx #0
    stx dig_index
stamp_next:
    lda dig_y,x
    sta t_y
    lda #0
    sta t_y+1
    lda dig_kind,x
    sta paint
    cmp #2
    bcc rectangle
    jmp mask_stamp
rectangle:
    cmp #0
    beq dig_height
    lda #1
    bne height
dig_height:
    lda #3
height:
    sta rows_left
dig_row:
    ldx dig_index
    lda dig_x,x
    sta t_x
    lda dig_page,x
    sta t_x+1
    lda #9
    ldy paint
    beq width
    lda #6
width:
    sta pixels_left
dig_pixel:
    jsr erase_pixel
    jsr next_pixel
    dec pixels_left
    bne dig_pixel
    inc t_y
    dec rows_left
    bne dig_row
stamp_done:
    inc dig_index
    ldx dig_index
    cpx dig_count
    bne stamp_next
    lda #0
    sta dig_count
    rts
next_pixel:
    inc t_x
    bne advanced
    inc t_x+1
advanced:
    rts

erase_pixel:
    lda t_y
    cmp #192
    bcs clipped
    lda t_x+1
    cmp #5
    bcc inside
    bne clipped
    lda t_x
    cmp #32
    bcc inside
clipped:
    rts
inside:
    /* Rust gendanner stål efter sletning. Bevar det direkte her,
     * også når kun kanten af masken rammer stål. */
    lda paint
    bne writable
    lda t_y
    jsr steel_row
    bne clipped
writable:
    jsr gfx_pixel
    ldx t_x
    lda #0
    sta flat_y,x
    jsr solid_at
    lda #0xff
    sta so_cache_at
    sta so_cache_at+1
    lda #5
    sta plane
    lda #<so_word
    sta reu_c64
    lda #>so_word
    sta reu_c64+1
    lda #2
    sta reu_len
    lda #0
    sta reu_len+1
    sta reu_addr+2
    lda t_at
    sta reu_addr
    lda t_at+1
    sta reu_addr+1
erase_plane:
    lda #0x91
    sta reu_cmd
    jsr reu_transfer
    ldx #1
erase_byte:
    lda t_mask,x
    eor #0xff
    and so_word,x
    ldy paint
    beq write_byte
    ldy plane
    cpy #2
    beq write_byte
    ora t_mask,x
write_byte:
    sta so_word,x
    dex
    bpl erase_byte
    dec reu_cmd
    jsr reu_transfer
    clc
    lda reu_addr+1
    adc #>PLANE_SIZE
    sta reu_addr+1
    bcc next_plane
    inc reu_addr+2
next_plane:
    dec plane
    bne erase_plane
    rts

/* Samme pixel i skaermbilledet (view.c viser det): et multicolour-punkt
 * er to pixels bredt. Gravet bliver baggrund (00), bygget bliver %11 med
 * brofarven i farve-RAM. Kaldes kun for t_y < 192. */
gfx_pixel:
    lda #1
    sta gfx_dirty
    lda t_y
    lsr
    lsr
    lsr
    tax
    lda t_x
    and #0xf8
    clc
    adc gfx_rowlo,x
    sta gfx_off
    lda gfx_rowhi,x
    adc t_x+1
    sta gfx_off+1
    lda t_y
    and #7
    ora gfx_off
    sta gfx_off
    /* REU_GFX_BITMAP + gfx_off */
    sta reu_addr
    lda gfx_off+1
    clc
    adc #>REU_GFX_BITMAP
    sta reu_addr+1
    lda #(REU_GFX_BITMAP >> 16)
    adc #0
    sta reu_addr+2
    lda #<gfx_byte
    sta reu_c64
    lda #>gfx_byte
    sta reu_c64+1
    lda #1
    sta reu_len
    lda #0
    sta reu_len+1
    lda #0x91
    sta reu_cmd
    jsr reu_transfer
    lda t_x
    lsr
    and #3
    tax
    lda gfx_pair,x
    ldy paint
    bne gfx_set
    eor #0xff
    and gfx_byte
    jmp gfx_store
gfx_set:
    ora gfx_byte
gfx_store:
    sta gfx_byte
    dec reu_cmd
    jsr reu_transfer
    lda paint
    beq gfx_emptied
    /* cellens nummer er gfx_off / 8 */
    ldx #3
gfx_shift:
    lsr gfx_off+1
    ror gfx_off
    dex
    bne gfx_shift
    lda gfx_off
    sta reu_addr
    lda gfx_off+1
    clc
    adc #>REU_GFX_COLOUR
    sta reu_addr+1
    lda #(REU_GFX_COLOUR >> 16)
    adc #0
    sta reu_addr+2
    lda #<gfx_brick
    sta reu_c64
    lda #>gfx_brick
    sta reu_c64+1
    lda #0x90
    sta reu_cmd
    jsr reu_transfer
gfx_done:
    rts
/* Er hele cellen nu gravet vaek, faar den lemmingfarverne (bob.s tegner
 * med dem, hvor der ikke er andet). */
gfx_emptied:
    lda gfx_byte
    bne gfx_done
    lda gfx_off
    and #0xf8
    sta reu_addr
    lda #<gfx_cell
    sta reu_c64
    lda #>gfx_cell
    sta reu_c64+1
    lda #8
    sta reu_len
    lda #0x91
    sta reu_cmd
    jsr reu_transfer
    lda #0
    ldx #7
gfx_any:
    ora gfx_cell,x
    dex
    bpl gfx_any
    tax
    bne gfx_done
    ldx #3
gfx_shift2:
    lsr gfx_off+1
    ror gfx_off
    dex
    bne gfx_shift2
    lda gfx_off
    sta reu_addr
    lda gfx_off+1
    clc
    adc #>REU_GFX_SCREEN
    sta reu_addr+1
    lda #(REU_GFX_SCREEN >> 16)
    adc #0
    sta reu_addr+2
    lda #<gfx_lem_screen
    sta reu_c64
    lda #>gfx_lem_screen
    sta reu_c64+1
    lda #1
    sta reu_len
    lda #0x90
    sta reu_cmd
    jsr reu_transfer
    lda reu_addr+1
    clc
    adc #>(REU_GFX_COLOUR - REU_GFX_SCREEN)
    sta reu_addr+1
    lda #<gfx_lem_colour
    sta reu_c64
    lda #>gfx_lem_colour
    sta reu_c64+1
    jsr reu_transfer
    rts
gfx_pair:
    .byte 0xc0, 0x30, 0x0c, 0x03
.section ".bss", "aw", @nobits
.globl gfx_rowlo, gfx_rowhi, gfx_brick, gfx_dirty, gfx_lem_screen, gfx_lem_colour
gfx_rowlo: .space 32
gfx_rowhi: .space 32
gfx_brick: .space 1
gfx_dirty: .space 1
gfx_lem_screen: .space 1
gfx_lem_colour: .space 1
gfx_cell: .space 8
gfx_off: .space 2
gfx_byte: .space 1
.section ".text", "ax", @progbits

/* Trinnet fylder seks pixel med farve 7 og fast grund. */
.globl queue_brick
queue_brick:
    ldx dig_count
    lda #1
    sta dig_kind,x
    lda current+2
    sec
    sbc #1
    sta dig_y,x
    lda current
    ldy current+4
    bpl brick_right
    sec
    sbc #4
    bcc brick_store
brick_right:
    sec
brick_store:
    sta dig_x,x
    lda current+1
    sbc #0
    sta dig_page,x
    inc dig_count
    rts

/* Køen gemmer maskens nummer og føddernes position. */
.globl queue_mask
queue_mask:
    ldx dig_count
    sta dig_kind,x
    lda current
    sta dig_x,x
    lda current+1
    sta dig_page,x
    lda current+2
    sta dig_y,x
    inc dig_count
    rts

mask_stamp:
    lsr
    lsr
    clc
    adc #0xd0
    sta reu_addr+1
    lda paint
    ror
    ror
    ror
    and #0xc0
    sta reu_addr
    lda #7
    sta reu_addr+2
    lda #<mask_buf
    sta reu_c64
    lda #>mask_buf
    sta reu_c64+1
    lda #64
    sta reu_len
    lda #0
    sta reu_len+1
    sta paint
    sta mask_index
    lda #0x91
    sta reu_cmd
    jsr reu_transfer
    clc
    lda t_y
    adc mask_buf+1
    sta t_y
mask_row:
    ldx dig_index
    clc
    lda dig_x,x
    adc mask_buf
    sta t_x
    lda dig_page,x
    ldy mask_buf
    bpl positive_dx
    adc #0xff
    jmp set_page
positive_dx:
    adc #0
set_page:
    sta t_x+1
    lda #16
    sta pixels_left
mask_pixel:
    ldx mask_index
    asl mask_buf+3,x
    rol mask_buf+4,x
    bcc transparent
    jsr erase_pixel
transparent:
    jsr next_pixel
    dec pixels_left
    bne mask_pixel
    inc mask_index
    inc mask_index
    inc t_y
    dec mask_buf+2
    bne mask_row
    jmp stamp_done
.section ".bss", "aw", @nobits
mask_buf: .space 64
mask_index: .space 1

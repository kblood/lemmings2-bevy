/* PLAN-C64 runde 66/71: M1 step 2a: terrænsondering i asm.
 * spejler l2-sim/src/terrain.rs ptr()/word()/bit() for solid-planet:
 *   row(y)  = y*COLS*2  naar 0 <= y < ROWS, ellers 0   (rowtab)
 *   at      = (x>>4)*2 + row          (byte-offset i planet)
 *   word    = u16 LE paa REU_PLANES + 4*PLANE_SIZE + at   (solid-planet)
 *   bit     = 0x8000 >> (x&15)                    (masktab)
 * Resultat (0/1) i A og so_res. Ord-cache (sidste at) holder DMA
 * nede naar sonderingen staar fast (Astra §3).
 */

.include "layout.inc"

.equ SOLID_PLANE_OFF, 4 * PLANE_SIZE   /* 125952 = 0x1EB80 */

.section ".text", "ax", @progbits

.globl solid_at
solid_at:
    /* ---- row(y) ---- */
    lda t_y + 1
    bne so_norow
    lda t_y
    cmp #ROWS
    bcs so_norow
    tax
    lda rowtab, x
    sta t_at
    lda rowtab + 1, x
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
    lda #0
    adc #SOLID_PLANE_OFF >> 16
    sta reu_addr + 2
    jsr reu_transfer
    lda t_at
    sta so_cache_at
    lda t_at + 1
    sta so_cache_at + 1
so_hit:
    /* ---- maske = 0x8000 >> (x&15) ---- */
    lda t_x
    and #$0f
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
/* rowtab: y*164 for y i 0..23 (LE) */
rowtab:
    .byte $00, $00, $a4, $00, $48, $01, $ec, $01
    .byte $90, $02, $34, $03, $d8, $03, $7c, $04
    .byte $20, $05, $c4, $05, $68, $06, $0c, $07
    .byte $b0, $07, $54, $08, $f8, $08, $9c, $09
    .byte $40, $0a, $e4, $0a, $88, $0b, $2c, $0c
    .byte $d0, $0c, $74, $0d, $18, $0e, $bc, $0e
/* masktab: 0x8000 >> n for n i 0..15 (LE) */
masktab:
    .byte $00, $80, $00, $40, $00, $20, $00, $10
    .byte $00, $08, $00, $04, $00, $02, $00, $01
    .byte $80, $00, $40, $00, $20, $00, $10, $00
    .byte $08, $00, $04, $00, $02, $00, $01, $00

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
so_cache_at:
    .space 2
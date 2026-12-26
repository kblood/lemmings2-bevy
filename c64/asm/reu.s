/* PLAN-C64 runde 69: REU-DMA-hjælper i asm. Spejler registersekvensen
 * i c64/rs/src/reu.rs transfer(): $DF02 (C64-adresse), $DF04/$DF05/$DF06
 * (REU-adresse 24-bit), $DF07/$DF08 (laengde), $DF0A = 0, hegn, $DF01
 * (kommando: 0x90 STASH, 0x91 FETCH), hegn. Parametre goes via .bss-
 * symbolerne reu_cmd/reu_c64/reu_addr/reu_len, saa C kan kalde uden
 * ABI-bøvleri. IRQ skal holdes styret af kaldende: DMA-sekvensen er
 * atomic i practice kun hvis IRQ er slaaet fra under write-fasen. */

.include "layout.inc"

.section .text, "ax", @progbits
.globl reu_transfer
reu_transfer:
    sei
    lda reu_c64
    sta $DF02
    lda reu_c64 + 1
    sta $DF03
    lda reu_addr
    sta $DF04
    lda reu_addr + 1
    sta $DF05
    lda reu_addr + 2
    sta $DF06
    lda reu_len
    sta $DF07
    lda reu_len + 1
    sta $DF08
    lda #0
    sta $DF0A
    nop
    nop
    lda reu_cmd
    sta $DF01
    nop
    nop
    cli
    rts

.section .bss, "aw", @nobits
.globl reu_cmd
reu_cmd:
    .space 1
.globl reu_c64
reu_c64:
    .space 2
.globl reu_addr
reu_addr:
    .space 3
.globl reu_len
reu_len:
    .space 2
/* PLAN-C64 runde 69: REU-DMA-hjælper i asm. Spejler registersekvensen
 * i c64/rs/src/reu.rs transfer(): 0xDF02 (C64-adresse), 0xDF04/0xDF05/0xDF06
 * (REU-adresse 24-bit), 0xDF07/0xDF08 (laengde), 0xDF0A = 0, hegn, 0xDF01
 * (kommando: 0x90 STASH, 0x91 FETCH), hegn. Parametre goes via .bss-
 * symbolerne reu_cmd/reu_c64/reu_addr/reu_len, saa C kan kalde uden
 * ABI-bøvleri. IRQ skal holdes styret af kaldende: DMA-sekvensen er
 * atomic i practice kun hvis IRQ er slaaet fra under write-fasen. */

.include "layout.inc"

.section .text, "ax", @progbits
.globl reu_transfer
reu_transfer:
    php
    sei
    lda reu_c64
    sta 0xDF02
    lda reu_c64 + 1
    sta 0xDF03
    lda reu_addr
    sta 0xDF04
    lda reu_addr + 1
    sta 0xDF05
    lda reu_addr + 2
    sta 0xDF06
    lda reu_len
    sta 0xDF07
    lda reu_len + 1
    sta 0xDF08
    lda #0
    sta 0xDF0A
    nop
    nop
    lda reu_cmd
    sta 0xDF01
    nop
    nop
    ; Vent til DMA'en er færdig (DF0B bit 7 = busy): uden denne vent
    ; falder sammentræffende overførsler fra hinanden (runde 238).
    plp
    rts

.section .bss.bwait, "aw", @nobits
busy_to:	.zero 1

.section .bss.reuparams, "aw", @nobits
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
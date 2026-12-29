/* REU-DMA. Parametrene reu_c64, reu_addr og reu_len ER REU'ens egne registre
 * ($DF02-$DF08): den, der kalder, skriver lige i dem, og reu_transfer skriver kun
 * kommandoen. Kommandobit 5 (autoload) saetter registrene tilbage, naar
 * overfoerslen er slut, saa de beholder deres vaerdi fra kald til kald, som var
 * de variable. Derfor gaelder:
 *   - Skriv dem kun, mens I/O er koblet ind ($01 = $35-$37).
 *   - En afbrydelse maa ikke bruge REU'en (irq.s goer det ikke).
 *   - Laes ikke reu_addr+2 tilbage: de oeverste bits er sat paa smaa REU'er.
 *   - $DF0A er 0 (begge adresser taeller op); den, der aendrer den, skriver 0 igen.
 * reu_cmd (0x90 gem, 0x91 hent) er en almindelig byte. */

.include "layout.inc"

.globl reu_c64, reu_addr, reu_len
.equ reu_c64,  0xDF02
.equ reu_addr, 0xDF04
.equ reu_len,  0xDF07

.section .text, "ax", @progbits
.globl reu_transfer
reu_transfer:
    lda reu_cmd
    ora #0x20
    sta 0xDF01
    rts

/* Som reu_transfer, men C64-adressen er RAM under I/O ($D000-$DFFF): DMA'en
 * venter paa en skrivning til $FF00 (kommandobit 4 = 0), som sker med $01 = $34.
 * $FF00 ligger i bitmap B og skrives tilbage uaendret. */
.globl reu_transfer_ram
reu_transfer_ram:
    php
    sei
    lda reu_cmd
    and #0xEF
    ora #0x20
    sta 0xDF01
    lda 0x01
    tax
    lda #0x34
    sta 0x01
    lda 0xFF00
    sta 0xFF00
    nop                 /* MiSTer med turbo: DMA'en begynder op til 3 cyklusser senere */
    stx 0x01
    plp
    rts

/* i .data: bruges, foer bss nulstilles (swap.S) */
.section .data.reuparams, "aw", @progbits
.globl reu_cmd
reu_cmd:
    .space 1

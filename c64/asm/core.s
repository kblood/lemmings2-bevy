/* PLAN-C64 runde 66: M1-skel for den haandskrevne 6502 walk-core.
 * Kun stubs der opfylder core.h's C-graense; al logik kommer i
 * milepael M1 (walk-only paritet mod 0x27c2936e, PLAN runde 55/61).
 * ABI: llvm-mos/cc65-kompatibel where meaningful; 16-bit pegere
 * returneres i A (low) / X (high). */

.include "layout.inc"

.section .text, "ax", @progbits

.globl core_init
core_init:
    /* TODO M1: zero-page-opsaetning, Mem-pegere, REU-barrierer */
    rts

.globl core_pass
core_pass:
    /* TODO M1: eet logisk pass: ur, frigivelse, tick-taeller,
     * run_ticks i stabil raekkefolge efter lemming-id */
    rts

.globl core_status
core_status:
    lda #<status
    ldx #>status
    rts

.section .bss, "aw", @nobits
/* Statusord: hash, saved, over-flag (4 byte): */
status:
    .space 4
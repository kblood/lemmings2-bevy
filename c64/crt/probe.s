; CRT-probe: finder bank-skift-registrene paa Ultimate/VICE.
; Bank 0: dette program paa $8000. Alle andre banker fyldt med bank-nr.
; Siden $E000-bank 0 indeholder reset-vektor -> $8000.
; Programmet skriver kandidat-registre og logger $8000/$A000/$E000
; som hex-paar paa skærmens første rækker, derefter stop.
        .section ".text", "ax", @progbits
        .org 0x8000
start:
        lda #0x37
        sta 0x01
        lda #0xC3
        sta 0xd018
        lda #0x7
        sta 0xd021
        ldx #0
        lda #' '
clr:
        sta 0x0400, x
        sta 0x0488, x
        sta 0x04f0, x
        sta 0x0558, x
        sta 0x05c0, x
        sta 0x0628, x
        sta 0x0690, x
        sta 0x06f8, x
        inx
        bne clr
        ldx #0
        stx row
        jsr try_df00
        jsr try_df10
        jsr try_df20
        jsr try_df30
        jsr try_df01
        jsr try_df11
        brk
; logger: $8000, $A000, $E000 som 6 hex-cifre paa nuværende række
log3:
        lda 0x8000
        jsr puthex
        lda 0xA000
        jsr puthex
        lda 0xE000
        jsr puthex
        lda #' '
        jsr putch
        inc row
        rts
puthex:
        pha
        lsr a
        lsr a
        lsr a
        lsr a
        jsr putnib
        pla
        and #0x0f
        jmp putnib
putnib:
        cmp #10
        bcc dgt
        adc #6
dgt:
        adc #'0'
        jmp putch
putch:
        ldy row
        lda rows, y
        sta scrptr
        lda rowhi, y
        sta scrptr+1
        ldy col
        sta (scrptr), y
        inc col
        cpy #39
        bne done
        lda #0
        sta col
done:
        rts
; forsøg: skriv vaerdi til register, log, skriv 0, log
try_df00:
        lda #0x11
        sta 0xdf00
        jsr log3
        lda #0
        sta 0xdf00
        jsr log3
        rts
try_df10:
        lda #0x11
        sta 0xdf10
        jsr log3
        lda #0
        sta 0xdf10
        jsr log3
        rts
try_df20:
        lda #0x11
        sta 0xdf20
        jsr log3
        lda #0
        sta 0xdf20
        jsr log3
        rts
try_df30:
        lda #0x11
        sta 0xdf30
        jsr log3
        lda #0
        sta 0xdf30
        jsr log3
        rts
try_df01:
        lda #0x11
        sta 0xdf01
        jsr log3
        lda #0
        sta 0xdf01
        jsr log3
        rts
try_df11:
        lda #0x11
        sta 0xdf11
        jsr log3
        lda #0
        sta 0xdf11
        jsr log3
        rts
        .section ".bss", "aw", @nobits
row:    .space 1
col:    .space 1
scrptr: .space 2
rows:   .byte 0x00, 0x28, 0x50, 0x78, 0xa0, 0xc8, 0xf0, 0x18, 0x40, 0x68
rowhi:  .byte 0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x05, 0x05, 0x05

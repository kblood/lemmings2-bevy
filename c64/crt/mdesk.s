; Magic Desk-probe v2: bankvalg via $DE00?
; Bank 0 indeholder dette program paa $8000; kopieres til RAM $0800
; foer bankskift. Banker 1..15 fyldt med bank-nr. Logges som hex
; ($8000- og $A000-byte) paa skærmens første rækker.
        .section ".text", "ax", @progbits
boot:
        lda #0x37
        sta 0x01
        ldx #0
cpl:
        lda 0x8000, x
        sta 0x0800, x
        lda 0x8100, x
        sta 0x0900, x
        lda 0x8200, x
        sta 0x0a00, x
        lda 0x8300, x
        sta 0x0b00, x
        inx
        bne cpl
        jmp 0x0800
main:
        lda #0xC3
        sta 0xd018
        lda #0x7
        sta 0xd021
        lda #0
        sta row
        sta col
        ldx #0
clr:
        lda #' '
        sta 0x0400, x
        sta 0x0488, x
        sta 0x04f0, x
        sta 0x0558, x
        inx
        bne clr
        jsr t_de00
        jsr t_de01
        jsr t_de02
        jsr t_de03
        jsr t_de80
        jsr t_de00
        brk
t_de00:
        lda #0
        sta 0xde00
        jmp log2
t_de01:
        lda #1
        sta 0xde00
        jmp log2
t_de02:
        lda #2
        sta 0xde00
        jmp log2
t_de03:
        lda #3
        sta 0xde00
        jmp log2
t_de80:
        lda #0x80
        sta 0xde00
        jmp log2
log2:
        lda 0x8000
        jsr puthex
        lda 0xA000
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
row:    .byte 0
col:    .byte 0
scrptr: .byte 0, 0
rows:   .byte 0x00, 0x28, 0x50, 0x78, 0xa0, 0xc8
rowhi:  .byte 0x04, 0x04, 0x04, 0x04, 0x04, 0x04

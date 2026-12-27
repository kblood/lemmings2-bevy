        .section .text,"ax",@progbits
        .global _start
_start:
        lda     #65
        sta     $0500
        lda     #$37
        sta     $01
        lda     #1
        ldx     #8
        ldy     #0
        jsr     $ffba
        lda     #4
        ldx     #<fname
        ldy     #>fname
        jsr     $ffbd
        jsr     $ffc0
        bcc     ok1
        lda     #'E'
        sta     $0500
        jmp     halt
ok1:    ldx     #1
        jsr     $ffc6
        bcc     ok2
        lda     #'C'
        sta     $0500
        jmp     halt
ok2:    ldx     #0
loop:   jsr     $ffcf
        sta     $0520,x
        inx
        cpx     #16
        bne     loop
        lda     #'O'
        sta     $0500
        lda     #'K'
        sta     $0501
halt:   jmp     halt
fname:  .ascii "TEST"

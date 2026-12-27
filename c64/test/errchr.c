/* OPEN/CHKIN/CHRIN paa TEST, derefter laes fejlkanal 15 til $0540. */
typedef unsigned char u8;
#define P8(a) (*(volatile u8 *)(a))
__asm__(
".section .text.errchr,\"ax\",@progbits\n"
".global err_open_chkin_chrin\n"
"err_open_chkin_chrin:\n"
"        lda     #$37\n"
"        sta     $01\n"
"        lda     #1\n"
"        ldx     #8\n"
"        ldy     #0\n"
"        jsr     $ffba\n"
"        lda     #4\n"
"        ldx     #<ec_name\n"
"        ldy     #>ec_name\n"
"        jsr     $ffbd\n"
"        jsr     $ffc0\n"
"        bcc     1f\n"
"        lda     #'E'\n"
"        sta     $0500\n"
"        rts\n"
"1:      ldx     #1\n"
"        jsr     $ffc6\n"
"        bcc     2f\n"
"        lda     #'C'\n"
"        sta     $0500\n"
"        rts\n"
"2:      jsr     $ffcf\n"
"        sta     $0530\n"
"        lda     #'O'\n"
"        sta     $0500\n"
"        lda     #'K'\n"
"        sta     $0501\n"
"        ldx     #15\n"
"        jsr     $ffc6\n"
"        ldx     #0\n"
"3:      jsr     $ffcf\n"
"        sta     $0540,x\n"
"        inx\n"
"        cpx     #32\n"
"        bne     3b\n"
"        rts\n"
"ec_name:\n"
"        .ascii \"TEST\"\n"
);
extern void err_open_chkin_chrin(void);
int main(void) {
    err_open_chkin_chrin();
    for (;;) ;
    return 0;
}

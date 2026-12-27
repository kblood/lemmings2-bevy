/* Åbn kataloget ($, 15,8,15) + CHKIN + CHRIN x32 til $0520. */
typedef unsigned char u8;
#define P8(a) (*(volatile u8 *)(a))
__asm__(
".section .text.asmchr,\"ax\",@progbits\n"
".global asm_dir_chrin\n"
"asm_dir_chrin:\n"
"        lda     #$37\n"
"        sta     $01\n"
"        lda     #15\n"
"        ldx     #8\n"
"        ldy     #15\n"
"        jsr     $ffba\n"
"        lda     #1\n"
"        ldx     #<ac_name\n"
"        ldy     #>ac_name\n"
"        jsr     $ffbd\n"
"        jsr     $ffc0\n"
"        bcc     1f\n"
"        lda     #'E'\n"
"        sta     $0500\n"
"        rts\n"
"1:      ldx     #15\n"
"        jsr     $ffc6\n"
"        bcc     2f\n"
"        lda     #'C'\n"
"        sta     $0500\n"
"        rts\n"
"2:      ldx     #0\n"
"3:      jsr     $ffcf\n"
"        sta     $0520,x\n"
"        inx\n"
"        cpx     #32\n"
"        bne     3b\n"
"        lda     #'O'\n"
"        sta     $0500\n"
"        lda     #'K'\n"
"        sta     $0501\n"
"        rts\n"
"ac_name:\n"
"        .ascii \"$\"\n"
);
extern void asm_dir_chrin(void);
int main(void) {
    asm_dir_chrin();
    for (;;) ;
    return 0;
}

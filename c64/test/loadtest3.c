/* LOAD "TEST" (sekundaer 1) -> header "TE" = $4554. Dump $4554-$456F. */
typedef unsigned char u8;
#define P8(a) (*(volatile u8 *)(a))
u8 k_fname[8];
u8 k_flen;
__asm__(
".global k_namload\n"
".section .text.k_namload,\"ax\",@progbits\n"
"k_namload:\n"
"        cli\n"
"        lda     #<loadaddr\n"
"        sta     $2b\n"
"        lda     #>loadaddr\n"
"        sta     $2c\n"
"        lda     #1\n"
"        ldx     #8\n"
"        ldy     #0\n"
"        jsr     $ffba\n"
"        lda     k_flen\n"
"        ldx     #<k_fname\n"
"        ldy     #>k_fname\n"
"        jsr     $ffbd\n"
"        jsr     $ffd5\n"
"        bcc     1f\n"
"        lda     #1\n"
"        rts\n"
"1:      lda     #0\n"
"        rts\n"
"loadaddr: .word $c100\n"
);
extern unsigned char k_namload(void);
static void puthex(u8 v, unsigned addr) {
    P8(addr) = (u8)((v >> 4) < 10 ? '0' + (v >> 4) : 'A' + (v >> 4) - 10);
    P8(addr + 1) = (u8)((v & 15) < 10 ? '0' + (v & 15) : 'A' + (v & 15) - 10);
}
int main(void) {
    unsigned i;
    u8 rc;
    P8(0x01) = 0x37;
    k_fname[0]='T'; k_fname[1]='E'; k_fname[2]='S'; k_fname[3]='T';
    k_flen = 4;
    rc = k_namload();
    P8(0x01) = 0x37;
    P8(0x0500) = 'L'; P8(0x0501) = 'O'; P8(0x0502) = 'A'; P8(0x0503) = 'D';
    P8(0x0504) = ':'; P8(0x0505) = (u8)('0' + rc);
    for (i = 0; i < 16; ++i) puthex(P8(0x4554 + i), 0x0507 + i * 2);
    for (;;) ;
    return 0;
}

/* Koer 20000 loekkeiterationer, maal rasterlinjer foer/efter. */
typedef unsigned char u8;
#define P8(a) (*(volatile u8 *)(a))
int main(void) {
    unsigned long i; unsigned before, after;
    P8(0x01) = 0x37;
    before = P8(0xD011) & 0x80 ? P8(0xD012) + 256 : P8(0xD012);
    for (i = 0; i < 200000; ++i) { *(volatile u8 *)0x0330 = (u8)i; }
    after = P8(0xD011) & 0x80 ? P8(0xD012) + 256 : P8(0xD012);
    if (after < before) after += 312;
    /* Skriv (after-before) i hex til $0500 */
    P8(0x0500) = (u8)(after - before);
    P8(0x0501) = (u8)((after - before) >> 8);
    P8(0x0502) = 'X';
    for (;;) ;
    return 0;
}

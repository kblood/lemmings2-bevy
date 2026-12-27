/* PLAN-C64 kriterie 63-forensik (runde 247): paalidelig aflaesning.
 * Satter bitmap-mode, single-colour, og skriver readback af
 * $d011/$d016/$d018 som 8-hvide-blokke i bitmap-raekke 0 ved
 * $4000: hvid blok k = bit sat. Screenshotten afloeses med PIL:
 * hvide pixelpositioner i foerste raekke = vaerdierne. */
#define P8(a) (*(volatile unsigned char *)(a))

#ifndef VARIANT
#define VARIANT 0
#endif

int main(void)
{
    unsigned char v11, v16, v18;
    unsigned k;
    P8(0xD011) = (unsigned char)((P8(0xD011) & 0xF7) | 0x08); /* bitmap on */
    P8(0xD016) = 0x00;                                        /* single-colour */
    P8(0xD018) = (unsigned char)((P8(0xD018) & 0xF8) | VARIANT);
    P8(0xD022) = 6;   /* background blue */
    P8(0xD023) = 1;   /* foreground hvid */
    P8(0xD022) = (P8(0xD011) & 8) ? 3 : 14; /* groen = bit 3 sat */
    v11 = P8(0xD011);
    v16 = P8(0xD016);
    v18 = P8(0xD018);
    P8(0xD01A) = 0;
    P8(0xD020) = 5;
    for (;;) {
        (void)P8(0xDC01);
    }
}
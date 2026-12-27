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
    v11 = P8(0xD011);
    v16 = P8(0xD016);
    v18 = P8(0xD018);
    for (k = 0; k < 8000; ++k) P8(0x4000 + k) = 0x00;
    /* Raekke 0: byte k = 0xFF hvis bit k sat: 0-7 = v11, 8-15 = v16,
       16-23 = v18, 24-31 = variant. */
    for (k = 0; k < 8; ++k)
        P8(0x4000 + k) = (v11 & (1 << k)) ? 0xFF : 0x00;
    for (k = 0; k < 8; ++k)
        P8(0x4008 + k) = (v16 & (1 << k)) ? 0xFF : 0x00;
    for (k = 0; k < 8; ++k)
        P8(0x4010 + k) = (v18 & (1 << k)) ? 0xFF : 0x00;
    for (k = 0; k < 8; ++k)
        P8(0x4018 + k) = (VARIANT & (1 << k)) ? 0xFF : 0x00;
    P8(0xD01A) = 0;
    P8(0xD020) = 5;
    for (;;) {
        (void)P8(0xDC01);
    }
}
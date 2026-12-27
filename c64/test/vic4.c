/* PLAN-C64 kriterie 63-forensik (runde 246): probe 1: slog
 * $d011 bit 3 (bitmap-mode) goemennem? Border gult = bit 3 sat,
 * toedt = ikke sat. Ingen moenster, ingen REU. */
#define P8(a) (*(volatile unsigned char *)(a))

#ifndef VARIANT
#define VARIANT 0
#endif

int main(void)
{
    /* Probe 1: default-bit 3 i $d011 so goem nem border:
       gult = sat, toedt = fri. */
    {
        unsigned char d = P8(0xD011);
        P8(0xD020) = (d & 8) ? 5 : 1;
    }
    /* Probe 3: skriv 0x00 til $d011 og laes tilbage: border = readback. */
    P8(0xD011) = 0x00;
    P8(0xD020) = P8(0xD011) & 15;
    P8(0xD011) = (unsigned char)((P8(0xD011) & 0xF7) | 0x08); /* bitmap on */
    P8(0xD016) = 0x40;                                        /* multicolor */
    P8(0xD018) = (unsigned char)((P8(0xD018) & 0xF8) | VARIANT);
    P8(0xD021) = 6;  /* baggrund blue */
    P8(0xD024) = 1;  /* mc farve 0: hvid */
    P8(0xD025) = 10; /* mc farve 1: orange */
    P8(0xD01A) = 0;  /* raster-IRQ fra */
    P8(0xD020) = ((P8(0xD011) & 8) ? 5 : 1) + 16; /* probe 2: readback efter write (+16 = graa/noerre) */
    for (;;) {
        (void)P8(0xDC01);
    }
}
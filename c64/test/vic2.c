/* PLAN-C64 kriterie 63-forensik (runde 245): isoleret VIC-II
 * multicolour-bitmap-test. Skriver et moenster til alle tre
 * kandidatomraader ($0000, $2000, $4000) og skruer bitmap-mode
 * paa med $d011 bit 3, multicolour $d016 bit 6 og $d018
 * screen-bits = VARIANT. Screenshotten afsoerer hvilken variant
 * der peger paa et maensteromraade (bank-tabellen afloeres). */
#include <stddef.h>

#define P8(a) (*(volatile unsigned char *)(a))

#ifndef VARIANT
#define VARIANT 0
#endif

int main(void)
{
    unsigned char *p;
    unsigned i;
    /* Moenster: skiftende rader af 0x00 (bg) og 0x55/0xAA (mc-farver). */
    for (i = 0; i < 8000; ++i) {
        P8(0x2000 + i) = (unsigned char)((i / 8) & 1 ? 0xAA : 0x00);
        P8(0x4000 + i) = (unsigned char)((i / 8) & 1 ? 0x55 : 0xAA);
        P8(0x0000 + i) = (unsigned char)((i / 8) & 1 ? 0x00 : 0x55);
    }
    P8(0xD011) = (unsigned char)((P8(0xD011) & 0xF7) | 0x08); /* bitmap on */
    P8(0xD016) = 0x40;                                        /* multicolor */
    P8(0xD018) = (unsigned char)((P8(0xD018) & 0xF8) | VARIANT);
    P8(0xD021) = 6;  /* baggrund blue */
    P8(0xD024) = 1;  /* mc farve 0: hvid */
    P8(0xD025) = 10; /* mc farve 1: orange */
    P8(0xD01A) = 0;  // raster-IRQ fra: draeber REU-transfers i standalone-PRGs (runde 245)
    P8(0xD020) = 5;  /* border yellow = loop koerer */
    /* Aflaes registervaerdierne tilbage via REU (0x7e100): */
    extern unsigned char reu_cmd, reu_c64;
    extern unsigned char reu_addr[3];
    extern unsigned short reu_len;
    extern void reu_transfer(void);
    static unsigned char rb2[4];
    {
        rb2[0] = P8(0xD011);
        rb2[1] = P8(0xD016);
        rb2[2] = P8(0xD018);
        rb2[3] = (unsigned char)VARIANT;
    }
    for (;;) {
        unsigned n;
        for (n = 0; n < 300; ++n) (void)P8(0xDC01);
        /* Gentag STASH'en: enkeltstoejte REU-transfers efter boot
           falder fra hinanden i VICE (runde 245-observation). */
        reu_cmd = 0x90;
        reu_c64 = (unsigned short)(unsigned)rb2;
        reu_addr[0] = 0x00;
        reu_addr[1] = 0xE1;
        reu_addr[2] = 0x07;
        reu_len = 4;
        reu_transfer();
    }
}
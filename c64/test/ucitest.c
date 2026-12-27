/* Proeve af Command Interface paa rigtig maskine. Resultatet laegges paa $C000
   og laeses hjem over netvaerket (test/ucitest.py). */
#include "../uci.h"
#include <string.h>

#define OUT ((volatile unsigned char *)0xC000)
#define P8(a) (*(volatile unsigned char *)(a))
#define P16(a) (*(volatile unsigned short *)(a))

#ifndef UCI_FILE
#define UCI_FILE "/Temp/ucitest.bin"
#endif
#ifndef UCI_OFFSET
#define UCI_OFFSET 0x80000ul
#endif
#define TEST_LEN 0x80000ul /* et banebillede: 512 KB */

static unsigned char block[256];

int main(void)
{
    static unsigned char reply[64];
    static const unsigned char identify[2] = { 0x01, 0x01 };
    static const unsigned char getpath[2] = { 0x01, 0x12 };
    unsigned long off;
    unsigned short sum = 0, mix = 0, i;
    unsigned char t0, t1;

    for (i = 0; i < 256; ++i) OUT[i] = 0;
    OUT[1] = uci_present();
    if (!OUT[1]) { OUT[0] = 0xEE; return 0; }
    OUT[2] = uci_command(identify, 2, reply, sizeof reply);
    memcpy((void *)(OUT + 16), reply, 40);
    OUT[3] = uci_command(getpath, 2, reply, sizeof reply);
    memcpy((void *)(OUT + 64), reply, 40);
    OUT[4] = uci_open(UCI_FILE);
    if (OUT[4] == 0) {
        OUT[5] = uci_seek(UCI_OFFSET);
        /* CIA2 TOD: tiendedele og sekunder omkring overfoerslen */
        P8(0xDD0B) = 0; P8(0xDD0A) = 0; P8(0xDD09) = 0; P8(0xDD08) = 0;
        OUT[6] = uci_load_reu(0, TEST_LEN);
        t1 = P8(0xDD09); t0 = P8(0xDD08);
        OUT[7] = t1; OUT[8] = t0; /* BCD-sekunder og tiendedele */
        uci_close();
        /* hent REU'en tilbage i 256-byte stykker og summer */
        for (off = 0; off < TEST_LEN; off += 256) {
            P16(0xDF02) = (unsigned short)block; P16(0xDF04) = (unsigned short)off;
            P8(0xDF06) = (unsigned char)(off >> 16); P16(0xDF07) = 256;
            P8(0xDF0A) = 0; P8(0xDF01) = 0x91;
            for (i = 0; i < 256; ++i) {
                sum = (unsigned short)(sum + block[i]);
                mix = (unsigned short)(mix + sum); /* raekkefoelgen taeller */
            }
        }
        OUT[9] = (unsigned char)sum; OUT[10] = (unsigned char)(sum >> 8);
        OUT[11] = (unsigned char)mix; OUT[12] = (unsigned char)(mix >> 8);
    }
    OUT[0] = 0xAA; /* faerdig */
    for (;;) ;
}

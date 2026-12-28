/* Den del af introen, der bliver i programmet: henter afspilleren til $9000 og kalder den.
   Alt andet ligger i intro.bin (se ../INTRO.md). */
#include "intro.h"
#include "../uci.h"

typedef unsigned char u8;
#define P8(a) (*(volatile u8 *)(a))

static void fetch(unsigned c64, unsigned long reu, unsigned len)
{
    P8(0xDF02) = (u8)c64;
    P8(0xDF03) = (u8)(c64 >> 8);
    P8(0xDF04) = (u8)reu;
    P8(0xDF05) = (u8)(reu >> 8);
    P8(0xDF06) = (u8)(reu >> 16);
    P8(0xDF07) = (u8)len;
    P8(0xDF08) = (u8)(len >> 8);
    P8(0xDF0A) = 0;
    P8(0xDF01) = 0x91;
}

void intro_run(const char *pak)
{
    static u8 head[6];
    if (pak && uci_present() && !uci_open(pak)) {
        if (!uci_seek(INTRO_PAK)) uci_load_reu(INTRO_REU, 0x1500);
        uci_close();
    }
    fetch((unsigned)head, INTRO_REU, sizeof head);
    if (head[0] != 'L' || head[1] != '2' || head[2] != 'I' || head[3] != 'N') return;
    fetch(INTRO_CODE, INTRO_REU + 256, 0x1000);
    fetch(INTRO_CODE_HIGH, INTRO_REU + 256 + 0x1000, (head[4] | (unsigned)head[5] << 8) - 0x1000);
    ((void (*)(const char *))INTRO_CODE)(pak);
}

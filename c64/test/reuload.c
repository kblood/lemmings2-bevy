/* Host-drevet REU-loader til C64 Ultimate: vent paa kontrolblok
   ved $C000, STASH 4 KB fra RAM-buffer $A000 til REU-offset, og
   meld færdig. Hostet (u64-reuload.py) fyrer blok efter blok via
   REST writemem. Kontrolblok: $C000 go (1=laes), $C001-$C003 REU-
   offset (24-bit LE), $C004-$C005 længde (u16), $C008 done. */
#include "reu.h"

static volatile unsigned char *ctl = (volatile unsigned char *)0xc000;
static unsigned char *buf = (unsigned char *)0xa000;

int main(void) {
    for (;;) {
        unsigned long off;
        unsigned len;
        unsigned char i;
        while (!ctl[0] || ctl[8]) {}
        off = ctl[1] | ((unsigned long)ctl[2] << 8) | ((unsigned long)ctl[3] << 16);
        len = ctl[4] | ((unsigned)ctl[5] << 8);
        reu_addr[0] = off & 0xff;
        reu_addr[1] = (off >> 8) & 0xff;
        reu_addr[2] = (off >> 16) & 0xff;
        reu_c64 = (unsigned)buf;
        reu_len = len;
        reu_cmd = 0x90;
        reu_transfer();
        ctl[8] = 1;
        ctl[0] = 0;
        (void)i;
    }
}

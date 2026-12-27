/* Prober REU-indhold efter preload: henter kendte offsets og
   kopierer dem til C64-RAM $C000 for laesning via REST readmem. */
#include "reu.h"

static unsigned char buf[16];

static void fetch_to(unsigned long reu, volatile unsigned char *dst) {
    reu_addr[0] = reu & 0xff;
    reu_addr[1] = (reu >> 8) & 0xff;
    reu_addr[2] = (reu >> 16) & 0xff;
    reu_c64 = (unsigned)buf;
    reu_len = 16;
    reu_cmd = 0x91;
    reu_transfer();
    {
        unsigned char i;
        for (i = 0; i < 16; ++i) dst[i] = buf[i];
    }
}

int main(void) {
    volatile unsigned char *ram = (volatile unsigned char *)0xc000;
    fetch_to(0x00000, ram);
    fetch_to(0x41204, ram + 16);
    fetch_to(0x7a600, ram + 32);
    fetch_to(0x80000, ram + 48);
    ram[64] = 'R'; ram[65] = 'E'; ram[66] = 'U'; ram[67] = 'O'; ram[68] = 'K';
    for (;;) {}
}

#include "core.h"
#include "reu.h"

static unsigned long out[2];
static unsigned char row[7];

int main(void) {
    core_init(out);
    for (unsigned i = 0; i < 1000; ++i) {
        core_pass(out);
        unsigned long *s = core_status();
        for (unsigned char j = 0; j < 4; ++j)
            row[j] = ((unsigned char *)s)[j];
        row[4] = core_active;
        row[5] = s[1];
        row[6] = s[2];
        unsigned addr = 0xb000 + i * 7;
        reu_addr[0] = addr;
        reu_addr[1] = addr >> 8;
        reu_addr[2] = 7;
        reu_c64 = (unsigned)row;
        reu_len = sizeof row;
        reu_cmd = 0x90;
        reu_transfer();
        /* RAM-spejl til $A000: REST-API'en (C64 Ultimate) kan ikke
           laese REU, men kan DMA-laese C64-RAM via readmem. Paa
           VICE er spejlet ufarligt. */
        {
            unsigned char *mir = (unsigned char *)0xa000 + i * 7;
            unsigned char j;
            for (j = 0; j < 7; ++j) mir[j] = row[j];
        }
    }
    *(volatile unsigned char *)0xc000 = 'M';
    *(volatile unsigned char *)0xc001 = '1';
    *(volatile unsigned char *)0xc002 = 'O';
    *(volatile unsigned char *)0xc003 = 'K';
    *(volatile unsigned char *)0xd020 = 5;
    /* Skærmbesked: paritetsraekkerne ligger i REU ved 0xB000 - paa
       ægte maskine laeses de med C64U, her sammenlignes de host-side
       (PLAN-C64 kriterie 62 fysisk test). */
    {
        const char msg[] = "M1 PARITET KOERT - LAES REU 0xB000";
        unsigned char *scr = (unsigned char *)0x0400;
        unsigned k;
        for (k = 0; k < sizeof(msg) - 1; ++k)
            scr[40 * 3 + k] = (unsigned char)msg[k];
    }
    for (;;) {}
}

/* Hastighedsprobe til kriterie 69: koer core_pass i taet loekke uden
 * pacing, spejler pcount, stoerste active og status til REU 0x7d000.
 * Gulv: 12,5 logiktrin i sekundet med 20 figurer pa PAL:
 * 12,5 * 2000 = 25000 trin pr. 2 s; cyklusloet pr. trin = 985248/12,5
 * = 78820; 2000 trin = 157640000 cyklusser. speed.sh saetter loftet. */
#include "core.h"
#include "reu.h"

static unsigned long out[2];
static unsigned char row[8];
unsigned char g_minutes; /* symbol som core.s refererer */

static void spejl(unsigned i, unsigned char maxact)
{
    unsigned long *s = core_status();
    row[0] = 0xBB;
    row[1] = (unsigned char)i;
    row[2] = (unsigned char)(i >> 8);
    row[3] = maxact;
    row[4] = (unsigned char)s[1];
    row[5] = (unsigned char)s[2];
    reu_addr[0] = 0x00;
    reu_addr[1] = 0xd0;
    reu_addr[2] = 0x07;
    reu_c64 = (unsigned)row;
    reu_len = sizeof row;
    reu_cmd = 0x90;
    reu_transfer();
}

int main(void) {
    unsigned i;
    unsigned char maxact = 0;
    g_minutes = 5;
    core_init(out);
    core_set_minutes();
    for (i = 0; i < 2000; ++i) {
        core_pass(out);
        if (core_active > maxact) maxact = core_active;
        if ((i % 100) == 99) spejl(i, maxact);
    }
    spejl(i, maxact);
    *(volatile unsigned char *)0xd020 = 7;
    for (;;) {}
}
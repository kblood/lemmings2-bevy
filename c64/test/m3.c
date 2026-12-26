#include "core.h"
#include "reu.h"

static unsigned long out[2];
static unsigned char row[7];

int main(void) {
    core_init(out);
    for (unsigned i = 0; i < PASSES; ++i) {
        if (i % 100 == 50 && core_active) {
            for (unsigned char k = 0; k < 60; ++k) {
                if (!lems[16u * k + 13]) {
                    core_give(k, ONLY_SKILL);
                    break;
                }
            }
        }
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
    }
    *(volatile unsigned char *)0xd020 = 5;
    for (;;) {}
}

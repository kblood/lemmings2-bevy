#include "core.h"
#include "reu.h"

static unsigned long out[2];
static unsigned char row[7];

#ifdef PLAN
static unsigned char plan[52];
#endif

int main(void) {
    core_init(out);
#ifdef PLAN
    reu_addr[0] = 0;
    reu_addr[1] = 0xf1;
    reu_addr[2] = 7;
    reu_c64 = (unsigned)plan;
    reu_len = 52;
    reu_cmd = 0x91;
    reu_transfer();
    unsigned char next = 0;
#endif
    for (unsigned i = 0; i < PASSES; ++i) {
#ifdef PLAN
        while (next < plan[0] && next < 12) {
            unsigned char *e = plan + 4 + next * 4;
            if ((e[0] | ((unsigned)e[1] << 8)) != i) break;
            core_plan(e[2], e[3]);
            ++next;
        }
#else
        if (i % 100 == 50 && core_active) {
            for (unsigned char k = 0; k < 60; ++k) {
                if (!lems[16u * k + 13]) {
                    core_give(k, ONLY_SKILL);
                    break;
                }
            }
        }
#endif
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

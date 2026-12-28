/* C64-siden af test/paritet.py: spiller en liste af tildelinger og skriver
 * hash, antal og mangler for hvert trin til REU'en.
 * REU: $5C000 u16 trin, u16 tildelinger, u16 dumptrin, u16 "faerdig";
 * $5D000 tildelinger {u16 trin, u8 lemming, u8 evne};
 * $60000 spor a 8 byte; $70000 lemmingposter i dumptrinnet og trinnet foer;
 * $80000 musen pr. trin a 8 byte {x, y, taster}; $90000 viftens styrke pr. trin. */
#include "core.h"
#include "reu.h"

static unsigned long out[2];
static unsigned char row[8];
static unsigned head[4];
static struct { unsigned pass; unsigned char lemming, skill; } give;
unsigned char g_minutes;

static void dma(unsigned char cmd, const void *c64, unsigned long at, unsigned len)
{
    reu_cmd = cmd;
    reu_c64 = (unsigned)c64;
    reu_addr[0] = (unsigned char)at;
    reu_addr[1] = (unsigned char)(at >> 8);
    reu_addr[2] = (unsigned char)(at >> 16);
    reu_len = len;
    reu_transfer();
}

int main(void)
{
    unsigned i, next = 0;
    dma(0x91, &g_minutes, 0x7f000ul, 1);
    core_init(out);
    core_set_minutes();
    hash_on = 1;
    dma(0x91, head, 0x5c000ul, sizeof head);
    for (i = 0; i < head[0]; ++i) {
        if (next < head[1]) {
            dma(0x91, &give, 0x5d000ul + (unsigned long)next * 4, 4);
            if (give.pass == i) {
                core_give(give.lemming, give.skill);
                ++next;
            }
        }
        dma(0x91, &kmouse_x, 0x80000ul + (unsigned long)i * 8, 2);
        dma(0x91, &kmouse_y, 0x80002ul + (unsigned long)i * 8, 2);
        dma(0x91, &kmouse_keys, 0x80004ul + (unsigned long)i * 8, 1);
        core_pass(out);
        dma(0x90, &fan, 0x90000ul + i, 1);
        {
            const unsigned long *s = core_status();
            for (unsigned char j = 0; j < 4; ++j) row[j] = ((const unsigned char *)s)[j];
            row[4] = core_active;
            row[5] = (unsigned char)s[1];
            row[6] = (unsigned char)s[2];
            row[7] = core_missing;
        }
        dma(0x90, row, 0x60000ul + (unsigned long)i * 8, sizeof row);
        if (i == head[2] || i + 1 == head[2])
            dma(0x90, lems, 0x70000ul + (i == head[2] ? 1600 : 0), 1600);
    }
    head[3] = 0x4b4f;
    dma(0x90, head, 0x5c000ul, sizeof head);
    *(volatile unsigned char *)0xd020 = 5;
    for (;;) {}
}

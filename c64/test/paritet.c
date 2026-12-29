/* C64-siden af test/paritet.py: spiller en liste af tildelinger og skriver
 * hash, antal og mangler for hvert trin til REU'en.
 * REU: $5C000 u16 trin, u16 tildelinger, u16 dumptrin, u16 "faerdig";
 * ($5C006 = 1 ind: ingen hash, saa cyklusserne er spillets);
 * $5D000 tildelinger {u16 trin, u8 lemming, u8 evne};
 * $94000 spor a 8 byte (oevebanerne har kode paa $60000); $70000 lemmingposter i dumptrinnet og trinnet foer;
 * $90000 viftens styrke pr. trin;
 * $D0000 lydene pr. trin a 16 byte {antal, op til 8 numre} (tribe.s: snd);
 * $C0000 cyklusser pr. trin (u32);
 * $A0000 musen og billedets sted pr. trin a 16 byte {x, y, taster, atombombe, vx, vy}. */
#include "core.h"
#include "reu.h"

static unsigned long out[2];
static unsigned char row[8];
static unsigned head[4];
static struct { unsigned pass; unsigned char lemming, skill; } give;
unsigned char g_minutes;
static unsigned char nuke;
extern unsigned char core_state[];
extern unsigned char snd_n;     /* og koen lige efter */

/* CIA2: timer B taeller underloeb af A: 32 bit cyklusser (ogsaa DMA'ens) */
static unsigned long cycles(void)
{
    volatile unsigned char *cia = (volatile unsigned char *)0xdd00;
    unsigned char hi;
    unsigned a, b;
    do {
        b = (unsigned)(cia[6] | cia[7] << 8);
        do {
            hi = cia[5];
            a = (unsigned)(cia[4] | hi << 8);
        } while (hi != cia[5]);
    } while (b != (unsigned)(cia[6] | cia[7] << 8));
    return ~((unsigned long)b << 16 | a);
}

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
    unsigned long at, spent;
    dma(0x91, &g_minutes, 0x7f000ul, 1);
    core_init(out);
    {
        volatile unsigned char *cia = (volatile unsigned char *)0xdd00;
        cia[4] = cia[5] = cia[6] = cia[7] = 0xff;
        cia[15] = 0x51;
        cia[14] = 0x11;
    }
    core_set_minutes();
    dma(0x91, &core_state[10], 0x7f052ul, 1);      /* antal lemminger */
    dma(0x91, head, 0x5c000ul, sizeof head);
    /* head[3] = 1: uden hash, som spillet (CYKLUS) */
    hash_on = head[3] != 1;
    for (i = 0; i < head[0]; ++i) {
        if (next < head[1]) {
            dma(0x91, &give, 0x5d000ul + (unsigned long)next * 4, 4);
            if (give.pass == i) {
                core_give(give.lemming, give.skill);
                ++next;
            }
        }
        at = 0xa0000ul + (unsigned long)i * 16;
        dma(0x91, &kmouse_x, at, 2);
        dma(0x91, &kmouse_y, at + 2, 2);
        dma(0x91, &kmouse_keys, at + 4, 1);
        dma(0x91, &nuke, at + 6, 1);
        if (nuke && !core_state[CORE_NUKE]) core_state[CORE_NUKE] = 1;
        dma(0x91, &kview_x, at + 8, 2);
        dma(0x91, &kview_y, at + 10, 2);
        spent = cycles();
        snd_n = 0;
        core_pass(out);
        spent = cycles() - spent;
        dma(0x90, &spent, 0xc0000ul + (unsigned long)i * 4, 4);
        dma(0x90, &fan, 0x90000ul + i, 1);
        dma(0x90, &snd_n, 0xd0000ul + (unsigned long)i * 16, 9);
        {
            const unsigned long *s = core_status();
            for (unsigned char j = 0; j < 4; ++j) row[j] = ((const unsigned char *)s)[j];
            row[4] = core_active;
            row[5] = (unsigned char)s[1];
            row[6] = (unsigned char)s[2];
            row[7] = core_missing;
        }
        dma(0x90, row, 0x94000ul + (unsigned long)i * 8, sizeof row);
        if (i == head[2] || i + 1 == head[2])
            dma(0x90, lems, 0x70000ul + (i == head[2] ? 1600 : 0), 1600);
    }
    head[3] = 0x4b4f;
    dma(0x90, head, 0x5c000ul, sizeof head);
    *(volatile unsigned char *)0xd020 = 5;
    *(volatile unsigned char *)0xd7ff = 0;  /* VICE's -debugcart: stop her */
    for (;;) {}
}

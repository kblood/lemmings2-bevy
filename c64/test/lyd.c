/* Spiller alle lydeffekterne efter hinanden, 16 pr. program, 110 billeder pr. styk (test/lyd.sh).
 * REU'en har build/music.bin paa $80000; irq.s og snd-koen er spillets egne. */
#include "snd.h"

#define P8(a) (*(volatile unsigned char *)(a))
void irq_install(void);
unsigned char g_minutes;

static void frame(void)
{
    while (P8(0xD012) != 200) snd_pump();
    while (P8(0xD012) == 200) ;
}

int main(void)
{
    unsigned char n, i;
    irq_install();
    for (i = 0; i < 100; ++i) frame();
    for (n = FIRST; n < FIRST + 16 && n < 64; ++n) {
        P8(0xD020) = n;
        snd(n);
        for (i = 0; i < 110; ++i) frame();
    }
    for (;;) ;
}

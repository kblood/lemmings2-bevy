/* Lydproeven (test/sfx.sh): irq.s alene, uden kerne og billede. De fire
   lydeffekter hver for sig, saa et stykke musik fra ringen med en effekt
   ovenpaa. Hovedloekken laver ingenting: alt skal ske i afbrydelsen. */
#include <stdint.h>
typedef uint8_t u8;
#define P8(a) (*(volatile u8 *)(a))
extern volatile u8 sfx, mhead, mtail;
extern u8 mring[1024];
void irq_install(void);

static void frames(u8 n)
{
    while (n--) {
        while (P8(0xD012) != 251) ;
        while (P8(0xD012) == 251) ;
    }
}

int main(void)
{
    /* stemme 1 og 3: hver sin tone; stemme 2 tavs */
    static const u8 row[16] = { 0x34, 0x12, 0x08, 0x21, 0x0F, 0, 0, 0, 0, 0, 0x78, 0x0E, 0x08, 0x11, 0x0F, 0 };
    u8 i;
    irq_install();
    frames(25);
    for (i = 1; i <= 4; ++i) {
        sfx = i;
        frames(50);
    }
    __asm__ volatile("sei");    /* ringen maa gerne ligge under I/O */
    P8(0x01) = 0x34;
    for (i = 0; i < 60; ++i) {
        u8 j;
        for (j = 0; j < 16; ++j) mring[(unsigned)i * 16 + j] = row[j];
    }
    P8(0x01) = 0x37;
    __asm__ volatile("cli");
    mhead = 60;
    frames(20);
    sfx = 1;
    frames(60);
    P8(0xD404) = 0;
    P8(0xD412) = 0;
    frames(25);
    P8(0xD020) = mtail == 60 ? 5 : 2;
    for (;;) ;
}

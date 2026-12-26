/* Scroll-mikrottest (PLAN-C64 runde 39): syntetisk terræn i REU'en, og et
 * vindue på 20 celler i bredden hentes pr. celler-scroll (16 px). Skal vise
 * at scroll-mekanismen i cellertrin virker, før den rigtige bane-tegning
 * kommer. Byg og kør ses i PLAN-C64.md. */

typedef unsigned char u8;
typedef unsigned short u16;
typedef unsigned long u32;

#define P8(a) (*(volatile u8 *)(a))
#define P16(a) (*(volatile u16 *)(a))

#define BITMAP_A 0xE000
#define BITMAP_B 0xA000
#define STASH 0x90 /* C64 -> REU */
#define FETCH 0x91 /* REU -> C64 */

#include "assets.h" /* C64_SCREEN og C64_THIRD fra gen.py */

#define COLW 82               /* celler i bredden (classic) */
#define ROWB (COLW * 4)       /* 2bpp: 1312 px / 4 = 328 byte pr. række */
#define FROWS 176             /* feltets højde i linjer */
#define WINB 40               /* 160 px / 4 = 40 byte pr. linje */

static u8 *buf = (u8 *)BITMAP_A;
static u8 back = 1;

static u8 reu_ok(void)
{
    static volatile u8 v;
    u8 bank;
    /* Naestaek den direkte laesning af $DF02: registeret er ikke
     * laesbar paevaerdigt; stash/fetch-rundturen noer alene. */
    for (bank = 0; bank <= 4; bank += 4) {
        v = bank + 0x11;
        P16(0xDF02) = (u16)&v; P16(0xDF04) = 0xFFF0; P8(0xDF06) = bank; P16(0xDF07) = 1; P8(0xDF0A) = 0; P8(0xDF01) = STASH;
    }
    for (bank = 0; bank <= 4; bank += 4) {
        v = 0;
        P16(0xDF02) = (u16)&v; P16(0xDF04) = 0xFFF0; P8(0xDF06) = bank; P16(0xDF07) = 1; P8(0xDF0A) = 0; P8(0xDF01) = FETCH;
        if (v != bank + 0x11) return 0;
    }
    return 1;
}

static void reu(u8 cmd, const u8 *c64, u32 addr, u16 len)
{
    P16(0xDF02) = (u16)c64;
    P16(0xDF04) = (u16)addr;
    P8(0xDF06) = (u8)(addr >> 16);
    P16(0xDF07) = len;
    P8(0xDF0A) = 0;
    __asm__ volatile("" ::: "memory");
    P8(0xDF01) = cmd;
    __asm__ volatile("" ::: "memory");
}

/* Terrænet i REU bank 0: bakke med højde pr. cellekolonne; jord = 01, himmel = 11.
 * Fire pixels pr. byte: bit-parret 01 markerer jord, 11 himmel. */
static void make_terrain(void)
{
    static u8 row[ROWB];
    int cy, y, px;
    P8(0xD020) = 4;              /* markoer: ind i make_terrain (runde 99) */
    for (cy = 0; cy < 24; ++cy) {
        P8(0xD020) = 6 + (cy & 1); /* paritetsmarkoer: 6 = lav cy, 7 = hoj */
        for (y = cy * 8; y < cy * 8 + 8; ++y) {
            for (px = 0; px < COLW * 16; ++px) {
                int slot = px / 4;
                int sh = 6 - (px % 4) * 2;
                if ((px % 4) == 0) row[slot] = 0;
                if (y >= (24 - (12 + ((px / 16) * 7) % 9)) * 8) {
                    row[slot] |= (u8)(1 << sh);      /* bit-par 01: jord */
                } else {
                    row[slot] |= (u8)(3 << sh);      /* bit-par 11: himmel */
                }
            }
            reu(STASH, row, (u32)y * ROWB, ROWB);
        }
    }
}

/* linje-y's offset i bitmappet: 40 byte pr. linje, 8 linjer pr. char-række */
static u16 lineofs(int y)
{
    return (u16)((y >> 3) * 320 + (y & 7));
}

/* Hent vinduet (10 celler = 160 px) fra REU til buf og flip VIC-bank. */
static void draw_window(u16 ox)
{
    int y;
    u32 src = (u32)ox * 4;   /* 16 px pr. celle = 4 byte i 2bpp */
    for (y = 0; y < FROWS; ++y) {
        reu(FETCH, buf + lineofs(y), src + (u32)y * ROWB, WINB);
    }
    P8(0xDD00) = (P8(0xDD00) & 0xFC) | (back ? 0x01 : 0x00);
    back ^= 1;
    buf = (u8 *)(back ? BITMAP_B : BITMAP_A);
}

static void video_init(void)
{
    int i;
    /* KERNAL fraaerkling saa $E000 bliver RAM, praecist som i main.c */
    P8(0x01) = 0x35;
    for (i = 0; i < 8000; ++i) { P8(BITMAP_A + i) = 0; P8(BITMAP_B + i) = 0; }
    for (i = 0; i < 1000; ++i) P8(0x0400 + i) = C64_SCREEN;   /* screen-RAM: jordfarven */
    for (i = 0; i < 1000; ++i) P8(0xD800 + i) = C64_THIRD;    /* farve-RAM: himmelen */
    P8(0xD011) = 0x3B; P8(0xD016) = 0x18; P8(0xD018) = 0x38;
    P8(0xDD00) = (P8(0xDD00) & 0xFC) | 0x00;
    back = 1;
    buf = (u8 *)BITMAP_A;
}

int main(void)
{
    int step;
    /* KERNAL fraaerkles underveis; uden sei/irq-vektor gaer IRQ ind i
     * RAM-groess - derfor afbrydes IRQ her (PLAN runde 79). */
    __asm__ volatile("sei");
    P8(0x01) = 0x35;
    P8(0xD011) = 0x3B; P8(0xD016) = 0x18; P8(0xD018) = 0x38;
    P8(0xD020) = 1;              /* stage 1: reaching main */
    if (!reu_ok()) {
        P8(0xD020) = 9;
        for (;;) ;
    }
    video_init();
    P8(0xD020) = 2;              /* stage 2: reu ok, video sat */
    make_terrain();
    P8(0xD020) = 5;              /* markoer: make_terrain færdig */
    P8(0xD020) = 3;              /* stage 3: terrain i REU */
    /* Skub terrænet gennem vinduet i cellertrin; ét cellerskridt pr.
       busy-loop der svarer til et par billeder. */
    for (step = 0;; ++step) {
        volatile int spin;
        for (spin = 0; spin < 3000; ++spin) ;
        draw_window((u16)(step % (COLW - 10 + 1)));
    }
}
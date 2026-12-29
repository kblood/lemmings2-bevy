/* Startstykket: det, der kun koerer ved programstart og ved banestart. Det hentes ind
   i bitmap A af start_in() (swap.S) og er vaek igen, naar foerste billede tegnes;
   derfor maa intet uden for det gemme en adresse herfra, og variablerne huskes ikke
   fra gang til gang. Kernens banestart (asm: .text.start.*) ligger samme sted.
   Oversaettes uden LTO. */
#include <string.h>
#include "front.h"
#include "load.h"
#include "intro/intro.h"
#include "core.h"
#include "view.h"
#include "fx.h"
#include "start.h"

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;

#define P8(a) (*(volatile u8 *)(a))
#define P16(a) (*(volatile u16 *)(a))
#define head view_head
#define camx view_cam_x
#define camy view_cam_y

extern volatile u8 cury;
extern volatile u16 curx;
void irq_install(void);
extern u8 core_state[];
extern unsigned char g_minutes;         /* core_set_minutes laeser den */
extern int view_cam_x, view_cam_y;
extern u8 gfx_brick, gfx_dirty, gfx_lem_screen, gfx_lem_colour;
extern u8 bob_shr[4][256], bob_shl[4][256], bob_keep[256], bob_rowlo[160], bob_rowhi[160];

static void fetch(u16 to, u32 from, u16 len)
{
    reu(FETCH, (const void *)to, from, len);
}

/* ---------- programstart ---------- */
/* CIA2: timer A taeller et skaermbillede i 1 MHz-cyklusser (ogsaa med turbo),
   timer B taeller billederne. */
static void frame_timer(u8 pal)
{
    u16 cycles = pal ? 19656 : 17095;
    P8(0xDD0E) = 0;
    P8(0xDD0F) = 0;
    P16(0xDD04) = cycles - 1;
    P16(0xDD06) = 0xFFFF;
    P8(0xDD0F) = 0x51;
    P8(0xDD0E) = 0x11;
}

uint8_t boot_first(void)
{
    u8 device = P8(0xBA);           /* drevet, prg'en kom fra */
    u8 pal = P8(0x02A6);            /* KERNAL: 0 = NTSC, 60 billeder i sekundet */
    u8 chosen[2];
    per_pass = pal ? 4 : 5;         /* 12,5 og 12 trin i sekundet */
    __asm__ volatile("sei");
    vic11 = P8(0xD011) & 0x7F;  /* bit 8 af raster-afbrydelsens linje */
    vic16 = P8(0xD016);
    P8(0x01) = 0x36;            /* BASIC vaek: startstykket ligger i bitmap A */
    P8(0xDD02) |= 3;
    view_off(vic11, vic16);
    P8(0xD011) = 0x0B;          /* sort skaerm mens der hentes */
    curx = 144;                 /* paa PLAY, og ved siden af forhaandsvisningens pile, */
    cury = 152;                 /* saa to tryk paa fire starter banen */
    irq_install();
    frame_timer(pal);
#ifdef AUTOTEST
    if (core_fast == 1) return 0;
#endif
    swap_front();
    loader_in();
    data_init(device);          /* mappen med datafiler (load.c) */
    /* startprogrammet kan skrive en valgt banes nummer i REU $7F053-54: saa
       aabnes den, og introen springes over */
    fetch((u16)chosen, 0x7f053ul, 2);
    if (chosen[0] == 0xB5) fetch((u16)&many, 0x7f052ul, 1);
    if (!front_init()) {
        const char *s =     /* PETSCII */
            "MANGLER DATAFILERNE (MAPPEN L2DATA).\rSE C64/LAGRING.MD.";
        view_off(vic11, vic16);
        for (; *s; ++s) {
            u8 c = (u8)*s;
            __asm__ volatile("jsr $ffd2" : "+a"(c) : : "x", "y", "c", "v");
        }
        for (;;) ;
    }
#ifndef AUTOTEST
    /* springes over med fire eller RETURN, ogsaa mens den hentes (intro/) */
    loader_in();
    if (chosen[0] != 0xB5 && load_intro(front_palettes())) return intro_in();
#endif
    return 0;
}

void boot_menu(void)
{
    u8 b[8];
    loader_in();
    load_group(G_MUSIC);        /* efter introen, som har sin egen lyd */
    fetch((u16)b, MUSIC, 8);
    if (!memcmp(b, "L2MU", 4)) memcpy(menu_tunes, b + 4, 4);
    front_open(-1);
    fetch((u16)b, 0x7f053ul, 2);
    if (b[0] == 0xB5 && b[1] < 120) front_open(b[1]);
}

/* ---------- banestart ---------- */
static void cursor_shapes(void)
{
    /* et kryds og en ramme; midten er punkt (11, 10) */
    static u8 shape[2][64];
    u8 i, j;
    memset(shape, 0, sizeof shape);
#define DOT(n, x, y) (shape[n][(y) * 3 + (x) / 8] |= (u8)(0x80 >> ((x) & 7)))
    for (i = 3; i <= 9; ++i)
        for (j = 0; j < 2; ++j) {
            DOT(0, (u8)(11 + j), (u8)(10 - i));
            DOT(0, (u8)(11 + j), (u8)(10 + i));
            DOT(0, (u8)(11 - i), (u8)(10 + j));
            DOT(0, (u8)(12 + i), (u8)(10 + j));
        }
    for (i = 0; i < 4; ++i) {
        DOT(1, (u8)(4 + i), 2);
        DOT(1, (u8)(18 - i), 2);
        DOT(1, (u8)(4 + i), 18);
        DOT(1, (u8)(18 - i), 18);
        DOT(1, 4, (u8)(2 + i));
        DOT(1, 18, (u8)(2 + i));
        DOT(1, 4, (u8)(18 - i));
        DOT(1, 18, (u8)(18 - i));
    }
    DOT(1, 11, 10);
#undef DOT
    for (i = 0; i < 2; ++i) memcpy((void *)cursor_at[i], shape, sizeof shape);
}

/* bob.s' tabeller */
static void tables(void)
{
    u16 b;
    u8 s, port;
    __asm__ volatile("sei");    /* tabellerne ligger i RAM under I/O */
    port = P8(0x01);
    P8(0x01) = 0x34;
    for (b = 0; b < 256; ++b) {
        u8 keep = 0, v = (u8)b;
        if (!(v & 0xc0)) keep |= 0xc0;
        if (!(v & 0x30)) keep |= 0x30;
        if (!(v & 0x0c)) keep |= 0x0c;
        if (!(v & 0x03)) keep |= 0x03;
        bob_keep[b] = keep;
        for (s = 0; s < 4; ++s) {
            bob_shr[s][b] = (u8)(v >> (s * 2));
            bob_shl[s][b] = s ? (u8)(v << (8 - s * 2)) : 0;
        }
    }
    for (s = 0; s < 160; ++s) {
        u16 at = (u16)(s >> 3) * 320 + (s & 7);
        bob_rowlo[s] = (u8)at;
        bob_rowhi[s] = (u8)(at >> 8);
    }
    P8(0x01) = port;
    __asm__ volatile("cli");
}

/* Spilskaermen, bortset fra foerste billede (view_first). 0 = ingen grafik. */
static u8 view_start(void)
{
    u8 i, start[4];
    fetch((u16)&head, R_HEADER, sizeof head);
    if (memcmp(head.magic, "L2GF", 4)) return 0;
    tables();
    gfx_brick = head.brick;
    gfx_lem_screen = (u8)(head.mc1 << 4 | head.colour);
    gfx_lem_colour = head.mc2;
    gfx_dirty = 0;
    fetch((u16)start, R_START, sizeof start);
    camx = start[0];
    camy = start[1];
    for (i = 0; i < 2; ++i) {
        fetch(bitmap_at[i] + VIEW_ROWS * 320, R_PANEL_BITMAP, 5 * 320);
        fetch(screen_at[i] + VIEW_ROWS * 40, R_PANEL_SCREEN, 5 * 40);
    }
    fetch(COLOUR + VIEW_ROWS * 40, R_PANEL_COLOUR, 5 * 40);
    for (i = 0; i < 8; ++i)
        if (head.counts[i]) view_number((u8)(i * 4 + 1), 21, head.counts[i], 2);
    cursor_shapes();
    P8(0xD027) = 1;
    /* rammen paa panelet: sprite 2 (stregerne) og 3, i dobbelt stoerrelse */
    P8(0xD029) = start[2];
    P8(0xD02A) = start[3];
    P8(0xD005) = 0; P8(0xD007) = 0;     /* skjult, til view_panel saetter den */
    for (i = 0; i < 2; ++i) {
        P8(screen_at[i] + 0x3fa) = 0xFD;
        P8(screen_at[i] + 0x3fb) = 0xFE;
    }
    P8(0xD017) = 0x0C; P8(0xD01D) = 0x0C; P8(0xD01B) = 0; P8(0xD01C) = 0;
    panel_mode = MODE_NORMAL;
    panel_slot = 0;
    P8(0xD020) = 0; P8(0xD021) = head.bg;
    fx_fresh = 1;
    return 1;
}

/* stammernes melodier: pladsernes REU-adresser / 256 (MUSIK.md) */
static const u16 tune_slot[TRIBES] = {
    0xB000, 0xB180, 0xB300, 0xB480, 0xB600,
    0xB800, 0xB980, 0xBB00, 0xBC80, 0xBE00,
    0x5000, 0x5180,
};

static void tribe_tune(u8 t)
{
    u8 b[8];
    tune_at = (u32)tune_slot[t] << 8;
    fetch((u16)b, tune_at, 8);
    tune_len = memcmp(b, "L2TU", 4) ? 0 : (u16)(b[4] | (u16)b[5] << 8);
    tune_at += 16;
}

uint8_t start_core(uint8_t level, uint8_t total)
{
    u8 b[2];
    unsigned long out[2];
    fetch((u16)b, 0x7f000ul, 1);
    g_minutes = b[0];
    core_active = 0;            /* panelet taeller de levende ud fra den */
    fetch((u16)b, 0x7f050ul, 2);
    gold_loss = (u16)(b[0] | (u16)b[1] << 8);
    core_init(out);
    if (core_missing == CORE_NO_OVERLAY) return 0;      /* stammens kode mangler */
    core_set_minutes();
    hash_on = 0;                /* hash bruges kun af paritetsproeverne */
    /* proever kan bede om flere end stammens 60 (hoejst 100); ellers giver
       kampagnen saa mange, som blev reddet paa banen foer */
    fetch((u16)b, 0x7f052ul, 1);
    if (b[0] && b[0] <= 100) core_state[10] = b[0];
#ifdef AUTOTEST
    if (core_fast == 1) return 1;
#endif
    if (!b[0]) core_state[10] = total;
    if (!view_start()) return 0;
    tribe_tune((u8)(level / 10));
    return 1;
}

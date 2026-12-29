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
extern u8 bob_gen;
void bob_init(void);                    /* asm/bob.s: koden, der tegner figurer */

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

/* Listerne i REU $600000-$9FFFFF (asm/bob.s), der er regnet om til en anden bane,
   gaelder ikke mere: bob_gen taeller op, og kun hver 255. gang slettes maerkerne, et for
   hver 256 byte (ogsaa ved den foerste bane, for REU'en kan indeholde hvad som helst). */
static void lists(void)
{
    static u8 zero;
    if (!++bob_gen) bob_gen = 1;
    if (bob_gen == 1) {
        u8 bank, page = 0;
        P16(0xDF02) = (u16)&zero;
        P8(0xDF04) = 0;
        P16(0xDF07) = 1;
        P8(0xDF0A) = 0;
        for (bank = 0x60; bank < 0xa0; ++bank)
            do {
                P8(0xDF05) = page;
                P8(0xDF06) = bank;
                P8(0xDF01) = 0xB0;      /* registrene bliver staaende */
            } while (++page);
    }
    bob_init();
}

/* Objekternes celler (common/anim.rs) samlet i striber, som asm/anim.s tegner: op
   til 13 celler ved siden af hinanden med samme slags og samme antal billeder. Stribens
   billeder ligger paa hver sin side fra dens foerste: 16 byte bitmap pr. celle fra 0 og
   2 byte skaerm pr. celle fra 208. R_STRIPS: "L2ST", antal; posterne fra +16 er cellens
   (soejle, raekke, art, antal billeder, -, -, billedord), men med tegn i bredden paa
   plads 4 og foerste side paa plads 8. Spriternes poster kopieres. */
#define R_CELLS 0x30c00ul
#define WIDE 13
#define PICTURE 0xc000              /* et billede ad gangen, i skaerm B, foer den bruges */
static u8 strip[10], strips_n;
static u16 strip_page, strip_list[WIDE];

static u16 cell_lists(u8 bank, u8 blobs)
{
    u8 f, k, n = strip[4] >> 1;
    u16 at;
    if (!n) return 0;
    strip[8] = (u8)strip_page;
    strip[9] = (u8)(strip_page >> 8);
    for (f = 0; f < strip[3]; ++f, ++strip_page) {
        for (k = 0; k < n; ++k) {
            fetch((u16)&at, (u32)bank << 16 | (u16)(strip_list[k] + f * 2), 2);
            fetch(PICTURE + k * 16, (u32)blobs << 16 | at, 16);
            fetch(PICTURE + 208 + k * 2, (u32)blobs << 16 | (u16)(at + 16), 2);
        }
        reu(STASH, (void *)PICTURE, (u32)strip_page << 8, 256);
    }
    return 1;
}

static void strip_out(void)
{
    reu(STASH, strip, R_STRIPS + 16 + (u16)strips_n * 10, 10);
    ++strips_n;
    strip[4] = 0;
}

static void strips(void)
{
    u8 cells[10], e[10], i;
    fetch((u16)cells, R_CELLS, 10);
    strip_page = (u16)(R_STRIPS >> 8) + 8;
    strips_n = 0;
    strip[4] = 0;
    if (!memcmp(cells, "L2AN", 4))
        for (i = 0; i < cells[4]; ++i) {
            u8 bob;
            fetch((u16)e, (u16)(cells[6] | (u16)cells[7] << 8) + (u32)((u16)cells[8] << 8) * 256 + (u16)i * 10, 10);
            bob = (u8)(e[1] == 0xff);
            if (strip[4] && (bob || strip[4] == WIDE * 2 || e[0] != (u8)(strip[0] + strip[4])
                             || memcmp(e + 1, strip + 1, 3) || (e[2] && memcmp(e + 6, strip + 6, 2)))) {
                cell_lists(cells[9], cells[5]);
                strip_out();
            }
            if (bob) {
                memcpy(strip, e, 10);
                strip_out();
            } else {
                if (!strip[4]) {
                    memcpy(strip, e, 10);
                    strip[4] = 0;
                }
                strip_list[strip[4] >> 1] = (u16)(e[8] | (u16)e[9] << 8);
                strip[4] += 2;
            }
        }
    if (cell_lists(cells[9], cells[5])) strip_out();
    memcpy(e, "L2ST", 4);
    e[4] = strips_n;
    reu(STASH, e, R_STRIPS, 5);
}

/* Spilskaermen, bortset fra foerste billede (view_first). 0 = ingen grafik. */
static u8 view_start(void)
{
    u8 i, start[4];
    fetch((u16)&head, R_HEADER, sizeof head);
    if (memcmp(head.magic, "L2GF", 4)) return 0;
    lists();
    strips();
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
        P8(screen_at[i] + 0x3fa) = (u8)((frame_shape[i] & 0x3fff) >> 6);
        P8(screen_at[i] + 0x3fb) = (u8)(((frame_shape[i] & 0x3fff) >> 6) + 1);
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

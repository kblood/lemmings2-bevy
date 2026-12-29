/* Startstykket: det, der kun koerer ved programstart og ved banestart. Det hentes ind
   i bitmap A af start_in() (swap.S) og er vaek igen, naar foerste billede tegnes;
   derfor maa intet uden for det gemme en adresse herfra, og variablerne huskes ikke
   fra gang til gang. Kernens banestart (asm: .text.start.*) ligger samme sted.
   Oversaettes uden LTO. */
#include <string.h>
#include "front.h"
#include "load.h"
#include "uci.h"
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

extern u8 kdev;                         /* kio.s */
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

/* ---------- hvor ligger filerne? ---------- */
/* strcpy, som svarer med laengden */
static u8 text(char *to, const char *from)
{
    u8 n = 0;
    while ((to[n] = from[n])) ++n;
    return n;
}

static const char *const places[] = {
    "/SD/lemmings2/",     "/SD/C64/lemmings2/",
    "/USB0L0/lemmings2/", "/USB0L0/C64/lemmings2/",
    "/USB0L1/lemmings2/", "/USB0L1/C64/lemmings2/",
    "/Usb0/lemmings2/",   "/Usb1/lemmings2/",
    "/Temp/",
};

static u8 find(const char *file)
{
    u8 i;
    for (i = 0; i < sizeof places / sizeof places[0]; ++i) {
        load_path_len = text(load_path, places[i]);
        text(load_path + load_path_len, file);
        if (!uci_open(load_path)) {
            uci_close();
            return 1;
        }
    }
    return 0;
}

/* pack.py skriver filens laengde i pakkens foerste bane og "L2OK" efter det hele: en
   kopi, der blev afbrudt, opdages her og ikke midt i spillet. 0 = ikke hel. */
static u8 pak_whole(void)
{
    static u32 end;
    u8 ok = 0;
    if (!uci_open(load_path)) {
        if (!uci_seek(0x7f000ul) && !uci_load_reu(SAVE_CHECK, 256)) {
            fetch((u16)&end, SAVE_CHECK + 0x58, 4);
            if (!end) ok = 1;           /* proevernes pakker */
            else if (!uci_seek(end) && !uci_load_reu(SAVE_CHECK, 256)) {
                fetch((u16)&end, SAVE_CHECK, 4);
                ok = !memcmp(&end, "L2OK", 4);
            }
        }
        uci_close();
    }
    return ok;
}

/* Finder datamappen. device = $BA ved start (drevet, prg'en kom fra). */
static void data_init(u8 device)
{
    kdev = device >= 8 ? device : 8;
    load_reset();
    if (!uci_present()) {
        load_by = BY_DRIVE;
        return;
    }
    /* Med Command Interface bruges KERNAL aldrig: paa C64 Ultimate er LOAD
       kun ca. 670 byte/s. Pakken foerst: den er langt hurtigere. */
    turbo(0);                   /* uci.c taeller sin ventetid ved 1 MHz */
    if (find("l2levels.pak")) load_by = BY_PAK;
    else if (find("l2data/20/100000")) load_by = BY_UCI;    /* musikkens foerste fil */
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
    /* startprogrammet kan skrive en valgt banes nummer i REU $7F053-54: saa
       aabnes den, og introen springes over */
    fetch((u16)chosen, 0x7f053ul, 2);
    if (chosen[0] == 0xB5) fetch((u16)&many, 0x7f052ul, 1);
    for (;;) {
        data_init(device);
        if ((load_by != BY_PAK || pak_whole()) && front_init()) break;
        load_failed(load_by == BY_PAK ? WHY_BROKEN : WHY_NODATA, 0);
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
/* Det, et spil aendrer i banens billede (plan 4, jordens animation, posterne, reb,
   draaber, objekterne, bitmap og farver), og hvor i REU'en kopien ligger; sider a
   256 byte. Den tages, foer banen spilles foerste gang, og laegges tilbage ved genstart.
   Bufferen er overlayets 1. del, som foerst hentes bagefter (core_init). */
#define BUFFER 0x9000u
static const struct { u16 level, copy; u8 pages; } parts[] = {
    { 0x01EC, 0x5C00, 0x7B },
    { 0x07B6, 0x5C7B, 0x1A },
    { 0x0540, 0x5C95, 0x08 },
    { 0x05A8, 0x5C9D, 0x04 },
    { 0x05B0, 0x5CA1, 0x0A },
    { 0x0400, 0x5D30, 0x9C },
    { 0x0320, 0x5F20, 0xA0 },
};

static void copy_level(u8 level)
{
    u8 i, back = load_kept == (u8)(level + 1);
    for (i = 0; i < sizeof parts / sizeof parts[0]; ++i) {
        u32 from = (u32)(back ? parts[i].copy : parts[i].level) << 8;
        u32 to = (u32)(back ? parts[i].level : parts[i].copy) << 8;
        u8 left = parts[i].pages;
        while (left) {
            u8 n = left > 16 ? 16 : left;
            u16 len = (u16)(n << 8);
            reu(FETCH, (const void *)BUFFER, from, len);
            reu(STASH, (const void *)BUFFER, to, len);
            from += len;
            to += len;
            left -= n;
        }
    }
    load_kept = (u8)(level + 1);
}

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
    u8 s, port, b = 0;
    __asm__ volatile("sei");    /* tabellerne ligger i RAM under I/O */
    port = P8(0x01);
    P8(0x01) = 0x34;
    /* skrevet ud, saa en genstart ikke venter paa variable skift */
    do {
        u8 v = b, keep = 0;
        if (!(v & 0xc0)) keep |= 0xc0;
        if (!(v & 0x30)) keep |= 0x30;
        if (!(v & 0x0c)) keep |= 0x0c;
        if (!(v & 0x03)) keep |= 0x03;
        bob_keep[b] = keep;
        bob_shr[0][b] = v;
        v >>= 2; bob_shr[1][b] = v;
        v >>= 2; bob_shr[2][b] = v;
        v >>= 2; bob_shr[3][b] = v;
        bob_shl[0][b] = 0;
        v = b;
        v <<= 2; bob_shl[3][b] = v;
        v <<= 2; bob_shl[2][b] = v;
        v <<= 2; bob_shl[1][b] = v;
    } while (++b);
    {
        u16 row = 0;
        for (s = 0; s < 160; ++s) {
            u16 at = row | (s & 7);
            bob_rowlo[s] = (u8)at;
            bob_rowhi[s] = (u8)(at >> 8);
            if ((s & 7) == 7) row += 320;
        }
    }
    P8(0x01) = port;
    __asm__ volatile("cli");
}

static int start_cell(int v, int half, u8 min, u8 max)
{
    v = v / 8 - half;
    return v < min ? min : v > max ? max : v;
}

/* Spilskaermen, bortset fra foerste billede (view_first). 0 = ingen grafik. */
static u8 view_start(void)
{
    u8 i, door[4];
    fetch((u16)&head, R_HEADER, sizeof head);
    if (memcmp(head.magic, "L2GF", 4)) return 0;
    tables();
    gfx_brick = head.brick;
    gfx_lem_screen = (u8)(head.mc1 << 4 | head.colour);
    gfx_lem_colour = head.mc2;
    gfx_dirty = 0;
    /* Start ved klappen. */
    fetch((u16)door, 0x41204ul, 4);
    camx = start_cell((int)(door[0] | (u16)door[1] << 8), VIEW_COLS / 2, head.xmin, head.xmax);
    camy = start_cell((int)(door[2] | (u16)door[3] << 8), VIEW_ROWS / 2, head.ymin, head.ymax);
    for (i = 0; i < 2; ++i) {
        fetch(bitmap_at[i] + VIEW_ROWS * 320, R_PANEL_BITMAP, 5 * 320);
        fetch(screen_at[i] + VIEW_ROWS * 40, R_PANEL_SCREEN, 5 * 40);
    }
    fetch(COLOUR + VIEW_ROWS * 40, R_PANEL_COLOUR, 5 * 40);
    for (i = 0; i < 8; ++i)
        if (head.skills[i]) view_number((u8)(i * 4 + 1), 21, head.counts[i], 2);
    cursor_shapes();
    P8(0xD027) = 1;
    P8(0xD017) = 0; P8(0xD01B) = 0; P8(0xD01C) = 0; P8(0xD01D) = 0;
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
#ifdef AUTOTEST
    if (core_fast != 1)         /* autoplay har kun 512 KB REU */
#endif
    copy_level(level);
    fetch((u16)b, 0x7f000ul, 1);
    g_minutes = b[0];
    fetch((u16)b, 0x7f050ul, 2);
    gold_loss = (u16)(b[0] | (u16)b[1] << 8);
    memset(lems, 0, 1600);      /* intet fra forrige gang i de ledige pladser */
    core_init(out);
    if (core_missing == CORE_NO_OVERLAY) return 0;      /* stammens kode hoerer til en anden prg */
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

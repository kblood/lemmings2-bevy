/* C64-siden af test/billede.py: spiller en bane trin for trin som paritet.c,
 * tegner de oenskede trin med spillets egen view.c og fx.c og gemmer skaermen.
 * REU (16 MB; banens billede med grafik ligger i bank 0-7):
 *   $100000 u16 trin, u16 tildelinger, u16 "faerdig"
 *   $110000 tildelinger {u16 trin, u8 lemming, u8 evne}
 *   $120000 pr. trin 16 byte {x, y, taster, atombombe, vx, vy, billede?, -}
 *   $200000 spor a 8 byte
 *   $600000 pr. billede tre skaerme a 8 KB (bitmap 6400, skaerm 800,
 *           farver 800): alt, uden effekter, uden effekter og figurer; efter
 *           den foerste figurernes hotspots (x, y) */
static void draw_effects(void);
#define fx_draw draw_effects
#include "../view.c"
#undef fx_draw
void fx_draw(void);
#include "start.h"
#include "../load.h"

/* det, start.c bruger af main.c ved banestart */
unsigned char g_minutes;
u8 vic11, vic16, per_pass, many, tune;
u16 gold_loss, tune_len, tune_pos;
u32 tune_at;
/* irq.s: her er ingen afbrydelse, saa skiftet er sket med det samme */
u8 load_kept, load_by = BY_REU;      /* figurlisterne i den bank, billede.py siger (start.c, lists) */
volatile u8 flip_to, flip_pic, view_pic, spr_x8;
void flip(void) { flip_to = 0; }
static u8 without;
static u16 out_slot;            /* 8 KB pr. skaerm: en overfoersel maa ikke krydse 512 KB */

static void draw_effects(void)
{
    if (!without) fx_draw();
}

static void give_back(u16 from, u32 to, u16 len, u8 ram)
{
    reu_cmd = 0x90;
    reu_c64 = from;
    reu_addr[0] = (u8)to;
    reu_addr[1] = (u8)(to >> 8);
    reu_addr[2] = (u8)(to >> 16);
    reu_len = len;
    if (ram) reu_transfer_ram();
    else reu_transfer();
}

void reu(u8 cmd, const void *c64, u32 addr, u16 len)
{
    if (cmd == FETCH) fetch((u16)c64, addr, len);
    else give_back((u16)c64, addr, len, 0);
}

static void keep_shot(void)
{
    u32 out_at = 0x600000ul + ((u32)out_slot++ << 13);
    give_back(bitmap_at[shown], out_at, 6400, 1);
    give_back(screen_at[shown], out_at + 6400, 800, 1);
    give_back(COLOUR, out_at + 7200, 800, 0);
}

static void hotspots(void)
{
    static u8 hot[192];
    u8 i;
    for (i = 0; i < 96 && i < core_state[8]; ++i) fetch((u16)&hot[i * 2], 0x5400aul + (u16)i * 16, 2);
    give_back((u16)hot, 0x600000ul + ((u32)out_slot << 13) + 8000, sizeof hot, 0);
}

int main(void)
{
    static u8 row[8];
    static u16 head_[3];
    static struct { u16 pass; u8 lemming, skill; } give;
    static struct { int x, y; u8 keys, spare, nuke, spare2; int vx, vy; u16 picture, more; } m;
    static unsigned long out[2];
    u16 i, next = 0;
    P8(0xdc0d) = 0x7f;          /* view_render slaar afbrydelser til, mens KERNAL er vaek */
    (void)P8(0xdc0d);
    start_in();
    if (!start_core(0, 60)) for (;;) {}
    view_first();
    fetch((u16)head_, 0x100000ul, sizeof head_);
    hash_on = 1;
    for (i = 0; i < head_[0]; ++i) {
        if (next < head_[1]) {
            fetch((u16)&give, 0x110000ul + (u32)next * 4, 4);
            if (give.pass == i) {
                core_give(give.lemming, give.skill);
                ++next;
            }
        }
        fetch((u16)&m, 0x120000ul + (u32)i * 16, 16);
        kmouse_x = (u16)m.x;
        kmouse_y = (u16)m.y;
        kmouse_keys = m.keys;
        kview_x = (u16)m.vx;
        kview_y = (u16)m.vy;
        if (m.nuke && !core_state[CORE_NUKE]) core_state[CORE_NUKE] = 1;
        core_pass(out);
        ++fx_clock;
        {
            const unsigned long *s = core_status();
            u8 j;
            for (j = 0; j < 4; ++j) row[j] = ((const u8 *)s)[j];
            row[4] = core_active;
            row[5] = (u8)s[1];
            row[6] = (u8)s[2];
            row[7] = core_missing;
        }
        give_back((u16)row, 0x200000ul + (u32)i * 8, 8, 0);
        if (m.picture) {
            u8 want, total = core_state[8];
            camx = (m.vx + 16) >> 3;
            camy = (m.vy + 16) >> 3;
            colour_stale = 1;
            view_render();
            hotspots();
            keep_shot();
            want = fx_want;
            without = 1;
            view_render();
            keep_shot();
            core_state[8] = 0;
            view_render();
            keep_shot();
            core_state[8] = total;
            without = 0;
            fx_want = want;
        }
    }
    head_[2] = 0x4b4f;
    give_back((u16)head_, 0x100000ul, sizeof head_, 0);
    P8(0xd020) = 5;
    P8(0xd7ff) = 0;             /* VICE's -debugcart: faerdig, luk */
    for (;;) {}
}

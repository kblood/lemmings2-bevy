/* Pc'ens valg af lemming (pick.h). For sig selv, saa test/klik.py kan proeve netop
   denne kode mod pc'en. */
#include <string.h>
#include "core.h"
#include "start.h"
#include "pick.h"

typedef uint8_t u8;
typedef uint16_t u16;

#define R_RANKS 0x300a0ul       /* pc'ens tabel $37dcc (c64-gfx.rs) */
#define R_STAT 0x5400cul        /* figurernes stat (tribe.inc X_STAT) */
#define ST_GIVE 18

extern u8 core_state[];
extern u8 fuses[];

/* asm/bob.s: den naeste figur i feltet near_x + 0-9, near_y + 0-11 */
extern u8 near_i;
extern const u8 *near_l;
extern u16 near_x, near_y;
u8 bob_near(void);

/* pr. rang: 1 + den sidste figur i listen */
static u8 hover[5];

/* Et gammelt billede byttes ind i lems, mens der ledes: stederne er saa dem, spilleren saa,
   og figurerne, som de er nu, laeses imens i REU'en. */
static void other(u8 pic, u8 count)
{
    if (pic != LIVE && count) reu(SWAP, lems, SEEN_AT(pic), (u16)count * 16);
}

u8 pick_find(u16 x, u16 y, u8 pic, u8 count)
{
    u8 any = 0;
    memset(hover, 0, sizeof hover);
    near_x = x - 4;
    near_y = y;
    near_l = lems - 16;
    near_i = 0xff;
    other(pic, count);
    while (bob_near()) {
        static u8 b, now[16];
        const u8 i = near_i, *l = near_l;
        if (i >= count) break;          /* sluppet ud siden */
        if (pic != LIVE) {
            reu(FETCH, now, SEEN_AT(pic) + (u16)i * 16, 16);
            l = now;
            if (l[13]) continue;
        }
        /* skjult: i en teleporter, eller spraengt */
        if (tribe) {
            reu(FETCH, &b, R_STAT + (u16)i * 16, 1);
            if (b & 4) continue;
        } else if (l[6] == 0x18 && l[8] >= 0x10) continue;
        reu(FETCH, &b, R_RANKS + l[6], 1);
        if (l[14]) ++b;
        if (b > 4) b = 4;
        hover[b] = any = (u8)(i + 1);
    }
    other(pic, count);
    return any;
}

/* pc assign (ogsaa main.c: demoen): PICK_GIVEN, PICK_STOP (tabellen siger nej; ok er, som den var) eller
   PICK_NONE (figuren sagde selv nej: ok er falsk) */
u8 pick_assign(u8 i, u8 skill)
{
    const u8 *l = lems + (u16)i * 16;
    u8 state = l[6], abil = l[14], fuse = fuses[i];
    memcpy(current, l, 16);
    if (!can_take(skill)) return PICK_STOP;
    core_give(i, skill);
    ent_ok = 1;
    core_give_now();
    core_state[ST_GIVE] = 0;
    /* Classic melder det ikke selv */
    if (!tribe && l[6] == state && l[14] == abil && fuses[i] == fuse) ent_ok = 0;
    return ent_ok ? PICK_GIVEN : PICK_NONE;
}

u8 pick_give(u8 skill, u8 left)
{
    u8 r;
    if (tribe && aim_lock) return PICK_STOP;
    for (r = 5; r--;) {
        u8 got;
        if (!hover[r]) continue;
        got = left ? pick_assign((u8)(hover[r] - 1), skill) : PICK_STOP;
        if (got == PICK_GIVEN) return got;
        if (got == PICK_STOP && ent_ok) return got;
    }
    return PICK_NONE;
}

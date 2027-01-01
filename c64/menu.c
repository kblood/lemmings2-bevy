/* Menustykket: main.c's del af menuerne. Ligger sammen med front.c i det omraade,
   kernen bruger under spillet (link.ld: .frontov); variablerne her og i front.c
   gemmes af swap_kernel() og er der igen efter swap_front(). Oversaettes uden LTO. */
#include <string.h>
#include "front.h"
#include "load.h"
#include "start.h"
#include "intro/intro.h"

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;

extern volatile u8 spr_on;

/* ---------- hentning, der skal lykkes ---------- */
/* Indlaeseren (load.c) laaner menuernes plads fra $5800, mens den henter, men laegger dem
   tilbage: det, der styrer den, kan derfor ligge her. loader_in() skal vaere kaldt. */
static u16 loaded_tunes;

/* Henter gruppen; fejler det, vises grunden, til det lykkes, eller der opgives (0).
   Er intet hentet endnu, bruges det, der laa i REU'en (proeverne, image.py). */
static u8 insist(u16 group, u8 back)
{
    for (;;) {
        u8 r = load_group(group);
        if (!r || (r == LOAD_MISSING && !load_seen)) return 1;
        if (!load_failed(load_why, back)) return 0;
    }
}

uint8_t load_level(uint8_t level)
{
    static u8 b[4];
    if (load_kept == (u8)(level + 1)) return 1;
    load_kept = 0;
    for (;;) {
        /* maerkerne vaek, saa den forrige bane ikke kan tages for den nye */
        memset(b, 0, 4);
        if (load_seen) {
            reu(STASH, b, 0x30000ul, 4);
            reu(STASH, b, 0x7f056ul, 2);
        }
        if (!insist(level, 1)) return 0;
        reu(FETCH, b, 0x30000ul, 4);
        if (!memcmp(b, "L2GF", 4)) {
            /* $7F053: startprogrammets bane; $7F056: pack.py's nummer */
            reu(FETCH, b, 0x7f053ul, 2);
            if (load_seen || b[0] != 0xB5 || b[1] == level) {
                reu(FETCH, b, 0x7f056ul, 2);
                if (b[0] != 0xB6 || b[1] == level) break;
            }
        }
        if (!load_failed(load_seen ? WHY_BROKEN : WHY_NODATA, 1)) return 0;
    }
    if (level < 120) {
        load_tune((u8)(level / 10));
        return 1;
    }
    {   /* oevebanerne har figurbillederne sammen: uden dem er figurerne kun stoej */
        static const u8 tribes[4] = { 10, 6, 4, 8 };
        static u8 sprites;
        load_tune(tribes[level - 120]);
        if (!sprites && !insist(G_OEVE, 1)) return 0;
        sprites = 1;
    }
    return 1;
}

void load_tune(uint8_t tribe)
{
    if (loaded_tunes & (u16)1 << tribe) return;
    if (load_group((u16)(G_TUNE + tribe)) == LOAD_OK || !load_seen) loaded_tunes |= (u16)1 << tribe;
}

void front_need(uint32_t addr, uint16_t len)
{
    u8 first, last;
    addr -= FRONT_DATA;
    first = (u8)(addr >> 15);
    last = (u8)((addr + len - 1) >> 15);
    for (; first <= last; ++first) {
        u8 bit = (u8)(1 << (first & 7));
        if (loaded_front[first >> 3] & bit) continue;
        insist((u16)(G_FRONT + first), 0);  /* uden den er der ingen menu */
        loaded_front[first >> 3] |= bit;
    }
}

uint8_t save_file(const void *from, uint16_t len)
{
    static u8 told;             /* den fejl, spilleren har valgt at gaa videre med */
    while (!write_save(from, len))
        if (told == load_why || !load_failed(load_why, 1)) {
            told = load_why;
            return 0;
        }
    told = 0;
    return 1;
}

/* hovedet: "L2IN", og byte 32 er gruppen (introen har 0) */
static u8 scene_there(u8 id)
{
    static u8 head[33];
    reu(FETCH, head, INTRO_REU, sizeof head);
    return (u8)(head[0] == 'L' && head[32] == id);
}

/* Mangler gruppen, er der bare ingen scene; er den beskadiget, kan der proeves igen. */
static u8 scene_part(u16 group)
{
    u8 r;
    while ((r = load_group(group)) == LOAD_FAILED)
        if (!load_failed(load_why, 1)) break;
    return (u8)!r;
}

uint8_t load_scene(uint16_t group, uint8_t own)
{
    static u8 none;
    if (scene_there((u8)group)) return 1;
    /* hovedet hentes sidst: bliver der afbrudt (ogsaa af en nulstilling), er der hverken en scene
       eller en intro */
    reu(STASH, &none, INTRO_REU, 1);
    if (group == G_SLUT) scene_part(G_ENDING);
    if (scene_part((u16)(group + 1 + own))) scene_part(group);
    return scene_there((u8)group);
}

/* ---------- menuerne ---------- */
static u8 shown;                /* menuerne er fremme */

static void menu_music(void)
{
    u8 t = front_silent | front_demos ? SILENT : TITLE;
    if (t != tune) music_start(t);
}

int menu_tick(uint16_t held, uint16_t pressed, uint8_t frames)
{
    int n;
    menu_music();
    if (!shown) {
        shown = 1;
        turbo(1);
        front_show();
    }
    n = front_tick(held, pressed, frames);
    if (n >= 0) shown = 0;
    return n;
}

uint8_t menu_load(uint8_t n)
{
    static u8 total;
    u8 level = n & (IS_DEMO - 1);
    loader_in();                /* den bruger menuernes plads som buffer */
    if (!load_level(level) || !front_colours(level)) {  /* banens egne farver, hvis maskinen kan */
        front_no_data();
        return 0;
    }
    total = n & IS_DEMO ? 60 : many;
    if (total) reu(STASH, &total, 0x7f052ul, 1);    /* banefilen har overskrevet det */
    if (level >= 120) front_practice();     /* de valgte evner */
    front_blank();              /* bitmap A bliver brugt til startstykket */
    return front_total(level);
}

void menu_no_level(void)
{
    loader_in();
    load_kept = 0;              /* den skal hentes igen, ikke bare laegges tilbage */
    load_failed(WHY_BUILD, 2);
    front_no_data();
}

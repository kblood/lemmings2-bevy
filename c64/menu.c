/* Menustykket: main.c's del af menuerne. Ligger sammen med front.c i det omraade,
   kernen bruger under spillet (link.ld: .frontov); variablerne her og i front.c
   gemmes af swap_kernel() og er der igen efter swap_front(). Oversaettes uden LTO. */
#include "front.h"
#include "load.h"
#include "start.h"

typedef uint8_t u8;
typedef uint16_t u16;

extern volatile u8 spr_on;

uint16_t menu_tunes[2];
static u8 shown;                /* menuerne er fremme */

static void menu_music(void)
{
    u8 t = front_ending ? ENDING : TITLE;
    if (t == tune) return;
    if (t == ENDING) {
        static u8 fetched;
        if (!fetched) {
            loader_in();
            fetched = (u8)(load_group(G_ENDING) != LOAD_FAILED);
        }
        tune_at = MUSIC + 0x20000ul;
    } else tune_at = MUSIC + 0x10ul;
    tune_len = menu_tunes[t - TITLE];
    music_start(t);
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

uint8_t menu_load(uint8_t level)
{
    loader_in();                /* den bruger menuernes plads som buffer */
    if (!load_level(level)) {
        front_no_data();
        return 0;
    }
    if (many) reu(STASH, &many, 0x7f052ul, 1);      /* banefilen har overskrevet det */
    front_colours(level);       /* banens egne farver, hvis maskinen kan */
    front_blank();              /* bitmap A bliver brugt til startstykket */
    return front_total(level);
}

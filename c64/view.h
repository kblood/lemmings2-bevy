#ifndef VIEW_H
#define VIEW_H

#include <stdint.h>

/* Panelets knapper, som pc'ens: otte evner og fire knapper yderst til hoejre. */
enum { HIT_NONE = -1, HIT_PAUSE = 8, HIT_NUKE, HIT_FAN, HIT_FAST };
/* Hvad der er valgt paa panelet (pc game.rs Mode): rammen staar der. Knappen er tallet + 7. */
enum { MODE_NORMAL, MODE_PAUSED, MODE_NUKE, MODE_FAN, MODE_FAST };
extern uint8_t panel_mode;
extern uint8_t panel_slot;      /* den valgte evnes plads, 0-7 */

/* c64-gfx.rs' hoved til banens spilskaerm */
struct view_head {
    char magic[4];
    uint8_t cols, rows, bg, brick, mc1, colour, mc2, pour;
    uint8_t skills[8], counts[8];
    uint8_t xmin, xmax, ymin, ymax;     /* scrollgraenser i celler */
};
extern struct view_head view_head;

#define COLOUR 0xD800u
#define VIEW_COLS 40
#define VIEW_ROWS 20
#define R_HEADER 0x30000ul
#define R_NAMES (R_HEADER + 32)     /* evnenavnene, 14 byte hver */
#define R_START 0x30090ul           /* udsnittets start (x, y), rammens farver (streger, bund) */
#define R_FRAMES 0x30140ul          /* rammen om en evne, og om en knap: hel, og tre saet streger */
#define R_PANEL_BITMAP 0x30400ul
#define R_PANEL_SCREEN 0x30a40ul
#define R_PANEL_COLOUR 0x30b08ul
#define R_BITMAP 0x32000ul
#define R_SCREEN 0x3a000ul
#define R_COLOUR 0x3b000ul
#define R_ANIMS 0x5c000ul
#define R_SPRITES 0x5c400ul
#define R_STRIPS 0x540000ul     /* objekternes striber: start.c, asm/anim.s */
/* skaerm A og B, og deres sigtekorn */
static const uint16_t bitmap_at[2] = { 0xA000u, 0xE000u };
static const uint16_t screen_at[2] = { 0x8C00u, 0xC000u };
static const uint16_t cursor_at[2] = { 0x8800u, 0xC400u };
/* rammens to sprites: efter bitmap A, og sidst i RAM under I/O (link.ld) */
static const uint16_t frame_shape[2] = { 0xBF40u, 0xDF80u };

/* Viser spilskaermen, som start.c har gjort klar. */
void view_first(void);
/* Et tal i panelet. */
void view_number(uint8_t col, uint8_t row, uint8_t n, uint8_t digits);
/* Flytter udsnittet (celler). 1, hvis det flyttede sig. */
uint8_t view_scroll(int8_t dx, int8_t dy);
/* Saa punktet paa banen kommer til at staa midt i billedet. */
uint8_t view_centre(uint16_t x, uint16_t y);
/* Tegner udsnit og lemminger i det skjulte billede og skifter til det. */
void view_render(void);
/* Har gravning eller byggeri aendret banen siden sidste billede? */
uint8_t view_dirty(void);
/* Navn, tal, ur og ramme, hvor de har aendret sig. ask: spoerg i navnets sted, om bomben
   eller om at begynde forfra (ASK_*), eller 0; ASK_DEMO: navnet og "DEMO". */
enum { ASK_NUKE = 1, ASK_AGAIN, ASK_DEMO };
void view_panel(uint8_t ask);
/* Et tryk paa panelet (HIT_* eller en evnes plads). 0 = det kan ikke vaelges, og alt er,
   som det var. */
uint8_t view_press(uint8_t button);
/* Billedet, der vises (0-15); irq.s gemmer det med hvert tryk. */
extern volatile uint8_t view_pic;
/* Sigtekornet (irq.s flytter det): over = det peger paa en lemming. */
void view_cursor(uint8_t over);
/* Lemmingerne, der var under skaermpunktet paa billedet pic (LIVE, pick.h: nu); 0 = ingen. */
uint8_t view_hover(uint16_t x, uint8_t y, uint8_t pic);
/* Et klik dér, hvor view_hover saa sidst: giver den valgte evne (pick.h: PICK_*). */
uint8_t view_click(void);
/* Panelets knap under skaermpunktet. */
int view_button(uint16_t x, uint8_t y);
uint8_t view_skill(uint8_t slot);
/* Saetter view_seen: billedets oeverste venstre hjoerne i banens punkter, og hvor mange
   figurer der da var sluppet ud. */
void view_origin(uint8_t pic);
struct view_seen {
    int x, y;
    uint8_t count;
};
extern struct view_seen view_seen;
#define view_ox view_seen.x
#define view_oy view_seen.y
/* Traekker en evne fra pladsens lager. 0 = der er ikke flere. */
uint8_t view_take(uint8_t slot);
void view_off(uint8_t d011, uint8_t d016);

#endif

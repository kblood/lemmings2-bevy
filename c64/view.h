#ifndef VIEW_H
#define VIEW_H

#include <stdint.h>

/* Panelets knapper, som pc'ens: otte evner og fire knapper yderst til hoejre. */
enum { HIT_NONE = -1, HIT_PAUSE = 8, HIT_NUKE, HIT_FAN, HIT_FAST };
/* Linjen over panelet viser tal eller et af disse ord. */
enum { SAY_NOTHING, SAY_PAUSE, SAY_NUKE, SAY_FAN };

/* c64-gfx.rs' hoved til banens spilskaerm */
struct view_head {
    char magic[4];
    uint8_t cols, rows, bg, brick, mc1, colour, mc2, spare;
    uint8_t skills[8], counts[8];
    uint8_t xmin, xmax, ymin, ymax;     /* scrollgraenser i celler */
};
extern struct view_head view_head;

#define COLOUR 0xD800u
#define VIEW_COLS 40
#define VIEW_ROWS 20
#define R_HEADER 0x30000ul
#define R_NAMES (R_HEADER + 32)     /* evnenavnene, 14 byte hver */
#define R_PANEL_BITMAP 0x30400ul
#define R_PANEL_SCREEN 0x30a40ul
#define R_PANEL_COLOUR 0x30b08ul
#define R_BITMAP 0x32000ul
#define R_SCREEN 0x3a000ul
#define R_COLOUR 0x3b000ul
#define R_ANIMS 0x5c000ul
#define R_SPRITES 0x5c400ul
#define R_STRIPS 0x540000ul     /* objekternes striber: start.c, common/anim.s */
/* skaerm A og B, og deres sigtekorn */
static const uint16_t bitmap_at[2] = { 0xA000u, 0xE000u };
static const uint16_t screen_at[2] = { 0x8C00u, 0xC000u };
static const uint16_t cursor_at[2] = { 0x8800u, 0xC400u };

/* Viser spilskaermen, som start.c har gjort klar. */
void view_first(void);
/* Et tal i panelet. */
void view_number(uint8_t col, uint8_t row, uint8_t n, uint8_t digits);
/* Flytter udsnittet (celler). 1, hvis det flyttede sig. */
uint8_t view_scroll(int8_t dx, int8_t dy);
/* Tegner udsnit og lemminger i det skjulte billede og skifter til det. */
void view_render(void);
/* Har gravning eller byggeri aendret banen siden sidste billede? */
uint8_t view_dirty(void);
void view_panel(uint8_t skill, uint8_t say);
/* Sigtekornet: (x, y) er skaermpunkter; over = det peger paa en lemming. */
void view_cursor(uint16_t x, uint8_t y, uint8_t over);
/* Lemmingen under skaermpunktet, helst en der kan faa evnen; -1 = ingen.
   *can saettes til, om den kan. */
int view_pick(uint16_t x, uint8_t y, uint8_t skill, uint8_t *can);
/* Panelets knap under skaermpunktet. */
int view_button(uint16_t x, uint8_t y);
uint8_t view_skill(uint8_t slot);
/* Skaermens oeverste venstre hjoerne i banens punkter. */
void view_origin(int *x, int *y);
/* Traekker en evne fra lageret. 0 = der er ikke flere. */
uint8_t view_take(uint8_t skill);
void view_off(uint8_t d011, uint8_t d016);

#endif

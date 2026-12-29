#ifndef VIEW_H
#define VIEW_H

#include <stdint.h>

/* Panelets knapper, som pc'ens: otte evner og fire knapper yderst til hoejre. */
enum { HIT_NONE = -1, HIT_PAUSE = 8, HIT_NUKE, HIT_FAN, HIT_FAST };
/* Linjen over panelet viser tal eller et af disse ord. */
enum { SAY_NOTHING, SAY_PAUSE, SAY_NUKE, SAY_FAN };

/* Henter banens spilskaerm og skifter til den. 0 = banefilen har ingen grafik. */
uint8_t view_start(void);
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
uint8_t view_take(uint8_t skill, int8_t n);  /* -1: brug en, 1: giv den tilbage */
void view_off(uint8_t d011, uint8_t d016);

#endif

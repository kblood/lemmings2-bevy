/* Introen: hvor den ligger, og hvordan PRG'en (load.c) kalder afspilleren (player.c). */
#ifndef L2INTRO_H
#define L2INTRO_H

#include <stdint.h>

/* REU: oeverste 4 MB, ledige paa baade Ultimate og i VICE-billedet (image.py) */
#define INTRO_REU 0xC00000ul
/* afspilleren: omraadet er stammernes overlay, som foerst hentes ved banestart */
#define INTRO_CODE 0x9000u      /* 4 KB */
#define INTRO_CODE_HIGH 0xC800u /* hoejst 1 KB */

/* Spiller introen, som load_intro() har lagt i REU'en; goer intet, hvis den ikke
   findes. own = 1: billedsaettet har egne farver (paletskift). */
void intro_run(uint8_t own);

#endif

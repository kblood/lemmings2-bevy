/* Introen: hvor den ligger, og hvordan PRG'en (load.c) kalder afspilleren (player.c). */
#ifndef L2INTRO_H
#define L2INTRO_H

#include <stdint.h>

/* REU: oeverste 4 MB, ledige paa baade Ultimate og i VICE-billedet (image.py) */
#define INTRO_REU 0xC00000ul
/* afspilleren: omraadet er stammernes overlay, som foerst hentes ved banestart */
#define INTRO_CODE 0x9000u      /* 4 KB */
#define INTRO_CODE_HIGH 0xC800u /* hoejst 1,5 KB */

/* slutningens og talismanens billedsaet ligger altid her (fra INTRO_REU) */
#define SCENE_SET 0x10000ul

/* Spiller introen, som load_intro() har lagt i REU'en; goer intet, hvis den ikke
   findes. own = 1: billedsaettet har egne farver (paletskift). Talismanen
   (award.c): bit 7 er de egne farver, resten stammen eller 12 = beskeden; den
   giver 0, eller hvis alle baner er klaret, 1 (beskeden) eller 2 (slutningen). */
uint8_t intro_run(uint8_t own);

#endif

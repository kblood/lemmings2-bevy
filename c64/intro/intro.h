/* Introen: hvor den ligger, og hvordan PRG'en (load.c) kalder afspilleren (player.c). */
#ifndef L2INTRO_H
#define L2INTRO_H

#include <stdint.h>

/* REU: oeverste 4 MB, ledige paa baade Ultimate og i VICE-billedet (image.py) */
#define INTRO_REU 0xC00000ul
/* afspilleren: omraadet er stammernes overlay, som foerst hentes ved banestart */
#define INTRO_CODE 0x9000u      /* 4 KB */
#define INTRO_CODE_HIGH 0xC800u /* hoejst $614 byte (player.ld) */

/* slutningens og talismanens billedsaet ligger altid her (fra INTRO_REU) */
#define SCENE_SET 0x10000ul

/* Laegger afspilleren, som load_intro() eller load_scene() har lagt i REU'en, paa plads.
   0 = der er ingen. Ligger i startstykket (../start.c). */
uint8_t intro_in(void);
/* Kalder den. own = 1: billedsaettet har egne farver (paletskift). Talismanen
   (award.c): bit 7 er de egne farver, resten stammen eller 12 = beskeden; den
   giver 0, eller hvis alle baner er klaret, 1 (beskeden) eller 2 (slutningen). */
#define intro_run(own) ((uint8_t (*)(uint8_t))INTRO_CODE)(own)

#endif

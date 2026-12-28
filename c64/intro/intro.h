/* Introen: hvor den ligger, og hvordan PRG'en (load.c) kalder afspilleren (player.c). */
#ifndef L2INTRO_H
#define L2INTRO_H

/* pack.py: intro.bin ligger 4 MB efter skaermbillederne (120 baner a 512 KB og 256 KB musik) */
#define INTRO_PAK 0x4040000ul
/* REU: oeverste 4 MB, ledige paa baade Ultimate og i VICE-billedet (image.py) */
#define INTRO_REU 0xC00000ul
/* afspilleren: omraadet er stammernes overlay, som foerst hentes ved banestart */
#define INTRO_CODE 0x9000u      /* 4 KB */
#define INTRO_CODE_HIGH 0xC800u /* hoejst 1 KB */

/* Henter og spiller introen; goer intet, hvis den ikke findes. `pak` er l2levels.pak (0 uden
   Command Interface). */
void intro_run(const char *pak);

#endif

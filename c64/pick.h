/* Hvem faar evnen? Pc'ens valg af lemming under musen (game.rs find_hover og
   click). Stederne er i banens punkter (pc Sim::mouse). */
#ifndef PICK_H
#define PICK_H
#include <stdint.h>

/* Lemmingerne under punktet; 0 = der er ingen. Pc'en goer det efter hvert trin,
   foer et klik behandles. pic er billedet, der blev vist, da der blev klikket (view.c
   gemmer figurernes steder og deres antal, count, paa de seneste 16), eller LIVE. */
#define LIVE 0xff
#define SEEN_AT(pic) (0x5a0000ul + ((uint16_t)(pic) << 11))
uint8_t pick_find(uint16_t x, uint16_t y, uint8_t pic, uint8_t count);

/* Et klik samme sted: giver evnen med det samme (kaldes mellem to trin, ikke inde i
   et) til den foerste af dem, pick_find fandt, der kan faa den. left = hvor mange der
   er tilbage; kalderen taeller ned ved PICK_GIVEN. */
enum {
    PICK_NONE,      /* ingen tog imod: klikket gaar videre til gynger og kanoner */
    PICK_STOP,      /* en figur stod i vejen: klikket er brugt */
    PICK_GIVEN
};
uint8_t pick_give(uint8_t skill, uint8_t left);
/* Giver figur i evnen, hvor den end er, efter de samme regler. Kalderen ser til, at der er flere. */
uint8_t pick_assign(uint8_t i, uint8_t skill);

#endif

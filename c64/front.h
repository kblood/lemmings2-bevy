/* Menuerne uden for banerne: hovedmenu, stammekort, forhaandsvisning og resultat,
   som pc'ens (crates/l2-app: front.rs, menus.rs, save.rs), og fremgangen. */
#ifndef FRONT_H
#define FRONT_H

#include <stdint.h>

/* joystick, mus og taster, som read_input() i main.c giver dem */
#define IN_UP     0x0001
#define IN_DOWN   0x0002
#define IN_LEFT   0x0004
#define IN_RIGHT  0x0008
#define IN_FIRE   0x0010
#define IN_PAUSE  0x0020
#define IN_AGAIN  0x0040
#define IN_MENU   0x0080
#define IN_FAN    0x0100         /* F: viften (kun i spillet) */

/* Saettes, naar kortet vises efter at alle 120 baner er vundet med guld: main.c
   spiller saa slutmelodien. Originalen starter her sin slutsekvens ($1721c),
   som hverken pc'en eller C64'en har. */
extern uint8_t front_ending;
/* 1 fra resultatet til hovedmenuen eller kortet: dér er der ingen musik (front.rs). */
extern uint8_t front_silent;

/* REU-kortet uden for banerne (de har 0-$7FFFF, musikken $80000; stammernes
   melodier $A00000-$BFFFFF, se main.c) */
#define FRONT_DATA  0x100000ul  /* build/front.bin (examples/c64-front.rs) */
#define FRONT_SAVE  0x5F0000ul  /* fremgangen; lemmings2.sav i datamappen */

/* Henter fremgangen og goer menuerne klar (datamappen er fundet, data_init).
   0 = der er ingen skaermbilleder. */
uint8_t front_init(void);
/* 1 = maskinen kan skifte de 16 farver (egne paletter). */
uint8_t front_palettes(void);
/* Banen er hentet (load_level): hent og saet dens egne farver, hvis maskinen kan
   skifte palet, ellers maskinens. Menuerne saetter deres, naar de kommer frem igen. 0 = banen gik
   tabt undervejs, og spilleren opgav at hente den igen. */
uint8_t front_colours(uint8_t level);
/* Viser hovedmenuen; level >= 0 aabner forhaandsvisningen af den bane, paa en oevebane
   (120-123) siden, hvor evnerne vaelges. */
void front_open(int level);
/* Skifter til resultatet af banen og husker det. */
void front_result(uint8_t level, uint8_t saved, uint8_t total, int gold_loss);
/* Tilbage fra spillet til det billede, der var sat: tegn det. */
void front_show(void);
/* Eet billede med input. Returnerer banen, der skal spilles (0-119, oevebanerne 120-123),
   eller -1. */
int front_tick(uint16_t held, uint16_t pressed, uint8_t frames);
/* Slukker skaermen; er der igen, naar naeste billede er tegnet. */
void front_blank(void);
/* Antal lemminger, banen starter med. */
uint8_t front_total(uint8_t level);
/* Oevebanen er hentet ind i REU'en: laeg de valgte evner i den. */
void front_practice(void);
/* Banen findes ikke: tilbage til forhaandsvisningen (fra en oevebane hovedmenuen). */
void front_no_data(void);

#endif

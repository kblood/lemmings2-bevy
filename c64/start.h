/* Startstykket (start.c) og menustykket (menu.c): kode, der ikke koerer under
   spillet, og det, den deler med main.c og view.c. Se STAMMER.md, "RAM". */
#ifndef L2START_H
#define L2START_H

#include <stdint.h>

/* swap.S */
void swap_front(void);          /* menuerne ind paa kernens plads (og deres variable) */
void swap_kernel(void);         /* menuernes variable gemmes, kernen ind */
void start_in(void);            /* startstykket ind i bitmap A: skaermen skal vaere sort */

/* ---------- start.c: ligger kun i RAM lige efter start_in() ---------- */
/* Fra programstart til introen. 1 = introens afspiller ligger klar paa $9000. */
uint8_t boot_first(void);
/* Efter introen: titelmelodien og hovedmenuen. */
void boot_menu(void);
/* Banen i REU'en goeres klar (kernen er skiftet ind): kernens tabeller, overlayet,
   panelet, melodien. total = lemminger, kampagnen giver. 0 = der mangler noget. */
uint8_t start_core(uint8_t level, uint8_t total);

/* ---------- besked.c: ligger i bitmap B efter message_in(), med $01 = $35 ---------- */
void message_in(void);          /* swap.S */
/* Fortaeller paa tekstskaermen, hvad der er galt (load.h: WHY_*), og hvad man kan goere;
   file er navnet paa filen. Skaermen skal vaere slukket og er det igen bagefter.
   Kaldes af load.c: load_failed. */
uint8_t message(uint8_t why, const char *file, uint8_t back);

/* ---------- menu.c: ligger der efter swap_front() ---------- */
/* Eet billede i menuerne. Banen, der skal spilles, eller -1. */
int menu_tick(uint16_t held, uint16_t pressed, uint8_t frames);
/* Henter banen til REU'en og slukker skaermen. Antal lemminger; 0 = ingen bane. Som demo
   (IS_DEMO + banen) altid 60. */
uint8_t menu_load(uint8_t level);
#define IS_DEMO 128
/* Banen passer ikke til programmet: beskeden, og forhaandsvisningen igen. */
void menu_no_level(void);

/* ---------- main.c ---------- */
#define TRIBES 12
#define TITLE TRIBES            /* melodierne: 0..11 er stammerne */
#define SILENT 255
extern uint8_t tune;            /* den, der spilles */
extern uint16_t tune_len;       /* billeder; 0 = stille */
void music_start(uint8_t t);    /* melodien skal vaere hentet (load.c); mangler den, er der stille */
extern uint8_t vic11, vic16;    /* $D011 og $D016 ved start */
extern uint8_t per_pass;        /* billeder pr. trin */
extern uint8_t many;            /* startprogrammets antal lemminger (REU $7F052) */
extern uint16_t gold_loss;
#define FETCH 0x91              /* REU -> C64 */
#define STASH 0x90
#define SWAP 0x92
void reu(uint8_t cmd, const void *c64, uint32_t addr, uint16_t len);

/* Demoen (main.c; planens form: demoplan.py) */
#define R_DEMO 0x7f100ul
extern struct demo_now {
    uint16_t end, pass;         /* trinnet, den slutter i, og trin regnet */
    struct { uint16_t pass; uint8_t lemming, slot; } row;       /* den naeste evne */
    uint8_t at, hold;           /* dens plads i planen; trin, hvor den forrige figur vises endnu */
} demo_now;

void turbo(uint8_t on);         /* fuld fart, hvor maskinen kan; ellers 1 MHz */

#endif

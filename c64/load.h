/* Faelles indlaeser til C64 Ultimate og VICE: datafilerne (pack.py) ligger i
   en mappe og pakkes ud i REU'en (unpack.s). Kun hentningen er forskellig:

   - med Command Interface: Software IEC (maal $05, LOAD_SU/LOAD_EX), DMA lige
     ind i C64'ens RAM, fra mappen l2data paa SD-kort eller USB-stik
   - uden: KERNAL fra det drev, programmet kom fra (kio.s); i VICE en mappe
     paa pc'en som drev 8

   Koden har sit eget omraade ($9000 og $C800, som overlayene og introen ogsaa
   bruger): kald loader_in(), foer noget herfra kaldes. En fil hentes ind i
   $5800-$87FF (menuerne), som gemmes og laegges tilbage, saa der kan hentes
   naar som helst uden for et banetrin. */
#ifndef L2LOAD_H
#define L2LOAD_H

#include <stdint.h>

/* grupperne (pack.py): 0-119 er banerne */
#define G_MUSIC 0x100           /* titelmelodien */
#define G_TUNE 0x101            /* + stammen */
#define G_ENDING 0x10d          /* slutmelodien: hentes foerst, naar den skal bruges */
#define G_FRONT 0x200           /* + 32 KB-stykket af front.bin */
#define INTRO_READY 0x49        /* REU $7F055: introen ligger der allerede */
#define G_INTRO 0x300           /* +1 faste farver, +2 egne */
#define G_SLUT 0x308            /* slutningen: +1 faste farver, +2 egne */
#define G_AWARD 0x310           /* talismanen og beskeden, ligesaa (intro/award.c) */

#define LOAD_OK 0
#define LOAD_MISSING 1          /* gruppen findes ikke (eller intet drev) */
#define LOAD_FAILED 2           /* afbrudt midt i gruppen */

/* swap.s: henter indlaeseren frem fra REU'en */
void loader_in(void);
extern uint8_t loaded_front[16];
/* Finder datamappen. device = $BA ved start (drevet, prg'en kom fra).
   0 = der er ingen mappe at hente fra. */
uint8_t data_init(uint8_t device);
/* Henter en gruppe ind i REU'en. */
uint8_t load_group(uint16_t group);
/* Henter banen. 0 = den er hverken paa drevet eller i REU'en. */
uint8_t load_level(uint8_t level);
/* Henter stammens melodi foerste gang. */
void load_tune(uint8_t tribe);
/* Henter de stykker af front.bin, omraadet rammer. */
void front_need(uint32_t addr, uint16_t len);
/* Henter introen; own = saettet med egne farver. 0 = ingen, eller der blev trykket. */
uint8_t load_intro(uint8_t own);
/* Slutningen eller talisman-scenen paa introens plads i REU'en. 0 = findes ikke. */
uint8_t load_scene(uint16_t group, uint8_t own);
/* Fremgangen: lemmings2.sav i datamappen. load_save giver 0, hvis den ikke
   findes; save_file 0, hvis den ikke blev skrevet. */
uint8_t load_save(void *to, uint16_t len);
uint8_t save_file(const void *from, uint16_t len);

#endif

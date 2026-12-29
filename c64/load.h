/* Faelles indlaeser til C64 Ultimate og VICE: datafilerne (pack.py) ligger i
   en mappe og pakkes ud i REU'en (unpack.s). Kun hentningen er forskellig:

   - med Command Interface: Software IEC (maal $05, LOAD_SU/LOAD_EX), DMA lige
     ind i C64'ens RAM, fra mappen l2data paa SD-kort eller USB-stik
   - uden: KERNAL fra det drev, programmet kom fra (kio.s); i VICE en mappe
     paa pc'en som drev 8
   - eller intet: et samlet REU-billede (c64/samlet), lagt ind af maskinens
     egen menu (MiSTer); banerne pakkes ud af REU'en selv (expand.s), og kun
     fremgangen gaar gennem KERNAL

   Koden har sit eget omraade ($9000 og $C480, som overlayene og introen ogsaa
   bruger): kald loader_in(), foer noget herfra kaldes. En fil hentes ind i
   $5800-$87FF (menuerne), som gemmes og laegges tilbage, saa der kan hentes
   naar som helst uden for et banetrin. */
#ifndef L2LOAD_H
#define L2LOAD_H

#include <stdint.h>

/* grupperne (pack.py): 0-119 er banerne, 120-123 oevebanerne */
#define G_MUSIC 0x100           /* titelmelodien */
#define G_TUNE 0x101            /* + stammen */
#define G_ENDING 0x10d          /* slutmelodien: hentes foerst, naar den skal bruges */
#define G_OEVE 0x10e            /* oevebanernes figurbilleder, faelles for de fire */
#define G_FRONT 0x200           /* + 32 KB-stykket af front.bin */
#define INTRO_READY 0x49        /* REU $7F055: introen ligger der allerede */
#define G_OWN 0x400             /* + banen: dens billede i egne farver, oven i det faste
                                   (kun i pakken) */
#define OWN_PALETTE 0x3bfc0ul   /* paletten, 48 byte, og "L2EF" */
#define G_INTRO 0x300           /* +1 faste farver, +2 egne */
#define G_SLUT 0x308            /* slutningen: +1 faste farver, +2 egne */
#define G_AWARD 0x310           /* talismanen og beskeden, ligesaa (intro/award.c) */

#define LOAD_OK 0
#define LOAD_MISSING 1          /* gruppen findes ikke (eller intet drev) */
#define LOAD_FAILED 2           /* afbrudt midt i gruppen, eller den er beskadiget */

/* hvor data kommer fra */
#define BY_NONE 0
#define BY_PAK 1                /* Command Interface, l2levels.pak */
#define BY_UCI 2                /* Command Interface, mappen (Software IEC) */
#define BY_DRIVE 3              /* KERNAL, mappen */
#define BY_REU 4                /* alt ligger i REU-billedet (samlet/); fremgangen gaar til drevet */
#define STORE 0x600000ul        /* det begynder med "L2PK" */
extern uint8_t load_by;
extern char load_path[56];      /* mappen, og fra load_path_len filen; ved drevet dets besked */
extern uint8_t load_path_len;

/* hvorfor det gik galt; besked.c har teksterne. 1-3 er kread()'s svar */
#define WHY_FILE 1              /* en fil mangler */
#define WHY_DRIVE 2             /* drevet svarer ikke */
#define WHY_BROKEN 3            /* fil eller pakke beskadiget, ikke hel eller for gammel */
#define WHY_PAK 4               /* l2levels.pak var der ved start, men er vaek */
#define WHY_SAVE 5              /* fremgangen blev ikke skrevet */
#define WHY_SAVE_DRIVE 6        /* og drevet svarer ikke */
#define WHY_BUILD 7             /* banens kode hoerer til en anden prg */
#define WHY_NODATA 8            /* ved start: ingen data nogen steder */
extern uint8_t load_why;
extern uint8_t load_seen;       /* noget er hentet: nu skal alt det andet ogsaa vaere der */

/* REU: det, beskeden daekker (bitmap B; besked.c: skaerm og farver), og fremgangen
   laest tilbage */
#define UNDER_MESSAGE 0x5CB000ul
#define UNDER_TEXT 0x5CC900ul
#define SAVE_CHECK 0x5CD100ul

/* swap.S: henter indlaeseren frem fra REU'en */
void loader_in(void);
extern uint8_t loaded_front[16];
/* Glemmer, hvad der er hentet, foer der (igen) ledes efter filerne (start.c: data_init). */
void load_reset(void);
/* Viser beskeden (WHY_*), venter paa et tryk og goer skaermen, som den var. back = 1: der kan
   ogsaa opgives, 2: kun det. 1 = proev igen. */
uint8_t load_failed(uint8_t why, uint8_t back);
/* Henter en gruppe ind i REU'en. */
uint8_t load_group(uint16_t group);
/* Henter introen; own = saettet med egne farver. 0 = ingen, eller der blev trykket. */
uint8_t load_intro(uint8_t own);
/* Fremgangen: lemmings2.sav i datamappen. load_save giver 0, hvis den ikke findes;
   write_save skriver den og laeser den igen: 0 = det gik ikke. */
uint8_t load_save(void *to, uint16_t len);
uint8_t write_save(const void *from, uint16_t len);

/* ---------- menu.c: hentning, der skal lykkes (kald loader_in() foerst) ---------- */
/* Henter banen, medmindre der er en kopi af den (load_kept): saa laegger start.c den paa
   plads. Fejler det, faar spilleren grunden at se og kan proeve igen. 0 = opgivet. */
uint8_t load_level(uint8_t level);
extern uint8_t load_kept;       /* 1 + banen, der er en kopi af i REU $5C0000-$5FBFFF, eller 0 */
/* Henter stammens melodi foerste gang. */
void load_tune(uint8_t tribe);
/* Henter de stykker af front.bin, omraadet rammer. */
void front_need(uint32_t addr, uint16_t len);
/* Slutningen eller talisman-scenen paa introens plads i REU'en; own = egne farver.
   0 = findes ikke, eller spilleren opgav. */
uint8_t load_scene(uint16_t group, uint8_t own);
/* Gemmer fremgangen. 1 = den staar i filen og er laest igen. 0 = den er kun i hukommelsen;
   spilleren har set hvorfor (load_why; samme grund kun een gang) og valgt at gaa videre. */
uint8_t save_file(const void *from, uint16_t len);

#endif

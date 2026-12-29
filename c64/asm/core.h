/* PLAN-C64 runde 66: C-graensefladen for den haandskrevne 6502
 * walk-core (Astra design-spec, milepael M1). C'et ejer hoejloekke,
 * input, VIC-II og lyd; kernen ejer kun reglerne. */
#ifndef L2CORE_H
#define L2CORE_H

/* Initialiser kerne-tilstand (zero-page, pegere, Mem-pek i REU).
 * out: modtages 2 u32: [0] = REU-offset for Mem-blokken, [1] = 0. */
void core_init(unsigned long *out);

/* Sæt banens minutmaerke (flest 5; bane 1 har 4). */
void core_set_minutes(void); /* laesser g_minutes, sat af C i main.c */

/* Koer eet logisk pass. out[0] = aendrede lemminger, out[1] = status. */
void core_pass(unsigned long *out);
/* Giv evnen efter næste bevægelse, før hash. */
void core_give(unsigned char lem_index, unsigned char skill);
/* Som core_give, men straks: kun mellem to trin (pick.c). */
void core_give_now(void);
void core_plan(unsigned char lem_index, unsigned char slot);
/* pc Sim::ok: 0, naar en figur afviste den sidste tilstand (pick.c). */
extern unsigned char ent_ok;

/* Statuspointer: [0] = hash, [1] = saved, [2] = over-flag. */
unsigned long *core_status(void);

extern unsigned char core_active;
/* Udloeser atombomben mellem to trin: ingen flere lukkes ud, og én lemming pr. omgang faar
   lunten, den foerste straks. Kald den kun, naar core_state[CORE_NUKE] er 0 (kernen taeller
   den op), og nogen er ude. */
void core_nuke(void);
#define CORE_NUKE 17
extern unsigned char core_fast; /* Skip hash work in headless autoplay. */
extern unsigned char hash_on; /* 1 = compute state hash (parity tests); 0 = skip. */

/* Foerste ting, stammen mangler: et tilstandsnummer eller 0xf0.. (tribe.inc);
   0 = intet. 0xf0 = intet (eller forkert) overlay til banens stamme. */
extern unsigned char core_missing;
#define CORE_NO_OVERLAY 0xf0

/* Musen for stammebaner: sted i banens punkter (pc: Sim::mouse) og taster
   (1 venstre knap holdes, 2 viften er valgt, 4 trykket ramte en figur).
   Saettes foer core_pass. */
extern unsigned kmouse_x, kmouse_y;
extern unsigned char kmouse_keys;
extern unsigned char ticks_left; /* trin tilbage af omgangen efter dette (hurtig fart) */
extern unsigned char fan;     /* viftens styrke, 0-8 */
extern unsigned kview_x, kview_y; /* billedets sted (pc: Sim::scroll) */
/* Sigtet (lib/aim): den figur, der sigter ($ff ingen): et klik skyder. Er
   aim_lock sat, giver et klik heller ingen evne (pc game.rs click). */
extern unsigned char aiming, aim_lock;

/* Banens stamme (0 = Classic). */
extern unsigned char tribe;
/* Kan figuren i current (kopi af en post i lems) faa evnen? Tabellen $b104. */
extern unsigned char current[16];
unsigned char can_take(unsigned char skill);

/* Lem-record: 100 poster (MAX_LEMS) a 16 byte: X(i16), Y(i16), dir, state, frame. */
#define CORE_LEMS 100
extern unsigned char lems[];
#endif
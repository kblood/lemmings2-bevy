/* Effekterne (fx.c, "Effekter" i STAMMER.md). Koden ligger i REU'en og hentes
   ind over kernen, mens billedet tegnes (swap.S: fx_draw). */
#ifndef FX_H
#define FX_H
#include <stdint.h>

/* Tegner effekterne i det skjulte billede (kaldes af view_render, efter banen
   og foer figurerne). */
void fx_draw(void);

/* Skrives uden for fx.c: */
extern uint8_t fx_fresh;    /* 1: ny bane, glem alt; FX_START: lav view.c's tabeller */
#define FX_START 2
extern uint8_t fx_live;     /* fx.c: noget varer ved og skal tegnes igen */
extern uint8_t fx_clock;    /* taelles for hvert trin */
extern uint16_t fx_shots;   /* lib/shot.s: skudposterne (0 = ingen) */
extern uint16_t fx_ropes;   /* lib/rope.s: r_used, r_n */
extern uint16_t fx_pour;    /* lib/pour.s: src_n */
/* fx_add (asm/tribe.s): haendelser, som fx.c henter */
enum { FX_EXPLODE, FX_SPLASH, FX_TILE /* x = objektet (fra OBJECTS) */ };
#define FX_QUEUE 4
extern uint8_t fx_count, fx_type[FX_QUEUE];
extern uint16_t fx_x[FX_QUEUE], fx_y[FX_QUEUE];
#endif

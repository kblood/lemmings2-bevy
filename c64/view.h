/* Spilskaermen: multicolour-bitmap i VIC-bank 3, hentet fra REU'en. */
#ifndef L2VIEW_H
#define L2VIEW_H

/* Hent banens billede, panel og tal. 0 = REU-billedet har ingen grafik. */
unsigned char view_start(void);
/* Ét skaermbillede: kamera, udsnit, lemminger og tallene i panelet. */
void view_frame(unsigned char selected_skill);
void view_pause(void);
/* Tilbage til tekstskaermen paa $0400. */
void view_off(unsigned char d011, unsigned char d016);
/* 1 = der er flere af evnen, og én er nu brugt. */
unsigned char view_take(unsigned char skill);

#endif

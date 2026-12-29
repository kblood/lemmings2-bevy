/* Lydeffekterne (tribe.s: koen; irq.s: afspilleren). Se MUSIK.md. */
#ifndef L2SND_H
#define L2SND_H

/* Lyd nr. n, som pc'ens Sim::sound. Kan kaldes alle steder; hoeres ved naeste snd_pump. */
void snd(unsigned char n);
#define SND_PANEL 5
#define SND_CHEAT 12
#define SND_MENU 0x34
#define SND_MEDAL 0x36          /* bronze; soelv og guld er de to naeste */

/* Hovedloekken (music_fill): starter det nyeste i koen og henter det fra REU'en. */
void snd_pump(void);
/* N og L: musik og effekter fra og til. Kaldes, foer ktap toemmes. */
void snd_keys(void);
extern volatile unsigned char music_off, snd_off;

/* Trin siden banens start, bliver staaende paa 46; ved 45 begynder musikken. */
extern unsigned char snd_frame;

#endif

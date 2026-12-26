/* Lydtest (PLAN-C64 kriterie 68): kører music() og fire lydeffekter
   raskt, så VICE-WAV-optagelsen (-soundrecdev wav) kan vise signal.
   Ingen char_view/core_pass: ren lydslider. */
typedef unsigned char u8;
extern volatile u8 sfx;
extern void music(void);

void main(void)
{
    volatile unsigned char *sp;
    volatile unsigned char *cp;
    unsigned int i;
    sp = (volatile unsigned char *)0x0400;
    cp = (volatile unsigned char *)0xD800;
    for (i = 0; i < 1000; ++i) {
        sp[i & 39] = 0x41 + (i & 15);
        cp[i & 39] = 6;
    }
    for (i = 0; i < 320; ++i) {
        if ((i % 80) == 0) sfx = (u8)(1 + i / 80);
        music();
    }
    for (;;) { }
}

/* Minimalt VIC-test: bitmap i $8000 med kaendeligt moenster.
   Koeres med -DVIC11=.. -DVIC16=.. for at probe video-mode. */
#ifndef VIC11
#define VIC11 0x1B
#endif
#ifndef VIC16
#define VIC16 0x1B
#endif

void main(void)
{
    volatile unsigned char *p;
    unsigned int i;
    __asm__ volatile("sei");
    p = (volatile unsigned char *)0x0001; *p = 0x35;      /* I/O, HIRAM */
    p = (volatile unsigned char *)0xD011; *p = VIC11;
    p = (volatile unsigned char *)0xD016; *p = VIC16;
    p = (volatile unsigned char *)0xD018; *p = 0x38;
    p = (volatile unsigned char *)0xD020; *p = 2;         /* roed ramme */
    p = (volatile unsigned char *)0xD021; *p = 0;
    p = (volatile unsigned char *)0xD025; *p = 3;
    p = (volatile unsigned char *)0xD026; *p = 6;
    p = (volatile unsigned char *)0xD027; *p = 1;
    for (i = 0; i < 8000; ++i)
        *(volatile unsigned char *)(0x8000 + i) = (unsigned char)i;
    for (;;) { }
}
/* Hello-verden for VICE-skaermen: ingen VIC-registerwrites, kun
   skaerm-RAM og kolor. Bruges til at verificere at run.sh-snapshot
   overhovedet kan vise vor tegning (runde 230). */
void main(void)
{
    volatile unsigned char *s;
    volatile unsigned char *c;
    unsigned int i;
    const char msg[] = "HELLO C64";
#ifdef SEI_TEST
    __asm__ volatile("sei");
    *(volatile unsigned char *)0x0001 = 0x30;
#endif
    for (i = 0; i < 1000; ++i)
        *(volatile unsigned char *)0x0400 = 0x20;   /* blanks */
    for (i = 0; i < 1000; ++i)
        *(volatile unsigned char *)0xD800 = 14;    /* lys blaa kolor */
    s = (volatile unsigned char *)0x0400 + 12 * 40 + 14;
    c = (volatile unsigned char *)0xD800 + 12 * 40 + 14;
    for (i = 0; msg[i]; ++i) {
        s[i] = (unsigned char)msg[i];
        c[i] = 6;
    }
    for (;;) { }
}
/* Prober tastaturmatricen med ventetid: dumper alle 8 raekkers
   kolonnelæsninger til $C002-$C009. */
int main(void) {
    volatile unsigned char *dc00 = (volatile unsigned char *)0xdc00;
    volatile unsigned char *dc01 = (volatile unsigned char *)0xdc01;
    volatile unsigned char *dc02 = (volatile unsigned char *)0xdc02;
    volatile unsigned char *dc03 = (volatile unsigned char *)0xdc03;
    volatile unsigned char *ram = (volatile unsigned char *)0xc000;
    unsigned char r;
    *dc02 = 0x00; /* kolonner = inputs */
    *dc03 = 0xff; /* raekker = outputs */
    ram[0] = 'K'; ram[1] = 'P';
    for (;;) {
        for (r = 0; r < 8; ++r) {
            unsigned char c;
            unsigned int spin;
            *dc01 = (unsigned char)(255 - (1 << r));
            for (spin = 0; spin < 100; ++spin) { volatile unsigned char v = (unsigned char)spin; (void)v; }
            *dc00 = 0xff;
            c = (unsigned char)(~(*dc00) & 0xff);
            ram[2 + r] = c;
        }
        *dc01 = 0xff;
    }
}

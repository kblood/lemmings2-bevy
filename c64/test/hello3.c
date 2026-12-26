/* Minimal test: laes VIC-registre + skraem-RAM og spejl til REU.
   Bygges med reu.s og link.ld (main2-opskriften). */
typedef unsigned char u8;
extern unsigned char reu_cmd;
extern unsigned short reu_c64;
extern unsigned short reu_addr[3];
extern unsigned short reu_len;
extern void reu_transfer(void);
extern void irq_install(void);
extern unsigned char frames;
static unsigned char mir[8];

void main(void)
{
    mir[0] = *(volatile u8 *)0xD018;
    mir[1] = *(volatile u8 *)0xD011;
    mir[2] = *(volatile u8 *)0xD016;
    mir[3] = *(volatile u8 *)0x0001;
    mir[4] = *(volatile u8 *)0x0418;
    mir[5] = *(volatile u8 *)0x0411;
    mir[6] = *(volatile u8 *)0xD012;
    mir[7] = *(volatile u8 *)0xDC01;
    {
        volatile unsigned char *sp = (volatile unsigned char *)0x0400;
        volatile unsigned char *cp = (volatile unsigned char *)0xD800;
        int q;
        for (q = 0; q < 8; ++q) { sp[q] = (unsigned char)(0x41 + mir[q]); cp[q] = 6; }
    }
    irq_install();
    for (;;) {
        mir[0] = frames;
        reu_cmd = 0x90;
        reu_c64 = (unsigned short)(unsigned)mir;
        reu_addr[0] = 0x00; reu_addr[1] = 0xE0; reu_addr[2] = 0x07;
        reu_len = 8;
        reu_transfer();
    }
}

/* Efterligning af C64 Ultimates Command Interface til VICE (test/egne.py), i stedet
   for uci.c: DOS-maalet med een fil, l2levels.pak, og palet-kommandoerne. Op til
   fire stykker af filen ligger i REU'en, og en tabel siger hvor; uden for dem laeses intet, som
   efter filens slutning. Paletten skrives til REU'en, saa proeven kan se den.
   Alle pladser er hele sider (256 byte), saa koden kan vaere i script-udgaven. */
#include "../uci.h"
#include "../asm/reu.h"

typedef unsigned char u8;
typedef unsigned int u16;

/* REU, side / 256 */
#define TABLE 0x5B80            /* 4 x {foerste side i filen (u24), antal sider (u16), side i REU'en (u16), 0} */
#define PALETTE 0x5B90          /* maskinens palet nu; +48: antal skift */
#define LOG 0x5B91              /* de satte paletter, en side hver */
#define BUFFER 0x0700u          /* udpakkerens side (unpack.s), som pakken ikke bruger */

static u16 from, left;

static void dma(u8 cmd, u16 c64, u16 page, u8 at, u16 len)
{
    reu_cmd = cmd;
    reu_c64 = c64;
    reu_addr[0] = at;
    reu_addr[1] = (u8)page;
    reu_addr[2] = (u8)(page >> 8);
    reu_len = len;
    reu_transfer();
}

unsigned char uci_present(void) { return 1; }

unsigned char uci_command(const unsigned char *cmd, unsigned char len, unsigned char *reply, unsigned char max)
{
    static u8 n;
    (void)len; (void)max;
    if (cmd[1] == 0x51) dma(0x91, (u16)reply, PALETTE, 0, 48);
    else if (cmd[1] == 0x52) {
        dma(0x90, (u16)cmd + 2, PALETTE, 0, 48);
        dma(0x90, (u16)cmd + 2, LOG + n, 0, 48);
        ++n;
        dma(0x90, (u16)&n, PALETTE, 48, 1);
    }
    return 0;
}

unsigned char uci_raw(const unsigned char *cmd, unsigned char len, const char *name)
{
    (void)cmd; (void)len; (void)name;
    return 1;
}

/* kun /USB0L0/lemmings2/l2levels.pak */
unsigned char uci_open(const char *path)
{
    return path[1] == 'U' && path[18] == 'l' && path[19] == '2' && path[20] == 'l' ? 0 : 82;
}

unsigned char uci_seek(unsigned long to)
{
    static u8 part[32];
    u8 i;
    dma(0x91, (u16)part, TABLE, 0, 32);
    left = 0;
    for (i = 0; i < 32; i += 8) {
        /* stykkerne er hoejst 512 KB, saa forskellen kan vaere i 16 bit */
        u16 d = (u16)(to >> 8) - *(u16 *)(part + i);
        if (*(u16 *)(part + i + 3) && (u8)(to >> 24) == part[i + 2] && d < *(u16 *)(part + i + 3)) {
            from = *(u16 *)(part + i + 5) + d;
            left = *(u16 *)(part + i + 3) - d;
        }
    }
    return 0;
}

unsigned char uci_load_reu(unsigned long reu, unsigned long len)
{
    u16 to = (u16)(reu >> 8), n = (u16)(len >> 8);
    for (; n && left; --n, --left, ++from, ++to) {
        dma(0x91, BUFFER, from, 0, 256);
        dma(0x90, BUFFER, to, 0, 256);
    }
    return 0;
}

unsigned char uci_create(const char *path) { (void)path; return 82; }
unsigned char uci_save_reu(unsigned long reu, unsigned long len) { (void)reu; (void)len; return 82; }
void uci_close(void) {}

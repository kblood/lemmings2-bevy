/* Et falsk svar fra C64 Ultimates Command Interface til VICE (test/robust.py), i stedet
   for uci.c: UCI=test/uci-falsk.c sh build.sh uci. DOS-maalet har pakken og
   /USB0L0/lemmings2/lemmings2.sav, som ligger i REU'en (introens plads); Software
   IEC-maalet henter og gemmer paa drev 8. Hvad der gaar galt, staar i uci_how. */
#include "../uci.h"
#include "../asm/reu.h"

typedef unsigned char u8;
typedef unsigned int u16;

#define OFF 1           /* Command Interface er slukket */
#define NO_PAK 2        /* pakken findes ikke */
#define NO_FOLDER 4     /* datamappen findes ikke */
#define SHORT 8         /* pakken slutter foer sin sidste side */
#define NO_CREATE 16    /* filen kan ikke aabnes til skrivning */
#define FULL 32         /* skrivningen svarer OK, men der kom kun 100 byte */

/* REU, side a 256 byte */
#define HOW 0xD800u     /* uci_how ved start; +2: gemt laengde */
#define SAVED 0xD700u

volatile u8 uci_how, uci_started;
static u8 sub[2], kind;
static u16 page;
static u8 high, buffer[512];

extern const char *kname;
extern u8 klen, kpages;
extern u16 kbuf, kend;
u8 kread(void);
u8 ksave(void);

/* stykkerne af pakken: sted (sider, og over 16 MB), antal sider, og hvor de ligger i REU'en */
static const struct { u8 high; u16 pak, pages, reu; } part[] = {
    { 0, 10 * 0x800, 0x800, 0xC000 },       /* bane 11 */
    { 0, 11 * 0x800, 0x800, 0xC800 },       /* bane 12 */
    { 0, 0, 0x800, 0xC000 },                /* bane 1: laengden staar ens i dem alle */
    { 3, 0xC000, 0x400, 0xD000 },           /* titel- og slutmelodien */
    { 3, 0xC400, 0x80, 0xD900 },            /* front.bin: foerste stykke */
    { 3, 0xC480, 0x3680, 0x1080 },          /* resten ligger der allerede */
    { 4, 0x86E0, 0x290, 0xD400 },           /* anden stammes melodi */
    { 4, 0xF000, 1, 0xD6A0 },               /* slutningen ("L2OK") */
};

static void dma(u8 cmd, void *c64, u16 at, u8 low, u16 len)
{
    reu_cmd = cmd;
    reu_c64 = (u16)c64;
    reu_addr[0] = low;
    reu_addr[1] = (u8)at;
    reu_addr[2] = (u8)(at >> 8);
    reu_len = len;
    reu_transfer();
}

unsigned char uci_present(void)
{
    if (!uci_started) {
        uci_started = 1;
        dma(0x91, (void *)&uci_how, HOW, 0, 1);
    }
    return !(uci_how & OFF);
}

unsigned char uci_command(const unsigned char *cmd, unsigned char len, unsigned char *reply, unsigned char max)
{
    (void)cmd; (void)len; (void)reply; (void)max;
    return 1;                               /* ingen paletskift */
}

unsigned char uci_raw(const unsigned char *cmd, unsigned char len, const char *name)
{
    static char file[20];
    u8 i = 0, n = 0;
    (void)len;
    if (cmd[1] == 0x20) {                   /* partitionen flyttes */
        while (name[i]) ++i;
        kind = name[i - 3] == '/';
        sub[0] = name[i - 2];
        sub[1] = name[i - 1];
        return 0;
    }
    if (cmd[1] == 0x11) return 0;
    if (cmd[1] == 0x12) {
        file[n++] = '@';
        file[n++] = '0';
        file[n++] = ':';
        name += 5;
    } else {
        name += 4;
        if (kind) {
            file[n++] = sub[0];
            file[n++] = sub[1];
            file[n++] = '/';
        }
    }
    while (*name) file[n++] = *name++;
    kname = file;
    klen = n;
    kbuf = *(const u16 *)(cmd + 4);
    if (cmd[1] == 0x12) {
        kend = *(const u16 *)(cmd + 6);
        ksave();
        return 0;                           /* svaret siger ikke, om det lykkedes */
    }
    kpages = 48;
    return kread();
}

/* 1 = pakken, 2 = fremgangen */
static u8 file_kind(const char *path)
{
    u8 i = 0;
    if (path[1] != 'U' || path[6] != '0' || path[8] != 'l') return 0;
    while (path[i]) ++i;
    if (path[i - 1] == 'k') return uci_how & NO_PAK ? 0 : 1;
    if (path[i - 1] == 'v') return 2;
    return uci_how & NO_FOLDER ? 0 : 3;     /* datamappens foerste fil */
}

unsigned char uci_open(const char *path)
{
    static u16 len;
    kind = file_kind(path);
    page = high = 0;
    if (kind == 2) {
        dma(0x91, &len, HOW, 2, 2);
        if (!len) return 82;
    }
    return kind ? 0 : 82;
}

unsigned char uci_seek(unsigned long pos)
{
    page = (u16)(pos >> 8);
    high = (u8)(pos >> 24);
    return 0;
}

unsigned char uci_load_reu(unsigned long reu, unsigned long len)
{
    u16 to = (u16)(reu >> 8), n = (u16)(len >> 8), d;
    u8 i;
    if (kind == 2) {                        /* saa meget, som der staar i filen */
        dma(0x91, &d, HOW, 2, 2);
        dma(0x91, buffer, SAVED, 0, 512);
        dma(0x90, buffer, to, 0, d);
        return 0;
    }
    for (i = 0; i < sizeof part / sizeof part[0]; ++i)
        if (high == part[i].high && (u16)(page - part[i].pak) < part[i].pages) break;
    if (i == sizeof part / sizeof part[0] || (i == 7 && uci_how & SHORT)) return 0;
    d = part[i].reu + (page - part[i].pak);
    if (d != to)
        for (; n; --n, ++d, ++to) {
            dma(0x91, buffer, d, 0, 256);
            dma(0x90, buffer, to, 0, 256);
        }
    return 0;
}

unsigned char uci_create(const char *path)
{
    kind = file_kind(path);
    return uci_how & NO_CREATE ? 82 : 0;
}

unsigned char uci_save_reu(unsigned long reu, unsigned long len)
{
    u16 n = uci_how & FULL ? 100 : (u16)len;
    dma(0x91, buffer, (u16)(reu >> 8), 0, n);
    dma(0x90, buffer, SAVED, 0, n);
    dma(0x90, &n, HOW, 2, 2);
    return 0;
}

void uci_close(void) { kind = 0; }

/* Indlaeseren (load.h). Oversaettes uden LTO og laegges i menuernes omraade. */
#include <string.h>
#include "load.h"
#include "front.h"
#include "reu.h"
#include "uci.h"
#include "intro/intro.h"

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;

#define P8(a) (*(volatile u8 *)(a))

/* kio.s og unpack.s */
extern const char *kname;
extern u8 klen, kdev, kpages;
extern u16 kbuf, kend;
u8 kread(void);
u8 ksave(void);
extern u8 upk_dst[3];
void unpack(const u8 *src);

/* Bufferen er menuernes og kernens omraade, som gemmes i REU'en og laegges
   tilbage: ingen skaerm eller bitmap ligger dér. */
#define BUFFER ((u8 *)0x5800)
#define BUFFER_PAGES 48         /* $5800-$87FF */
#define SCRATCH 0x5D0000ul
/* det, der sjaeldent bruges, ligger i indlaeserens anden del ($C800) */
#define HIGH __attribute__((noinline, section(".text.high")))
#define PARTITION 250

#define BY_NONE 0
#define BY_PAK 1                /* Command Interface, l2levels.pak */
#define BY_UCI 2                /* Command Interface, mappen (Software IEC) */
#define BY_DRIVE 3              /* KERNAL, mappen */

#define LEVELS 120
#define LEVEL_BYTES 0x80000ul
#define PAK_MUSIC (LEVELS * LEVEL_BYTES)
#define PAK_FRONT (PAK_MUSIC + 0x40000ul)
#define PAK_INTRO 0x4040000ul
#define PAK_TUNES 0x4840000ul
/* slutningen og talismanen (intro/): fast stykke paa 64 KB og saa to saet a 512 KB */
#define PAK_SLUT 0x4A80000ul
#define PAK_AWARD 0x4C00000ul
#define TUNE_SLOT 0x18000ul

static u8 by;
static u8 speed;                /* $D031, som den var */
uint8_t loaded_front[16];       /* et bit pr. 32 KB-stykke af front.bin (front.c) */
static u16 loaded_tunes;
/* "250:" foran er partitionen; KERNAL faar kun navnet (undermappe/fil) */
static char name[24] = "250:";
static char path[56];           /* datamappen eller lemmings2.sav ved pakken */
static u8 path_len;

static const char *const places[] = {
    "/SD/lemmings2/",     "/SD/C64/lemmings2/",
    "/USB0L0/lemmings2/", "/USB0L0/C64/lemmings2/",
    "/USB0L1/lemmings2/", "/USB0L1/C64/lemmings2/",
    "/Usb0/lemmings2/",   "/Usb1/lemmings2/",
    "/Temp/",
};

static void dma(u8 cmd, const void *c64, u32 addr, u16 len)
{
    reu_cmd = cmd;
    reu_c64 = (unsigned)c64;
    reu_addr[0] = (u8)addr;
    reu_addr[1] = (u8)(addr >> 8);
    reu_addr[2] = (u8)(addr >> 16);
    reu_len = len;
    reu_transfer();
}

/* uci.c taeller sin ventetid ved 1 MHz */
static void slow(void)
{
    speed = P8(0xD031);
    P8(0xD031) = 0;
}

static u8 find(const char *file)
{
    u8 i;
    for (i = 0; i < sizeof places / sizeof places[0]; ++i) {
        strcpy(path, places[i]);
        path_len = (u8)strlen(path);
        strcpy(path + path_len, file);
        if (!uci_open(path)) {
            uci_close();
            return 1;
        }
    }
    return 0;
}

uint8_t data_init(uint8_t device)
{
    kdev = device >= 8 ? device : 8;
    if (!uci_present()) {
        by = BY_DRIVE;
        return 1;
    }
    /* Med Command Interface bruges KERNAL aldrig: paa C64 Ultimate er LOAD
       kun ca. 670 byte/s. Pakken foerst: den er langt hurtigere. */
    slow();
    if (find("l2levels.pak")) by = BY_PAK;
    else if (find("l2data/20/100000")) by = BY_UCI;     /* musikkens foerste fil */
    P8(0xD031) = speed;
    return by;
}

/* ---------- pakken: DOS-maalet lige ind i REU'en ---------- */
static u8 pak_read(u32 at, u32 reu, u32 len)
{
    return (u8)(!uci_seek(at) && !uci_load_reu(reu, len));
}

static u8 pak_group(u16 group)
{
    static u8 head[8];
    u8 ok = 0, i;
    u32 at, reu, len;
    slow();
    strcpy(path + path_len, "l2levels.pak");
    if (uci_open(path)) {
        P8(0xD031) = speed;
        return LOAD_MISSING;
    }
    if (group < LEVELS) {
        at = group * LEVEL_BYTES; reu = 0; len = LEVEL_BYTES;
    } else if (group == G_MUSIC) {
        at = PAK_MUSIC; reu = 0x80000ul; len = 0x20000ul;
    } else if (group == G_ENDING) {
        at = PAK_MUSIC + 0x20000ul; reu = 0xA0000ul; len = 0x20000ul;
    } else if (group < G_FRONT) {
        i = (u8)(group - G_TUNE);
        at = PAK_TUNES + i * TUNE_SLOT;
        reu = (i < 5 ? 0xB00000ul : i < 10 ? 0xB80000ul - 5 * TUNE_SLOT : 0x500000ul - 10 * TUNE_SLOT) + i * TUNE_SLOT;
        len = TUNE_SLOT;
    } else if (group < G_INTRO) {
        len = (u32)(group - G_FRONT) << 15;
        at = PAK_FRONT + len; reu = FRONT_DATA + len; len = 0x8000ul;
    } else if (group >= G_SLUT) {
        at = group < G_AWARD ? PAK_SLUT : PAK_AWARD;
        reu = INTRO_REU; len = 0x10000ul;
        if ((u8)group & 3) {
            at += (u32)((u8)group & 3) << 19;
            reu += SCENE_SET; len = 0x80000ul;
        }
    } else {
        /* introens hoved: sted og laengde for lyd, faste farver og egne */
        i = (u8)(group - G_INTRO);
        at = reu = len = 0;
        if (pak_read(PAK_INTRO, INTRO_REU, 32)) {
            u8 *d = head;
            u32 sound_at, size;
            dma(0x91, d, INTRO_REU + 8, 8);
            sound_at = d[0] | (u32)d[1] << 8 | (u32)d[2] << 16;
            size = d[4] | (u32)d[5] << 8 | (u32)d[6] << 16;
            if (!i) {
                at = PAK_INTRO; reu = INTRO_REU; len = sound_at + size;
            } else {
                u32 fixed;
                dma(0x91, d, INTRO_REU + 16, 8);
                fixed = d[0] | (u32)d[1] << 8 | (u32)d[2] << 16;
                dma(0x91, d, INTRO_REU + 8 + i * 8, 8);
                at = PAK_INTRO + (d[0] | (u32)d[1] << 8 | (u32)d[2] << 16);
                reu = INTRO_REU + fixed;
                len = d[4] | (u32)d[5] << 8 | (u32)d[6] << 16;
            }
        }
    }
    if (len) ok = pak_read(at, reu, len);
    uci_close();
    P8(0xD031) = speed;
    return ok ? LOAD_OK : LOAD_FAILED;
}

/* ---------- mappen: filer gennem bufferen ---------- */
static void borrow(void)
{
    speed = P8(0xD031);
    dma(0x90, BUFFER, SCRATCH, BUFFER_PAGES * 256u);
}

static void give_back(void)
{
    dma(0x91, BUFFER, SCRATCH, BUFFER_PAGES * 256u);
    P8(0xD031) = speed;
}

/* Henter filen til bufferen (uden de to byte loadadresse): name for Software
   IEC, name + 4 (uden partitionen) for KERNAL. */
static u8 fetch(void)
{
    if (by == BY_UCI) {
        static u8 su[8] = { 5, 0x10, 0, 0, 0, 0x58 };
        static const u8 ex[4] = { 5, 0x11, 0, 0 };
        P8(0xD031) = 0;
        return (u8)(!uci_raw(su, 8, name) && !uci_raw(ex, 4, 0));
    }
    kname = name + 4;
    klen = (u8)strlen(name + 4);
    kbuf = (u16)BUFFER;
    kpages = BUFFER_PAGES;
    return (u8)!kread();
}

static char *hex(char *p, u16 v, u8 digits)
{
    static const char digit[16] = "0123456789ABCDEF";   /* PETSCII: som skrevet */
    u8 i = digits;
    while (i) {
        p[--i] = digit[v & 15];
        v >>= 4;
    }
    return p + digits;
}

/* Flytter partitionen 250 til datamappen (folder = 255) eller en undermappe. */
HIGH static u8 partition(u16 folder)
{
    static const u8 add[3] = { 5, 0x20, PARTITION };
    static char at[64];
    char *p;
    strcpy(at, "L2:");
    memcpy(at + 3, path, path_len);
    strcpy(at + 3 + path_len, "l2data");
    if (folder != 255) {
        p = at + strlen(at);
        *p++ = '/';
        *hex(p, folder, 2) = 0;
    }
    P8(0xD031) = 0;
    return (u8)!uci_raw(add, 3, at);
}

/* fire i en af portene, RETURN eller mellemrum (som intro/player.c) */
HIGH static u8 pressed(void)
{
    u8 down, a = P8(0xDC02), b = P8(0xDC03);
    __asm__ volatile("php\n\tsei");     /* afbrydelsen bruger samme porte */
    P8(0xDC02) = 0xFF;
    P8(0xDC03) = 0x00;
    P8(0xDC00) = 0xFF;
    down = (u8)(~P8(0xDC00) | ~P8(0xDC01)) & 0x10;
    P8(0xDC00) = 0xFE;          /* kolonne 0: RETURN er raekke 1 */
    down |= (u8)~P8(0xDC01) & 0x02;
    P8(0xDC00) = 0x7F;          /* kolonne 7: mellemrum er raekke 4 */
    down |= (u8)~P8(0xDC01) & 0x10;
    P8(0xDC02) = a;
    P8(0xDC03) = b;
    __asm__ volatile("plp");
    return down;
}

uint8_t load_group(uint16_t group)
{
    u16 part;
    u8 result, border;
    if (by == BY_NONE) return LOAD_MISSING;
    if (by == BY_PAK) return pak_group(group);
    border = P8(0xD020);
    borrow();
    for (part = 0;; ++part) {
        char *p = name + 4;
        if (by != BY_UCI) {     /* Software IEC: partitionen staar i undermappen */
            p = hex(p, group >> 3, 2);
            *p++ = '/';
        }
        *hex(hex(p, group, 3), part, 3) = 0;
        if (by == BY_UCI && !part && !partition(group >> 3)) {
            result = LOAD_MISSING;
            break;
        }
        if (!fetch()) {
            result = part ? LOAD_FAILED : LOAD_MISSING;
            break;
        }
        P8(0xD031) = 15;        /* udpakningen maa gerne koere hurtigt */
        P8(0xD020) = (u8)(part & 1 ? 11 : 0);   /* der sker noget */
        upk_dst[0] = BUFFER[1];
        upk_dst[1] = BUFFER[2];
        upk_dst[2] = BUFFER[3];
        unpack(BUFFER + 4);
        if (BUFFER[0] & 1) {
            result = LOAD_OK;
            break;
        }
        if (group >= G_INTRO && group < G_SLUT && pressed()) {    /* introen springes over */
            while (pressed()) ;     /* trykket maa ikke ramme menuen */
            result = LOAD_FAILED;
            break;
        }
    }
    give_back();
    P8(0xD020) = border;
    return result;
}

uint8_t load_level(uint8_t level)
{
    static u8 b[4];
    u8 r = load_group(level);
    if (r == LOAD_FAILED) return 0;
    load_tune((u8)(level / 10));
    if (r == LOAD_OK) return 1;
    /* uden filer: det, der ligger i REU'en (proeverne, image.py), medmindre
       den er maerket som en anden bane */
    dma(0x91, b, 0x30000ul, 4);
    if (memcmp(b, "L2GF", 4)) return 0;
    dma(0x91, b, 0x7f053ul, 2);
    return (u8)(b[0] != 0xB5 || b[1] == level);
}

void load_tune(uint8_t tribe)
{
    if (loaded_tunes & (u16)1 << tribe) return;
    if (load_group((u16)(G_TUNE + tribe)) != LOAD_FAILED) loaded_tunes |= (u16)1 << tribe;
}

void front_need(uint32_t addr, uint16_t len)
{
    u8 first, last;
    addr -= FRONT_DATA;
    first = (u8)(addr >> 15);
    last = (u8)((addr + len - 1) >> 15);
    for (; first <= last; ++first) {
        u8 bit = (u8)(1 << (first & 7));
        if (loaded_front[first >> 3] & bit) continue;
        if (load_group((u16)(G_FRONT + first)) != LOAD_FAILED) loaded_front[first >> 3] |= bit;
    }
}

uint8_t load_intro(uint8_t own)
{
    /* mangler filerne, spilles det, der maatte ligge i REU'en (image.py) */
    static u8 b[4];
    u8 r;
    /* Startprogrammet kan have lagt introen i REU'en paa forhaand (kun de faste
       farver) og sat $7F055; i VICE varer hentningen knap to minutter. */
    dma(0x91, b, 0x7f055ul, 1);
    if (!own && b[0] == INTRO_READY) {
        dma(0x91, b, INTRO_REU, 4);
        if (!memcmp(b, "L2IN", 4)) return 1;
    }
    r = load_group(G_INTRO);
    if (r != LOAD_FAILED) r = load_group((u16)(G_INTRO + 1 + own));
    return (u8)(r != LOAD_FAILED);
}

/* hovedet: "L2IN", og byte 32 er gruppen (introen har 0) */
static u8 scene_at(u8 at)
{
    static u8 b;
    dma(0x91, &b, INTRO_REU + at, 1);
    return b;
}

uint8_t load_scene(uint16_t group, uint8_t own)
{
    static u8 b;
    u8 id = (u8)group;
    if (scene_at(0) == 'L' && scene_at(32) == id) return 1;
    /* hovedet hentes sidst: bliver der afbrudt (ogsaa af en nulstilling), er der hverken en scene
       eller en intro */
    b = 0;
    dma(0x90, &b, INTRO_REU, 1);
    if (id == (u8)G_SLUT) load_group(G_ENDING);
    if (!load_group((u16)(group + 1 + own))) load_group(group);
    return (u8)(scene_at(0) == 'L' && scene_at(32) == id);
}

/* ---------- fremgangen ---------- */
HIGH uint8_t load_save(void *to, uint16_t len)
{
    u8 ok = 0;
    if (by == BY_NONE) return 0;
    if (by == BY_PAK) {
        slow();
        strcpy(path + path_len, "lemmings2.sav");
        if (!uci_open(path)) {
            ok = (u8)!uci_load_reu(FRONT_SAVE, len);
            uci_close();
        }
        P8(0xD031) = speed;
        if (ok) dma(0x91, to, FRONT_SAVE, len);
        return ok;
    }
    borrow();
    strcpy(name + 4, "LEMMINGS2.SAV");
    if (by != BY_UCI || partition(255)) ok = fetch();
    if (ok) memcpy(to, BUFFER, len);    /* maalet ligger uden for bufferen */
    give_back();
    return ok;
}

HIGH uint8_t save_file(const void *from, uint16_t len)
{
    u8 ok = 0;
    if (by == BY_NONE) return 1;    /* kun i REU'en */
    if (by == BY_PAK) {
        slow();
        strcpy(path + path_len, "lemmings2.sav");
        if (!uci_create(path)) {
            ok = (u8)!uci_save_reu(FRONT_SAVE, len);    /* front.c har gemt den der */
            uci_close();
        }
        P8(0xD031) = speed;
    } else if (by == BY_UCI) {
        static u8 save[8] = { 5, 0x12, 0, 1 };
        u16 end = (u16)from + len;
        save[4] = (u8)(u16)from;
        save[5] = (u8)((u16)from >> 8);
        save[6] = (u8)end;
        save[7] = (u8)(end >> 8);
        speed = P8(0xD031);
        /* "@250:" overskriver filen (firmwaren kalder den lemmings2.sav.prg) */
        if (partition(255)) ok = (u8)!uci_raw(save, 8, "@250:LEMMINGS2.SAV");
        P8(0xD031) = speed;
    } else {
        kname = "@0:LEMMINGS2.SAV";
        klen = 16;
        kbuf = (u16)from;
        kend = (u16)from + len;
        ok = (u8)!ksave();
    }
    return ok;
}

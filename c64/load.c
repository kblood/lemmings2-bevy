/* Indlaeseren (load.h). Oversaettes uden LTO og laegges i menuernes omraade. */
#include <string.h>
#include "load.h"
#include "front.h"
#include "reu.h"
#include "uci.h"
#include "start.h"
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
u8 kstat(void);
extern u8 upk_dst[3];
void unpack(const u8 *src);

/* Bufferen er menuernes og kernens omraade, som gemmes i REU'en og laegges
   tilbage: ingen skaerm eller bitmap ligger dér. */
#define BUFFER ((u8 *)0x5800)
#define BUFFER_PAGES 48         /* $5800-$87FF */
#define SCRATCH 0x5D0000ul
/* det, der sjaeldent bruges, ligger i indlaeserens anden del ($C480) */
#define HIGH __attribute__((noinline, section(".text.high")))
/* variable, der kun bruges under et kald: de kommer friske med indlaeseren */
#define BRIEF __attribute__((section(".rodata.brief")))
#define PARTITION 250

/* Udpakkeren i det samlede REU-billede (expand.s) ligger i billedet og koeres her, i enden
   af bufferen. */
#define STORE_CODE 0x8200u

#define LEVELS 120
#define LEVEL_BYTES 0x80000ul
#define PAK_MUSIC (LEVELS * LEVEL_BYTES)
#define PAK_FRONT (PAK_MUSIC + 0x40000ul)
#define PAK_INTRO 0x4040000ul
#define PAK_TUNES 0x4840000ul
/* banernes saet med egne farver (c64_egne.rs): kun her, ikke i mappen */
#define PAK_OWN 0x5400000ul
#define OWN_SLOT 0x14000ul       /* fem stykker a $4000 */
#define PAK_OWN_PRACTICE 0x5DC0000ul    /* resten af oevebanernes: $4400 byte for hver $8000 */
#define TUNES 0xA00000ul        /* fire stykker a 512 KB, tre melodier i hvert */
extern const u16 tune_slot[];   /* main.c */
/* oevebanerne er kommet til sidst, saa det andet ligger, hvor det altid har ligget */
#define PAK_OEVE 0x5100000ul
#define PAK_PRACTICE 0x5180000ul
#define OEVE_REU 0xC0000ul
#define OEVE_BYTES 0x40000ul
/* slutningen og talismanen (intro/): fast stykke paa 64 KB og saa to saet a 512 KB */
#define PAK_SLUT 0x4A80000ul
#define PAK_AWARD 0x4C00000ul

uint8_t load_by, load_why, load_kept;
#define by load_by
#define why load_why
#define seen load_seen
uint8_t load_seen;                 /* noget er hentet: nu skal alt det andet ogsaa vaere der */
static u8 speed, speed30;       /* $D031 og $D030, som de var */
uint8_t loaded_front[16];       /* et bit pr. 32 KB-stykke af front.bin (front.c) */
/* "250:" foran er partitionen; KERNAL faar kun navnet (undermappe/fil) */
static char name[24] = "250:";
char load_path[56];             /* datamappen eller lemmings2.sav ved pakken; ved drevet dets besked */
#define path load_path
uint8_t load_path_len;
#define path_len load_path_len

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
    speed30 = P8(0xD030);       /* MiSTer og Ultimate 64 (main.c: turbo) */
    P8(0xD031) = 0;
    P8(0xD030) = 0;
}

static void quick(void)
{
    P8(0xD031) = speed;
    P8(0xD030) = speed30;
}

/* strcpy og strlen, uden for programmet */
static u8 text(char *to, const char *from)
{
    u8 n = 0;
    while ((to[n] = from[n])) ++n;
    return n;
}

void load_reset(void)
{
    by = why = seen = 0;
    memset(loaded_front, 0, sizeof loaded_front);
}

/* ---------- pakken: DOS-maalet lige ind i REU'en ---------- */
static u8 pak_read(u32 at, u32 reu, u32 len)
{
    return (u8)(!uci_seek(at) && !uci_load_reu(reu, len));
}

/* De fleste stykker ligger paa hele 4 KB: saa fylder regnestykkerne kun det halve */
#define K4(n) ((u16)((n) >> 12))
static u8 pak_pages(u16 at, u16 reu, u16 len)
{
    return pak_read((u32)at << 12, (u32)reu << 12, (u32)len << 12);
}

static u32 long3(const u8 *p)
{
    return *(const u16 *)p | (u32)p[2] << 16;
}

static u8 pak_group(u16 group)
{
    u8 ok = 0, i;
    u16 at, reu, len;
    slow();
    text(path + path_len, "l2levels.pak");
    if (uci_open(path)) {
        quick();
        why = WHY_PAK;
        return LOAD_MISSING;
    }
    i = (u8)group;
    if (group < LEVELS + 4) {
        at = (u16)(i * (u16)K4(LEVEL_BYTES)); reu = 0; len = K4(LEVEL_BYTES);
        if (i >= LEVELS) at += K4(PAK_PRACTICE - PAK_MUSIC);
    } else if (group == G_MUSIC) {
        at = K4(PAK_MUSIC); reu = 0x80; len = 0x20;
    } else if (group == G_ENDING) {
        at = K4(PAK_MUSIC + 0x20000ul); reu = 0xA0; len = 0x20;
    } else if (group == G_OEVE) {
        at = K4(PAK_OEVE); reu = K4(OEVE_REU); len = K4(OEVE_BYTES);
    } else if (group < G_FRONT) {
        i = (u8)(i - (u8)G_TUNE);
        reu = tune_slot[i] >> 4;
        at = K4(PAK_TUNES - TUNES) + reu;       /* de ligger ens i pakken og REU'en */
        len = i % 3 ? 0x29 : 0x2E;
    } else if (group < G_INTRO) {
        len = (u16)i << 3;
        at = K4(PAK_FRONT) + len; reu = K4(FRONT_DATA) + len; len = 8;
    } else if (group >= G_OWN) {
        /* objekter og effekter; saa hovedet, panelet og banen med maerket sidst */
        at = K4(PAK_OWN) + (u16)(i * (u16)K4(OWN_SLOT));
        reu = 0x30; len = 0xC;
        /* oevebanerne: ogsaa evnernes ikoner og de sidste effektfelter */
        if (pak_read((u32)at << 12, 0x72400ul, 0x8000ul)
            && (i < LEVELS || (pak_read(PAK_OWN_PRACTICE + ((u32)(u8)(i - LEVELS) << 15), 0x5C400ul, 0x3400ul)
                && !uci_load_reu(0x7C000ul, 0x1000ul)))) at += 8;
        else len = 0;
    } else if (group >= G_SLUT) {
        at = group < G_AWARD ? K4(PAK_SLUT) : K4(PAK_AWARD);
        reu = K4(INTRO_REU); len = 0x10;
        if (i & 3) {
            at += (u16)((i & 3) << 7);
            reu += K4(SCENE_SET); len = 0x80;
        }
    } else {
        /* introens hoved: sted og laengde for lyd, faste farver og egne */
        BRIEF static u8 head[32] = { 0 };
        len = 0;
        if (pak_read(PAK_INTRO, INTRO_REU, 32)) {
            const u8 *d = head + 8 + (u8)(i << 3);
            dma(0x91, head, INTRO_REU, 32);
            if (!i) ok = pak_read(PAK_INTRO, INTRO_REU, long3(d) + long3(d + 4));
            else ok = pak_read(PAK_INTRO + long3(d), INTRO_REU + long3(head + 16), long3(d + 4));
        }
    }
    if (len) ok = pak_pages(at, reu, len);
    uci_close();
    quick();
    why = WHY_BROKEN;
    if (!ok) return LOAD_FAILED;
    seen = 1;
    return LOAD_OK;
}

/* ---------- mappen: filer gennem bufferen ---------- */
static void borrow(void)
{
    slow();
    dma(0x90, BUFFER, SCRATCH, BUFFER_PAGES * 256u);
}

static void give_back(void)
{
    dma(0x91, BUFFER, SCRATCH, BUFFER_PAGES * 256u);
    quick();
}

/* Henter filen til bufferen (uden de to byte loadadresse): name for Software
   IEC, name + 4 (uden partitionen) for KERNAL. 0, eller why. */
static u8 fetch(void)
{
    if (by == BY_UCI) {
        static const u8 su[8] = { 5, 0x10, 0, 0, 0, 0x58 };
        static const u8 ex[4] = { 5, 0x11, 0, 0 };
        /* svaret siger ikke, hvor meget der kom: det ses paa fyldet */
        P8(0xD031) = 15;
        memset(BUFFER, 0xEE, BUFFER_PAGES * 256u);
        P8(0xD031) = 0;
        if (uci_raw(su, 8, name) || uci_raw(ex, 4, 0)) return WHY_FILE;
        P8(0xD031) = 15;
        for (kend = 0x8800; kend > 0x5804 && P8(kend - 1) == 0xEE; --kend) ;
        return 0;
    }
    kname = name + 4;
    for (klen = 0; kname[klen]; ++klen) ;
    kbuf = (u16)BUFFER;
    kpages = BUFFER_PAGES;
    return kread();             /* svarer som WHY_FILE, WHY_DRIVE og WHY_BROKEN */
}

/* Alle datafiler slutter med 0, "L2" (pack.py): ellers mangler enden, eller den
   er fra en aeldre udgave, og saa maa den ikke pakkes ud. */
static u8 whole(void)
{
    const u8 *end = (const u8 *)kend;
    return (u8)(!end[-3] && end[-2] == 'L' && end[-1] == '2');
}

/* Straalen er under eller over billedet. Ikke en bestemt linje: se outside() i front.c. */
static u8 outside(void)
{
    return P8(0xD012) >= 251 || P8(0xD011) & 0x80;
}

/* Viser, hvad der er galt (besked.c), oven i det billede, der er fremme, og goer alt,
   som det var. */
uint8_t load_failed(uint8_t reason, uint8_t back)
{
    u8 r, d011 = P8(0xD011) & 0x7F;
    if (by >= BY_DRIVE && reason != WHY_SAVE) {     /* den har allerede drevets besked */
        path[0] = 0;
        kbuf = (u16)path;
        if (why != WHY_DRIVE && why != WHY_SAVE_DRIVE && kstat() == WHY_DRIVE) {
            why = WHY_DRIVE;    /* en halv fil, fordi drevet blev vaek */
            if (reason <= WHY_BROKEN) reason = WHY_DRIVE;
        }
    }
    P8(0xD011) = 0x0B;          /* fra naeste billede */
    for (r = 0; r < 2; ++r) {
        while (outside()) ;
        while (!outside()) ;
    }
    P8(0x01) = 0x35;            /* RAM under KERNAL */
    dma(0x90, (void *)0xE000, UNDER_MESSAGE, 0x1000);
    message_in();
    r = message(reason, by == BY_UCI ? path + path_len : name + 4, back);
    dma(0x91, (void *)0xE000, UNDER_MESSAGE, 0x1000);
    P8(0x01) = 0x36;
    P8(0xD011) = d011;
    return r;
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
    BRIEF static char at[64] = "L2:";
    char *p;
    memcpy(at + 3, path, path_len);
    p = at + 3 + path_len;
    p += text(p, "l2data");
    if (folder != 255) {
        *p++ = '/';
        *hex(p, folder, 2) = 0;
    }
    P8(0xD031) = 0;
    return (u8)!uci_raw(add, 3, at);
}

/* fire i en af portene, RETURN eller mellemrum (som intro/player.c) */
static u8 pressed(void)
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

#ifndef UDEN_SAMLET             /* proeven med det falske uci.c fylder mere (build.sh uci) */
/* ---------- det samlede billede ---------- */
/* Pakker en bane ud; det meste andet ligger paa sin plads i forvejen. */
HIGH static u8 store_group(u16 group)
{
    u8 r, border = P8(0xD020);
    borrow();
    P8(0xD031) = 15;
    dma(0x91, (void *)STORE_CODE, STORE + 0x800, 0x600);
    r = ((u8 (*)(u16))STORE_CODE)(group);    /* 0 = LOAD_OK, 1 = LOAD_MISSING */
    give_back();
    P8(0xD020) = border;
    return r;
}
#endif

uint8_t load_group(uint16_t group)
{
    u16 part;
    u8 result, border;
    why = WHY_NODATA;
    if (by == BY_NONE) return LOAD_MISSING;
    if (by == BY_PAK) return pak_group(group);
#ifndef UDEN_SAMLET
    if (by == BY_REU) return store_group(group);
#endif
    border = P8(0xD020);
    borrow();
    for (part = 0;; ++part) {
        char *p = name + 4;
        if (by != BY_UCI) {     /* Software IEC: partitionen staar i undermappen */
            p = hex(p, group >> 3, 2);
            *p++ = '/';
        }
        *hex(hex(p, group, 3), part, 3) = 0;
        if (by == BY_UCI) {     /* til beskeden: med undermappen */
            char *q = hex(path + path_len, group >> 3, 2);
            *q++ = '/';
            text(q, p);
        }
        why = WHY_FILE;
        if (by == BY_UCI && !part && !partition(group >> 3)) {
            result = LOAD_MISSING;
            break;
        }
        why = fetch();
        if (!why && !whole()) why = WHY_BROKEN;
        if (why) {
            result = part || why == WHY_BROKEN ? LOAD_FAILED : LOAD_MISSING;
            break;
        }
        seen = 1;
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

/* ---------- fremgangen ---------- */
/* Henter filen til bufferen, som er laant. 1 = den er der. */
static u8 read_save(u16 len)
{
    u8 ok = 0;
    if (by == BY_PAK) {
        text(path + path_len, "lemmings2.sav");
        P8(0xD031) = 0;
        if (!uci_open(path)) {
            dma(0x90, BUFFER, SAVE_CHECK, len);         /* en for kort fil ses saa */
            ok = (u8)!uci_load_reu(SAVE_CHECK, len);
            uci_close();
        }
        dma(0x91, BUFFER, SAVE_CHECK, len);
        return ok;
    }
    text(name + 4, "LEMMINGS2.SAV");
    if (by != BY_UCI || partition(255)) ok = (u8)(!fetch() && kend == (u16)BUFFER + len);
    return ok;
}

HIGH uint8_t load_save(void *to, uint16_t len)
{
    u8 ok;
    if (by == BY_NONE) return 0;
    borrow();
    memset(BUFFER, 0, len);             /* mangler enden i pakkens fil, er den 0 og ikke tilfaeldig */
    ok = read_save(len);
    if (ok) memcpy(to, BUFFER, len);    /* maalet ligger uden for bufferen */
    give_back();
    return ok;
}

/* Skriver filen; svarene siger ikke alt, saa den laeses igen bagefter. */
uint8_t write_save(const void *from, uint16_t len)
{
    u8 ok;
    why = WHY_SAVE;
    if (by == BY_NONE) return 0;
    if (by == BY_PAK) {
        slow();
        text(path + path_len, "lemmings2.sav");
        if (!uci_create(path)) {
            uci_save_reu(FRONT_SAVE, len);      /* front.c har gemt den der */
            uci_close();
        }
        quick();
    } else if (by == BY_UCI) {
        BRIEF static u8 save[8] = { 5, 0x12, 0, 1 };
        u16 end = (u16)from + len;
        save[4] = (u8)(u16)from;
        save[5] = (u8)((u16)from >> 8);
        save[6] = (u8)end;
        save[7] = (u8)(end >> 8);
        slow();
        /* "@250:" overskriver filen (firmwaren kalder den lemmings2.sav.prg) */
        if (partition(255)) uci_raw(save, 8, "@250:LEMMINGS2.SAV");
        quick();
    } else {
        kname = "@0:LEMMINGS2.SAV";
        klen = 16;
        kbuf = (u16)from;
        kend = (u16)from + len;
        ksave();
        /* drevets besked skal hentes nu: laesningen sletter den */
        kbuf = (u16)path;
        if (kstat()) why = WHY_SAVE_DRIVE;
    }
    borrow();
    ok = (u8)(read_save(len) && !memcmp(from, BUFFER, len));
    give_back();
    return ok;
}

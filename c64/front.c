/* Menuerne uden for banerne. Skaermbillederne er tegnet af pc'ens kode og regnet om
   til C64'ens bitmap (crates/l2-app/examples/c64-front.rs): hovedmenu og kort i
   multicolour, forhaandsvisning og resultat i hires, saa teksten kan laeses. Her hentes
   de fra REU'en, og der laegges lapper paa (tal, medalje, pil, tekst); nogle har flere
   billeder og bevaeger sig. Stammekortet, hvor talismanens stykker flyver ind over
   landskabet, tegnes af mapfront.s med tabeller, der er regnet ud paa forhaand.

   Skaerm A og B er de samme som spillets (view.c), saa et skift sker uden flimmer.
   Farveram er der kun eet af: den hentes ind, naar billedet vises.
   Fremgangen ligger i $8880 (link.ld: .bss.gap), for den skal overleve spillet.
   De andre variable ligger sammen med koden og gemmes med den (swap.S: swap_kernel).
   Kortets buffere ligger i $0400-$06FF, som kernen foerst fylder ved banestart. */
#include <stdint.h>
#include <string.h>
#include "reu.h"
#include "snd.h"
#include "uci.h"
#include "load.h"
#include "front.h"
#include "start.h"
#include "intro/intro.h"
#include "demo.h"                /* has_demo, af demoplan.py */

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;

#define P8(a) (*(volatile u8 *)(a))

extern volatile u8 spr_on, spr_x8, cury, cur_top, ev_head, ev_tail;
extern volatile u16 curx;

/* numrene i front.bin, som i c64-front.rs */
#define E_MAIN 0
#define E_NOTICE 1
#define N_NOSAVE 0
#define N_SAVED 1
#define N_LOADED 2
#define N_NODATA 3
#define N_SAVEFAIL 4
#define N_NODATA_MAIN 5
#define E_MAP 8
#define E_MAP_DATA 9
#define E_MAP_UNDER 10
#define E_MAP_SCENERY 11
#define E_PRACTICE 12
#define E_PRACTICE_TRIBE 13
#define E_ICONS 14
#define E_SKILL_NAMES 15
#define E_PODIUM 16
#define E_COIN 19
#define E_NEXT_ARROW 22
#define E_RESULT_NONE 23
#define E_RESULT 24
#define E_SAVED 52
#define E_POINTER 112
#define E_PREVIEW 120
#define E_COUNT 240
#define E_PALETTES 300          /* kun i andet saet: menu, kort, sider a 48 byte */
#define ENTRIES 301

#define TRIBES 12
#define LEVELS 10
#define FULL 60
#define PRACTICE 120            /* oevebanerne er 120-123 */

/* ---------- buffere ---------- */
/* Kortets tilstand; mapfront.s har de samme steder. Resten af $0400-$06FF er dens;
   $0700 er udpakkerens (unpack.s). */
#define BUFFER ((u8 *)0x0400)
#define ROW BUFFER              /* en palet (use_palette) */
#define DIST ((u8 *)0x05C0)     /* stykkernes afstand til deres plads */
#define CLIP ((u8 *)0x05D4)     /* x0, x1, y0, y1 i celler + 8 */
#define MAP_BITS P8(0x05D8)     /* det skjulte billedes sider */
#define MAP_SCREEN P8(0x05D9)
struct scene { u8 x, y, w, h, count, wait; u16 page; };
struct map_head {
    struct scene scene[6];      /* landskabets fem, og navneskiltet */
    u16 under, places, names, tribes;
    u8 pair[4];
    u8 tribe_of[TRIBES];        /* stammen, stykket hoerer til */
};
struct frame { u8 at[3], row, bits, pad[3]; };  /* billedets plads, og en raekke deri */
#define HEAD ((struct map_head *)0x0600)
#define FRAME ((struct frame *)0x0648)
#define GOAL ((u8 *)0x0678)
#define WAIT ((u8 *)0x0684)
#define STEP ((u8 *)0x068A)     /* billedet, landskabet er naaet til; [5] er stammen */
#define DRAWN ((u8 (*)[6])0x0690) /* det samme, som det er tegnet i A og B */
#define STALE ((u8 *)0x069C)    /* stykkerne i A og B staar ikke, hvor de skal */
#define TICKS P8(0x069E)
void map_put(u8 k);
void map_piece(u8 i);
void map_name(u8 t);

struct progress {
    u8 saved[TRIBES * LEVELS];
    u8 medal[TRIBES * LEVELS];  /* 0 ingen, 1 bronze, 2 soelv, 3 guld */
};
struct savefile {
    char magic[4];
    u8 all_open, has_kept;
    struct progress now, kept;  /* loebende, og gemt med SAVE-knappen */
};
__attribute__((section(".bss.gap"))) static struct savefile progress_ram;
#define SAVE (&progress_ram)

#define S_MAIN 0
#define S_MAP 1
#define S_PREVIEW 2
#define S_RESULT 3
#define S_SKILLS 4
#define S_TRIBE 5

static u8 screen, redraw;
static void go(u8 to);
static u8 tribe = 1, level_no;  /* banen paa forhaandsvisningen; foerst BEACH, som pc'en */
static u8 res_saved, res_medal, res_total, res_complete;
static int res_gold;
static u8 front_hidden;         /* 0 = tegn i A, 1 = tegn i B */
static u8 side;                 /* billedet, der tegnes i: det skjulte, eller det viste */
static u8 hover;                /* evnen, oevesiden viser navnet paa */
static u8 clock, step;          /* billeder siden siden blev vist, og animationens trin */
static u8 direct;               /* oevebanen, startprogrammet bad om */
static u8 chosen[8], slot;      /* oevebanens evner (1-50) og pladsen, der vaelges til */
static u8 look[2][2];           /* skaerm A og B: baggrund og $D016 */
static u8 corners, no_data;
uint8_t front_silent;           /* titelmelodien spiller kun til det foerste valg, som originalens ($16310) */
/* Scenerne efter "Award me!" paa resultatsiden, som originalen ($dc2e): talismanen, kortet, og er
   alle baner klaret, tre sekunder senere beskeden (1) eller, med guld og mindst 30 overalt,
   slutningen (2). Hvilken giver talismanens afspiller (intro/award.c). */
#define SCENE_END 2
#define SCENE_AWARD 3
static u8 scene, scene_wait;
uint8_t front_demos;
static u8 demo_wait, demo_level;    /* saa laenge vises siden; banen, alle-demoen er naaet til */
#define DEMO_WAIT 125

static const u16 bitmap_at[2] = { 0xA000u, 0xE000u };
static const u16 screen_at[2] = { 0x8C00u, 0xC000u };
static const u16 sprite_at[2] = { 0x8800u, 0xC400u };

static u32 at;                  /* den naeste byte i REU'en */

__attribute__((noinline)) static void dma(u8 cmd, const void *c64, u16 len)
{
    reu_cmd = cmd;
    reu_c64 = (unsigned)c64;
    memcpy(reu_addr, &at, 3);
    reu_len = len;
    reu_transfer();
    at += len;
}

/* Skaermbillederne hentes efter behov, i stykker paa 32 KB (load.c). */
__attribute__((noinline)) static void need(u16 len)
{
    u8 b = (u8)((at - FRONT_DATA) >> 15), last = (u8)((at + len - 1 - FRONT_DATA) >> 15);
    for (; b <= last; ++b)
        if (!(loaded_front[b >> 3] & (u8)(1 << (b & 7)))) {
            loader_in();
            front_need(at, len);
            return;
        }
}

/* De naeste byte af front.bin. Intet nummer ligger hen over en 512 KB-graense, hvor
   REU'ens adresse loeber rundt (c64-front.rs). */
__attribute__((noinline)) static void pull(u16 to, u16 len)
{
    need(len);
    dma(0x91, (const void *)to, len);
}
#define PULL(to, len) pull((u16)(to), len)

static u16 set_base;            /* 0 = billeder til Colodore, ENTRIES = egne paletter */

/* Fra begyndelsen af nummer n. */
__attribute__((noinline)) static void entry(u16 n)
{
    static u32 to;
    at = FRONT_DATA + 16 + (u32)(n + set_base) * 4;
    PULL(&to, 4);
    at = FRONT_DATA + to;
}

/* ---------- egne paletter ---------- */
/* C64 Ultimate og Ultimate 64 kan skifte de 16 farver (Command Interface, maal 4:
   $51 laes, $52 saet, $54 standard). Ellers bliver set_base 0, og intet skiftes. */
static u8 pals[3][48];          /* menu, kort, sider */
static u8 machine[48];          /* maskinens egne farver: til baner uden egne */
static u8 pal_now = 255;        /* den palet, der er sat; 255 = maskinens, 254 = en banes */
static u8 cmd[50];

static u8 palette_command(u8 op, const u8 *rgb, u8 *reply)
{
    u8 speed_was = P8(0xD031), speed30 = P8(0xD030), status;
    cmd[0] = 4;
    cmd[1] = op;
    if (rgb) memcpy(cmd + 2, rgb, 48);
    loader_in();                /* uci.c ligger dér */
    P8(0xD030) = 0;
    P8(0xD031) = 0;             /* uci.c taeller sin ventetid ved 1 MHz */
    status = uci_command(cmd, rgb ? 50 : 2, reply, reply ? 49 : 0);
    P8(0xD031) = speed_was;
    P8(0xD030) = speed30;
    return status;
}

/* Straalen er under eller over billedet. Ikke een bestemt linje: afbrydelsen (irq.s) staar paa
   linje 251 og tager flere, saa den, der ventede paa netop den, kunne vente for evigt. */
static u8 outside(void)
{
    return P8(0xD012) >= 251 || P8(0xD011) & 0x80;
}

/* Skaermen slukkes, til det naeste billede er sat: ellers ses det gamle i de nye farver.
   Slukningen virker foerst fra naeste billede, derfor ventes der to gange. */
void front_blank(void)
{
    u8 i;
    P8(0xD011) = 0x2B;
    for (i = 0; i < 2; ++i) {
        while (outside()) ;
        while (!outside()) ;
    }
}

__attribute__((noinline)) static void use_palette(u8 n)
{
    if (!set_base || n == pal_now) return;
    front_blank();
    palette_command(0x52, n == 255 ? machine : n == 254 ? ROW : pals[n], 0);
    pal_now = n;
}

uint8_t front_colours(uint8_t level)
{
    u8 n = 255, r;
    if (!set_base) return 1;
    /* ved genstart (load_kept) er de med i kopien af banen */
    r = load_kept == (u8)(level + 1) ? LOAD_OK : load_group((u16)(G_OWN + level));
    if (r != LOAD_MISSING) {
        at = OWN_PALETTE;
        dma(0x91, ROW, 64);
        if (ROW[48] == 'L') {
            pal_now = 0;        /* den forrige kan have vaeret en anden banes */
            n = 254;
        } else if (!load_level(level)) return 0;    /* aeldre pakke, eller et halvt saet: banen forfra */
    }
    use_palette(n);
    return 1;
}

static void palette_init(void)
{
    static u8 now[49];
    u8 i;
    if (load_by == BY_REU) return;      /* det samlede billede har kun de faste farver */
    loader_in();
    if (!uci_present() || palette_command(0x51, 0, now)) return;
    set_base = ENTRIES;
    entry(E_PALETTES);
    PULL(pals, sizeof pals);
    /* blev maskinen nulstillet i en menu eller en bane, staar vores palet der
       endnu; banernes kendes paa deres hvide (c64_egne.rs) */
    for (i = 0; i < 3 && memcmp(now, pals[i], 48); ++i) ;
    if (i < 3 || (now[3] == 0xFE && now[4] == 0xFF && now[5] == 0xFD)) {
        palette_command(0x54, 0, 0);
        palette_command(0x51, 0, now);
    }
    memcpy(machine, now, 48);
}

/* ---------- fremgangen (save.rs) ---------- */
static u8 total_of(u8 n)
{
    if (n % LEVELS == 0 || SAVE->all_open) return FULL;
    return SAVE->now.saved[n - 1];
}

static u8 level_open(u8 n)
{
    return (u8)(n % LEVELS == 0 || total_of(n) > 0);
}

static u8 done(u8 t)
{
    u8 i;
    for (i = 0; i < LEVELS && SAVE->now.saved[t * LEVELS + i]; ++i) ;
    return i;
}

static u8 next_of(u8 t) { return (u8)(t * LEVELS + done(t) % LEVELS); }

uint8_t front_total(uint8_t n)
{
    u8 t = n < PRACTICE ? total_of(n) : FULL;
    return t ? t : FULL;
}

/* Skriver fremgangen til REU'en og til lemmings2.sav i datamappen. */
static u8 store(void)
{
    at = FRONT_SAVE;
    dma(0x90, SAVE, sizeof *SAVE);
    loader_in();
    return save_file(SAVE, sizeof *SAVE);
}

/* ---------- skaermen ---------- */
static u32 colours;             /* det skjulte billedes farveram i REU'en */

static void load_screen(u16 n)
{
    side = front_hidden;
    entry(n);
    PULL(bitmap_at[side], 8000);
    PULL(screen_at[side], 1000);
    colours = at;
    at += 1000;
    PULL(look[side], 2);
}

/* En lap: x, y, bredde, hoejde (celler; bit 7: ogsaa farver), og saa hvert billede:
   bitmap raekke for raekke, skaermfarver, farveram. `dx` flytter den til hoejre. */
static void patch(u16 n, u8 frame, u8 dx)
{
    static u8 h[4];
    u16 o, to;
    u8 r, w, rows;
    entry(n);
    PULL(h, 4);
    w = h[2];
    rows = h[3] & 0x7f;
    for (o = (u16)(w * rows) * 9; frame; --frame) at += o;
    o = (u16)h[1] * 40 + h[0] + dx;
    for (to = bitmap_at[side] + o * 8, r = rows; r; --r, to += 320) PULL(to, (u16)w * 8);
    for (to = screen_at[side] + o, r = rows; r; --r, to += 40) PULL(to, w);
    if (h[3] & 0x80)
        for (to = 0xD800u + o, r = rows; r; --r, to += 40) PULL(to, w);
}

/* Viser det tegnede billede. */
static void flip(void)
{
    u8 ab = front_hidden;
    while (!outside()) ;
    if (ab) {
        P8(0xDD00) = P8(0xDD00) & 0xfc;         /* bank 3 */
        P8(0xD018) = 0x08;
    } else {
        P8(0xDD00) = (P8(0xDD00) & 0xfc) | 1;   /* bank 2 */
        P8(0xD018) = 0x38;
    }
    P8(0xD021) = look[ab][0];
    P8(0xD016) = look[ab][1];
    P8(0xD011) = 0x3B;
    P8(0xD020) = 0;
    at = colours;
    PULL(0xD800u, 1000);
    front_hidden ^= 1;
}

/* ---------- stammekortet ---------- */
static u8 tribe_under(u16 x, u8 y)
{
    static u8 t;
    at = ((u32)HEAD->tribes << 8) + (u16)(y / 8) * 40 + x / 8;
    PULL(&t, 1);
    return t;
}

/* Alle stykkerne begynder langt ude og flyver ind (menus.rs: Map::new). */
static void open_map(void)
{
    u8 i;
    /* mapfront.s henter selv fra REU'en: det hele skal vaere der */
    entry(E_MAP_DATA);
    need(0xC000);
    PULL(HEAD, 72);
    entry(E_MAP_UNDER);
    need(0xA000);
    memset(GOAL + TRIBES, 0, 0x30 - TRIBES);
    for (i = 0; i < TRIBES; ++i) {
        DIST[i] = 70;
        GOAL[i] = (u8)(50 - 5 * done(HEAD->tribe_of[i]));
    }
    STALE[0] = STALE[1] = 1;
}

/* Stykkerne og landskabet efter tiden; pc'en gaar et skridt pr. to billeder. */
static void step_map(u8 frames)
{
    u8 i;
    for (TICKS += frames; TICKS >= 2; TICKS -= 2) {
        for (i = 0; i < TRIBES; ++i)
            if (DIST[i] != GOAL[i]) {
                --DIST[i];
                STALE[0] = STALE[1] = 1;
            }
        for (i = 0; i < 5; ++i)
            if (WAIT[i]) --WAIT[i];
            else {
                WAIT[i] = HEAD->scene[i].wait;
                if (++STEP[i] >= HEAD->scene[i].count) STEP[i] = 0;
            }
    }
}

static void put_scene(u8 k)
{
    const struct scene *s = &HEAD->scene[k];
    struct frame *f = &FRAME[k];
    u8 n = STEP[k];
    u32 from = (u32)s->page << 8;
    DRAWN[front_hidden][k] = n;
    f->bits = (u8)(s->w * 9);
    f->row = (u8)(s->w * 17);
    if (k != 5)                 /* skiltet er ens under alle navne */
        for (; n; --n) from += (u16)(f->row * s->h);
    memcpy(f->at, &from, 3);
    map_put(k);
}

/* Bringer det skjulte billede op til tiden og viser det, hvis noget er anderledes: hele
   kortet, mens stykkerne flyver, ellers kun de felter, der har bevaeget sig. */
static void draw_map(u8 frames)
{
    u8 ab = front_hidden, all, news, k, i;
    step_map(frames);
    news = all = STALE[ab];
    STEP[5] = tribe_under(curx, cury);
    MAP_BITS = (u8)(bitmap_at[ab] >> 8);
    MAP_SCREEN = (u8)(screen_at[ab] >> 8);
    if (all) load_screen(E_MAP);
    for (k = 0; k < 6; ++k) {
        const struct scene *s = &HEAD->scene[k];
        if (!all && DRAWN[ab][k] == STEP[k]) continue;
        news = 1;
        put_scene(k);
        CLIP[0] = (u8)(s->x + 8);
        CLIP[1] = (u8)(s->x + s->w + 8);
        CLIP[2] = (u8)(s->y + 8);
        CLIP[3] = (u8)(s->y + s->h + 8);
        if (all) {
            if (k != 5) continue;
            CLIP[0] = CLIP[2] = 8;
            CLIP[1] = 48;
            CLIP[3] = 33;
        }
        for (i = 0; i < TRIBES; ++i) {
            /* venter der et tryk, kan stykkerne vente */
            if (ev_head != ev_tail) {
                STALE[ab] = 1;
                return;
            }
            map_piece(i);
        }
        if (k == 5) map_name(STEP[5]);
    }
    STALE[ab] = 0;
    if (news) flip();
}

/* ---------- forhaandsvisning og resultat ---------- */
/* Det, der gaar i ring: lemmingerne foroven og den paa skamlen. */
static void walk(void)
{
    patch((u16)(E_COUNT + (front_demos ? FULL : front_total(level_no)) - 1), step, 0);
    if (SAVE->now.medal[level_no]) patch((u16)(E_COIN + SAVE->now.medal[level_no] - 1), step, 0);
}

static void draw_preview(void)
{
    u8 n = level_no;
    load_screen(E_PREVIEW + n);
    walk();
    if (n % LEVELS != LEVELS - 1 && level_open((u8)(n + 1))) patch(E_NEXT_ARROW, 0, 0);
    if (no_data) patch(E_NOTICE + N_NODATA, 0, 0);
}

/* Programmets fjorten kommentarer (menus.rs: comment). */
static u8 comment(void)
{
    int lost = res_total - res_saved, d;
    if (res_medal == 3) return 14;
    if (res_medal == 2) {
        /* taaler guldet et tab, naar det bronzens, som i originalen; ingen bane kommer under 1 */
        if (lost - res_gold < 7) return (u8)(lost < 13 ? 14 - lost : 1);
        return 7;
    }
    d = lost - res_total / 2;
    return (u8)(d < 6 ? 7 - d : 1);
}

static void draw_result(void)
{
    if (!res_saved) {
        load_screen(E_RESULT_NONE);
        return;
    }
    load_screen((u16)(E_RESULT + (comment() - 1) * 2 + res_complete));
    patch((u16)(E_SAVED + res_saved - 1), 0, 0);
    patch((u16)(E_PODIUM + res_medal - 1), 0, 0);
}

/* ---------- oevebanerne (menus.rs: Practice) ---------- */
/* Evnen, hvis billede er i punktet (under markoeren), eller 0. */
static u8 skill_at(u16 x, u8 y)
{
    return y < 120 ? (u8)(y / 24 * 10 + x / 32 + 1) : 0;
}

static u8 skill_under(void)
{
    return skill_at(curx, cury);
}

static void choose(u16 x, u8 y)
{
    u8 id = skill_at(x, y), i;
    if (id) {
        for (i = 0; i < 8; ++i)
            if (chosen[i] == id) return;
        chosen[slot] = id;
        patch(E_ICONS, (u8)(id - 1), (u8)(slot * 4));
        slot = (slot + 1) & 7;
        if (!slot) go(S_TRIBE);
    } else if (y >= 0xaa && x >= 32 && x < 288) {
        i = (u8)(x / 32 - 1);
        if (chosen[i]) slot = i;
    }
}

/* De valgte evner lagt ind i det billede, der lige er hentet: evnerne og 99 af hver i
   begge hoveder, navnene, og ikonerne i panelet (c64-gfx.rs: PRACTICE_ICONS). */
void front_practice(void)
{
    static const u8 counts[8] = { 99, 99, 99, 99, 99, 99, 99, 99 };
    u8 i, r;
    at = 0x3000Cul;
    dma(0x90, chosen, 8);
    dma(0x90, counts, 8);
    at = 0x7F006ul;
    dma(0x90, chosen, 8);
    for (i = 0; i < 8; ++i) {
        u8 *b = BUFFER;
        at = 0x5C400ul + (u16)((chosen[i] - 1) << 8);
        dma(0x91, b, 176);
        at = 0x30020ul + (u8)(i * 14);
        dma(0x90, b, 14);
        for (r = 0; r < 4; ++r) {
            u8 c = (u8)(40 * r + 40 + i * 4);
            at = 0x30400ul + (u16)(c * 8);
            dma(0x90, b + 16 + r * 32, 32);
            at = 0x30A40ul + c;
            dma(0x90, b + 144 + r * 4, 4);
            at = 0x30B08ul + c;
            dma(0x90, b + 160 + r * 4, 4);
        }
    }
}

static void pointer_place(void)
{
    u16 x = curx + 13;          /* som irq.s */
    P8(0xD000) = (u8)x;
    P8(0xD002) = (u8)x;
    P8(0xD010) = ((x >> 8) ? 3 : 0) | spr_x8;
    P8(0xD001) = (u8)(cury + 40);
    P8(0xD003) = (u8)(cury + 40);
}

/* Haanden, eller den med tommelen, mens der skiftes side. */
static void hand(u8 thumb)
{
    u8 i;
    for (i = 0; i < 2; ++i) {
        entry(E_POINTER);
        at += thumb;
        PULL(sprite_at[i], 128);
    }
}

void front_show(void)
{
    u8 i;
    P8(0xD015) = 0;
    hand(0);
    for (i = 0; i < 2; ++i) {
        u16 to = screen_at[i] + 0x3f8;
        /* rammen om oevesidens plads ligger efter bitmappen; at staar ved den */
        entry(E_POINTER);
        at += 256;
        PULL(bitmap_at[i] + 0x1f40, 128);
        P8(to) = (u8)((sprite_at[i] & 0x3fff) >> 6);
        P8(to + 1) = (u8)(((sprite_at[i] & 0x3fff) >> 6) + 1);
        P8(to + 2) = 0xfd;
        P8(to + 3) = 0xfe;
    }
    P8(0xD027) = 1;             /* haanden hvid, omridset sort */
    P8(0xD028) = 0;
    P8(0xD029) = P8(0xD02A) = set_base ? 2 : 7;         /* rammen gul */
    P8(0xD017) = 0x0c; P8(0xD01B) = 0; P8(0xD01C) = 0; P8(0xD01D) = 0;
    P8(0xD005) = P8(0xD007) = 220;
    redraw = 1;
}

static void go(u8 to)
{
    hand(128);
    screen = to;
    redraw = 1;
    no_data = 0;
}

static void preview(u8 n)
{
    level_no = n;
    tribe = (u8)(n / LEVELS);
    go(S_PREVIEW);
}

/* ---------- demoen ---------- */
static u8 demo_there(u8 n)
{
    return (u8)(has_demo[n >> 3] & 1 << (n & 7));
}

/* Forhaandsvisningen af den foerste bane fra demo_level med en demo; stammen paa kortet bliver,
   som den er. Banerne gaar i ring, og naeste gang fortsaettes der, hvor der blev afbrudt. */
static void demo_page(void)
{
    u8 left = PRACTICE + 2;
    for (; demo_level >= PRACTICE || !demo_there(demo_level); ++demo_level) {
        if (demo_level >= PRACTICE) demo_level = 255;
        if (!left--) {
            front_demos = 0;    /* bygget uden planer */
            return;
        }
    }
    level_no = demo_level;
    front_demos = 1;
    demo_wait = DEMO_WAIT;
    go(S_PREVIEW);
}

void front_demo(uint8_t done)
{
    reu(STASH, &many, 0x7f052ul, 1);    /* spillerens eget antal igen (menu_load) */
    if (!front_demos) go(S_PREVIEW);
    else if (done) {
        ++demo_level;
        demo_page();
    } else {
        front_demos = 0;
        go(S_MAIN);
    }
}

void front_open(int n)
{
    if (n == 254) demo_page();
    else if (n >= IS_DEMO) {
        preview((u8)(n & (IS_DEMO - 1)));
        front_demos = 2;
        demo_wait = DEMO_WAIT;
    } else if (n >= PRACTICE) {        /* foerst evnerne, saa banen */
        direct = (u8)n;
        go(S_SKILLS);
    } else if (n >= 0) preview((u8)n);
    else go(S_MAIN);
}

void front_result(uint8_t n, uint8_t saved, uint8_t total, int gold_loss)
{
    int lost = total - saved;
    level_no = n;
    tribe = (u8)(n / LEVELS);
    res_saved = saved > FULL ? FULL : saved;
    res_total = total;
    res_gold = gold_loss;
    res_medal = !saved ? 0 : lost <= gold_loss ? 3 : lost > total / 2 ? 1 : 2;
    /* gem resultatet, medmindre et tidligere reddede flere */
    if (res_medal) {
        snd((u8)(SND_MEDAL + res_medal - 1));
        if (res_saved >= SAVE->now.saved[n]) {
            SAVE->now.saved[n] = res_saved;
            SAVE->now.medal[n] = res_medal;
        }
        store();
    }
    res_complete = (u8)(done(tribe) == LEVELS);
    go(S_RESULT);
    front_silent = 1;
}

static void notice(u8 n)
{
    patch((u16)(E_NOTICE + n), 0, 0);
}

/* Et klik, som front.rs: click. Returnerer en bane, der skal spilles, eller -1. */
static int click(u16 x, u8 y)
{
    u8 lev = (u8)(level_no % LEVELS);
    switch (screen) {
    case S_MAIN:
        if ((x == 0 || x == 319) && (y == 0 || y == 199)) {
            /* de fire hjoerner aabner alle baner */
            corners |= (u8)(1 << ((x > 0) + 2 * (y > 0)));
            if (corners == 15) {
                corners = 0;
                SAVE->all_open = 1;
                snd(SND_CHEAT);
                store();
            }
            return -1;
        }
        if (y >= 142 && y < 164) {
            if (x < 68) go(S_MAP);
            else if (x >= 122 && x < 190) preview(next_of(tribe));
            else if (x >= 248) {
                if (!SAVE->has_kept) {
                    front_silent = 1;
                    notice(N_NOSAVE);
                    return -1;
                } else {
                    memcpy(&SAVE->now, &SAVE->kept, sizeof SAVE->now);
                    notice(store() ? N_LOADED : N_SAVEFAIL);
                }
            } else return -1;
        } else if (y >= 176) {
            if (x >= 106 && x < 206) {
                memset(chosen, 0, sizeof chosen);
                slot = direct = 0;
                go(S_SKILLS);
            }
            else if (x >= 248) {
                memcpy(&SAVE->kept, &SAVE->now, sizeof SAVE->now);
                SAVE->has_kept = 1;
                notice(store() ? N_SAVED : N_SAVEFAIL);
            } else return -1;
        } else return -1;
        break;
    case S_MAP:
        preview(next_of(tribe_under(x, y)));
        break;
    case S_PREVIEW:
        if (y >= 0x7a && y <= 0x9a && x >= 0x98 && x < 0xb8) {
            if (lev) preview((u8)(level_no - 1));
            return -1;
        }
        if (y >= 0x7a && y <= 0x9a && x >= 0x118 && x <= 0x138) {
            if (lev != LEVELS - 1 && level_open((u8)(level_no + 1)))
                preview((u8)(level_no + 1));
            return -1;
        }
        snd(SND_MENU);
        hand(128);
        return level_no;
    case S_SKILLS:
        choose(x, y);
        if (screen == S_TRIBE && direct) {
            lev = direct;
            direct = 0;
            return lev;
        }
        return -1;
    case S_TRIBE:
        if (y < 0xa8) return -1;
        snd(SND_MENU);
        hand(128);
        return PRACTICE + (u8)(x >> 4) / 5;     /* x / 80 uden 16 bit division */
    default:
        if (y < 0x98 || y > 0xb8) return -1;
        if (!res_saved) {
            if (x >= 0x40 && x < 0x80) preview(level_no);
            else if (x >= 0xc0 && x <= 0x100) go(S_MAIN);
            else return -1;
        } else if (x >= 0x20 && x < 0x60) {
            /* efter sidste bane viser kortet talismanen */
            if (res_complete || lev == LEVELS - 1) {
                go(S_MAP);
                if (res_complete) scene = SCENE_AWARD;
            }
            else preview((u8)(level_no + 1));
        } else if (x >= 0x80 && x < 0xc0) preview(level_no);
        else if (x >= 0xe0 && x <= 0x120) go(S_MAIN);
        else return -1;
        break;
    }
    front_silent = 1;
    snd(SND_MENU);
    return -1;
}

/* Spiller en scene (intro/), der ligger dér, hvor indlaeseren ogsaa hoerer til. */
static u8 play_scene(u16 group, u8 what)
{
#ifdef AUTOTEST                 /* proeven kommer aldrig hertil, og dens program er stoerre */
    (void)group, (void)what;
    return 0;
#else
    u8 own = front_palettes(), next = 0;
    loader_in();
    if (load_scene(group, own)) {
        while (!outside()) ;
        P8(0xD011) = 0x0B;      /* startstykket, som laegger afspilleren paa plads, bruger bitmap A */
        start_in();
        intro_in();
        turbo(0);               /* afspilleren regner med 1 MHz */
        next = intro_run(own ? (u8)(what | 0x80) : what);
        turbo(1);
        front_show();
    }
    events_clear();             /* klik, mens der blev hentet, gaelder ikke kortet */
    redraw = 1;
    return next;
#endif
}

/* Kaldes, mens en scene er paa vej: tryk paa kortet gaelder ikke. */
static void scenes(u8 frames)
{
    if (scene == SCENE_AWARD) {
        scene_wait = 150;
        scene = play_scene(G_AWARD, tribe);
    } else if (scene_wait > frames) scene_wait -= frames;
    else {
        play_scene(scene == SCENE_END ? G_SLUT : G_AWARD, TRIBES);
        scene = 0;
    }
}

int front_tick(uint16_t held, uint16_t pressed, uint8_t frames)
{
    int play = -1;
    u8 news = 0;
    cur_top = screen == S_PREVIEW ? 64 : 0;
    if (cury < cur_top) cury = cur_top;

    if (scene) scenes(frames);
    else if (redraw) ;
    else if (front_demos) {
        if (demo_wait > frames) demo_wait -= frames;
        else {
            play = demo_there(level_no) ? level_no | IS_DEMO : -1;
            front_demos &= 1;
        }
        if (pressed) {
            play = -1;
            if (front_demos == 1) go(S_MAIN);
            front_demos = 0;
        }
    } else if (pressed & IN_DEMO) {
        if (screen == S_MAIN) demo_page();
        else if (screen == S_PREVIEW && demo_there(level_no)) play = level_no | IS_DEMO;
        if (play >= 0) hand(128);
    } else {
        /* hoejre museknap (og mellemrum) virker ogsaa som tilbage */
        if ((pressed & (IN_MENU | IN_PAUSE)) && screen != S_MAIN) {
            snd(SND_MENU);
            go(S_MAIN);
        }
        else if ((pressed & IN_AGAIN) && screen == S_RESULT) play = level_no;
        else if (pressed & IN_FIRE) play = click(click_x, click_y);
    }
    if (redraw && scene != SCENE_AWARD) {   /* talismanen kommer foer kortet */
        news = 1;
        events_clear();
        step = clock = 0;
        hover = 0;
        spr_x8 = 0;
        spr_on = 1;
        P8(0xD015) = 3;
        switch (screen) {
        case S_MAIN:
            load_screen(E_MAIN);
            break;
        case S_MAP:
            open_map();
            use_palette(1);
            break;
        case S_PREVIEW:
            if (cury < 64) cury = 64;
            draw_preview();
            break;
        case S_SKILLS:
            load_screen(E_PRACTICE);
            break;
        case S_TRIBE:
            load_screen(E_PRACTICE_TRIBE);
            break;
        default:
            draw_result();
            break;
        }
        if (screen != S_MAP) {
            use_palette(screen == S_MAIN ? 0 : 2);
            flip();
            side = front_hidden ^ 1;    /* resten tegnes i det viste billede */
        }
        hand(0);
        if (screen == S_MAIN && no_data) notice(N_NODATA_MAIN);
    } else if (play < 0) {
        clock += frames;
        if (screen == S_PREVIEW) {
            if (clock >= 4) {
                clock &= 3;
                step = (step + 1) & 7;
                walk();
            }
        } else if (screen == S_RESULT && res_saved && step < 20 && clock >= 3) {
            clock = 0;
            ++step;
            patch((u16)(E_PODIUM + res_medal - 1), step, 0);
        }
    }
    if (screen == S_MAP && play < 0 && scene != SCENE_AWARD) draw_map(frames);
    if (news) {
        events_clear();
        redraw = 0;             /* nu ses skaermen, og tryk gaelder den (proeverne venter paa det) */
    }
    if (screen == S_SKILLS) {
        u16 x = (u16)(slot * 32 + 56);
        u8 id = skill_under();
        if (id != hover) {
            hover = id;
            patch(E_SKILL_NAMES, id, 0);
        }
        P8(0xD004) = (u8)x;
        P8(0xD006) = (u8)(x + 8);
        spr_x8 = (u8)((slot == 7 ? 4 : 0) | (slot >= 6 ? 8 : 0));
        P8(0xD015) = 15;
    }
    if (play >= 0) use_palette(255);    /* slukker ogsaa skaermen; saa front_colours */
    pointer_place();            /* mellem billederne flytter irq.s haanden med musen */
    return play;
}

/* Kaldes fra main.c, naar banen ikke findes (uden Command Interface). */
void front_no_data(void)
{
    front_show();
    front_demos = 0;
    go(screen == S_TRIBE ? S_MAIN : S_PREVIEW);
    no_data = 1;
}

uint8_t front_palettes(void) { return set_base != 0; }

uint8_t front_init(void)
{
    static u8 head[8];
    at = FRONT_DATA;
    PULL(head, 8);
    if (memcmp(head, "L2FE", 4)) return 0;
    palette_init();
    /* filen gaar forud for det, der ligger i REU'en */
    loader_in();
    if (!load_save(SAVE, sizeof *SAVE)) {
        at = FRONT_SAVE;
        dma(0x91, SAVE, sizeof *SAVE);
    }
    if (memcmp(SAVE->magic, "L2S1", 4)) {
        memset(SAVE, 0, sizeof *SAVE);
        memcpy(SAVE->magic, "L2S1", 4);
    }
    return 1;
}

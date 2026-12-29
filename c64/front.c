/* Menuerne uden for banerne. Skaermbillederne er tegnet af pc'ens kode og regnet om
   til C64'ens bitmap (crates/l2-app/examples/c64-front.rs): hovedmenu og kort i
   multicolour, forhaandsvisning og resultat i hires, saa teksten kan laeses. Her hentes
   de fra REU'en, der laegges lapper paa (tal, medalje, pil, tekst), og paa stammekortet
   laegges talismanens stykker oven i kortet, saa de passer til fremgangen.

   Skaerm A og B er de samme som spillets (view.c), saa et skift sker uden flimmer.
   Farveram er der kun eet af: hver skaerms ligger i REU'en og hentes ind, naar den vises.
   Fremgangen ligger i $8880 (link.ld: .bss.gap), for den skal overleve spillet.
   Kortets buffere ($C500-$C7FF) deler plads med stammens overlay, som foerst
   hentes ved banestart. */
#include <stdint.h>
#include <string.h>
#include "reu.h"
#include "uci.h"
#include "load.h"
#include "front.h"
#include "intro/intro.h"

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;

#define P8(a) (*(volatile u8 *)(a))

extern volatile u8 sfx, mouse_moved, mouse_click, spr_on, cury;
extern volatile u16 curx;

/* numrene i front.bin, som i c64-front.rs */
#define E_MAIN 0
#define E_NOTICE 1
#define N_PRACTICE 0
#define N_NOSAVE 1
#define N_SAVED 2
#define N_LOADED 3
#define N_NODATA 4
#define N_SAVEFAIL 6
#define E_MAP 8
#define E_MAP_DATA 9
#define E_MAP_PIXELS 10
#define E_RESULT_NONE 23
#define E_RESULT 24
#define E_SAVED 52
#define E_POINTER 112
#define E_PREVIEW 120
#define E_LEVEL_PATCH 240
#define E_COUNT 840
#define E_PALETTES 1560         /* kun i andet saet: menu, kort, sider a 48 byte */
#define ENTRIES 1561

#define TRIBES 12
#define LEVELS 10
#define FULL 60

/* ---------- buffere ---------- */
#define DIST ((u8 (*)[16])0xC500)
#define CELL ((u8 *)0xC600)     /* een celle i C64-farver */
#define ROW ((u8 *)0xC640)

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

static u8 screen, redraw;
static u8 tribe, level_no;      /* banen paa forhaandsvisningen */
static u8 res_saved, res_medal, res_total, res_complete;
static int res_gold;
static u8 front_hidden;         /* 0 = tegn i A, 1 = tegn i B */
static u8 hover;                /* stammen, kortet viser navnet paa */
static u8 look[2][2];           /* skaerm A og B: baggrund og $D016 */
static u8 corners, speed, no_data;
/* Scenerne efter "Award me!" paa resultatsiden, som originalen ($dc2e): talismanen, kortet, og er
   alle baner klaret, tre sekunder senere beskeden (1) eller, med guld og mindst 30 overalt,
   slutningen (2). Hvilken giver talismanens afspiller (intro/award.c). */
#define SCENE_END 2
#define SCENE_AWARD 3
static u8 scene, scene_wait;

static const u16 bitmap_at[2] = { 0xA000u, 0xE000u };
static const u16 screen_at[2] = { 0x8C00u, 0xC000u };
static const u16 sprite_at[2] = { 0x8800u, 0xC400u };

__attribute__((noinline)) static void chunk(u8 cmd, unsigned c64, u32 addr, u16 len)
{
    reu_cmd = cmd;
    reu_c64 = c64;
    reu_addr[0] = (u8)addr;
    reu_addr[1] = (u8)(addr >> 8);
    reu_addr[2] = (u8)(addr >> 16);
    reu_len = len;
    reu_transfer();
}

/* REU'ens adresse taeller kun inden for 512 KB (som i den oprindelige REU, og i VICE):
   en overfoersel over en graense deles. */
__attribute__((noinline)) static void dma(u8 cmd, const void *c64, u32 addr, u16 len)
{
    u32 left = 0x80000ul - (addr & 0x7fffful);
    if (len > left) {
        chunk(cmd, (unsigned)c64, addr, (u16)left);
        c64 = (const u8 *)c64 + (u16)left;
        addr += left;
        len -= (u16)left;
    }
    chunk(cmd, (unsigned)c64, addr, len);
}
/* Skaermbillederne hentes efter behov, i stykker paa 32 KB (load.c). */
static u8 have(u16 block) { return loaded_front[(u8)block >> 3] & (u8)(1 << (block & 7)); }

__attribute__((noinline)) static void get(const void *c64, u32 addr, u16 len)
{
    if (addr >= FRONT_DATA && addr < FRONT_DATA + 0x400000ul) {
        u32 at = addr - FRONT_DATA;
        if (!have((u16)(at >> 15)) || !have((u16)((at + len - 1) >> 15))) {
            loader_in();
            front_need(addr, len);
        }
    }
    dma(0x91, c64, addr, len);
}
#define FETCH(to, from, len) get((const void *)(to), from, len)
#define STASH(from, to, len) dma(0x90, from, to, len)
#define COLOR(ab) (FRONT_COLOR + (u16)(ab) * 1024u)

static u16 set_base;            /* 0 = billeder til Colodore, ENTRIES = egne paletter */

__attribute__((noinline)) static u32 entry(u16 n)
{
    static u8 b[4];
    n += set_base;
    FETCH(b, FRONT_DATA + 16 + (u32)n * 4, 4);
    return FRONT_DATA + (b[0] | (u32)b[1] << 8 | (u32)b[2] << 16);
}

/* ---------- egne paletter ---------- */
/* C64 Ultimate og Ultimate 64 kan skifte de 16 farver (Command Interface, maal 4:
   $51 laes, $52 saet, $54 standard). Ellers bliver set_base 0, og intet skiftes. */
static u8 pals[3][48];          /* menu, kort, sider */
static u8 machine[48];          /* maskinens egne farver: saettes under banerne */
static u8 pal_now = 255;        /* den palet, der er sat; 255 = maskinens */
static u8 cmd[50];

static u8 palette_command(u8 op, const u8 *rgb, u8 *reply)
{
    u8 speed_was = P8(0xD031), status;
    cmd[0] = 4;
    cmd[1] = op;
    if (rgb) memcpy(cmd + 2, rgb, 48);
    P8(0xD031) = 0;             /* uci.c taeller sin ventetid ved 1 MHz */
    status = uci_command(cmd, rgb ? 50 : 2, reply, reply ? 49 : 0);
    P8(0xD031) = speed_was;
    return status;
}

/* Skaermen slukkes, til det naeste billede er sat: ellers ses det gamle i de nye farver.
   Slukningen virker foerst fra naeste billede, derfor ventes der to gange. */
static void blank(void)
{
    u8 i;
    P8(0xD011) = 0x2B;
    for (i = 0; i < 2; ++i) {
        while (P8(0xD012) == 251) ;
        while (P8(0xD012) != 251) ;
    }
}

static void use_palette(u8 n)
{
    if (!set_base || n == pal_now) return;
    blank();
    palette_command(0x52, n == 255 ? machine : pals[n], 0);
    pal_now = n;
}

static void palette_init(void)
{
    static u8 now[49];
    u8 i;
    u32 at;
    if (!uci_present() || palette_command(0x51, 0, now)) return;
    set_base = ENTRIES;
    at = entry(E_PALETTES);
    for (i = 0; i < 3; ++i) FETCH(pals[i], at + i * 48u, 48);
    /* blev maskinen nulstillet i en menu, staar vores palet der endnu */
    for (i = 0; i < 3; ++i)
        if (!memcmp(now, pals[i], 48)) {
            palette_command(0x54, 0, 0);
            palette_command(0x51, 0, now);
            break;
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
    u8 t = total_of(n);
    return t ? t : FULL;
}

/* Skriver fremgangen til REU'en og til lemmings2.sav i datamappen. */
static u8 store(void)
{
    STASH(SAVE, FRONT_SAVE, sizeof *SAVE);
    loader_in();
    return save_file(SAVE, sizeof *SAVE);
}

/* ---------- skaermen ---------- */
static void load_screen(u16 n)
{
    u32 at = entry(n), to = COLOR(front_hidden);
    u16 left;
    FETCH(bitmap_at[front_hidden], at, 8000);
    FETCH(screen_at[front_hidden], at + 8000, 1000);
    FETCH(look[front_hidden], at + 10000, 2);
    for (at += 9000, left = 1000; left; at += 64, to += 64) {
        u8 len = left > 64 ? 64 : (u8)left;
        FETCH(ROW, at, len);
        STASH(ROW, to, len);
        left -= len;
    }
}

/* En lap: x, y, bredde, hoejde (celler), bitmap raekke for raekke, skaermfarver,
   farveram. Er skaerm ab den viste, skrives farverne direkte. */
static void patch(u16 n, u8 ab)
{
    static u8 h[4];
    u32 at = entry(n);
    u16 o, w8;
    u8 r;
    FETCH(h, at, 4);
    if (!h[2]) return;
    at += 4;
    w8 = (u16)h[2] * 8;
    o = (u16)h[1] * 40 + h[0];
    for (r = 0; r < h[3]; ++r, at += w8)
        FETCH(bitmap_at[ab] + o * 8 + (u16)r * 320, at, w8);
    for (r = 0; r < h[3]; ++r, at += h[2])
        FETCH(screen_at[ab] + o + (u16)r * 40, at, h[2]);
    for (r = 0; r < h[3]; ++r, at += h[2]) {
        u16 c = o + (u16)r * 40;
        if (ab != front_hidden) {
            FETCH(0xD800u + c, at, h[2]);
        } else {
            FETCH(ROW, at, h[2]);
            STASH(ROW, COLOR(ab) + c, h[2]);
        }
    }
}

/* Viser det tegnede billede. */
static void flip(void)
{
    u8 ab = front_hidden;
    while (P8(0xD012) != 251) ;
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
    FETCH(0xD800u, COLOR(ab), 1000);
    front_hidden ^= 1;
}

/* ---------- stammekortet ---------- */
/* Stemplerne ligger paa tegnceller (c64-front.rs). */
struct stamp {
    u8 x, y, w, h;
    u8 off[3], tribe;
};
#define RECORDS (256 + 1000)
#define NAMES (TRIBES * (LEVELS + 1))
static struct stamp shown[TRIBES + 1];  /* stykkerne, som de staar nu, og navnet */
static u8 touched[125];                 /* et bit pr. celle */
static u32 map_data;

static void record(struct stamp *s, u8 n)
{
    FETCH(s, map_data + RECORDS + (u16)n * 8, 8);
}

static void touch(const struct stamp *s)
{
    u8 r, i;
    u16 c = (u16)s->y * 40 + s->x;
    for (r = 0; r < s->h; ++r, c += 40)
        for (i = 0; i < s->w; ++i)
            touched[(c + i) >> 3] |= (u8)(1 << ((c + i) & 7));
}

/* Cellen i C64-farver (32 punkter) bliver til multicolour: baggrunden og cellens tre
   hyppigste andre farver. Stykkernes og navnets punkter taeller fire gange, saa de ses. */
static void cell_out(u16 c, u8 ab, u32 stuck)
{
    u8 count[16], code[16], set[4], n, i, k;
    u8 *bits = (u8 *)(bitmap_at[ab] + c * 8);
    memset(count, 0, sizeof count);
    for (i = 0; i < 32; ++i, stuck >>= 1) count[CELL[i]] += (stuck & 1) ? 4 : 1;
    set[0] = look[ab][0];
    count[set[0]] = 0;
    for (n = 1; n < 4; ++n) {
        u8 m = 0;
        for (i = 1; i < 16; ++i)
            if (count[i] > count[m]) m = i;
        set[n] = count[m] ? m : set[0];
        count[m] = 0;
    }
    for (i = 0; i < 16; ++i) {
        u8 best = 0;
        for (k = 1; k < 4; ++k)
            if (DIST[i][set[k]] < DIST[i][set[best]]) best = k;
        code[i] = best;
    }
    for (i = 0; i < 32; i += 4)
        *bits++ = (u8)(code[CELL[i]] << 6 | code[CELL[i + 1]] << 4 | code[CELL[i + 2]] << 2 | code[CELL[i + 3]]);
    P8(screen_at[ab] + c) = (u8)(set[1] << 4 | set[2]);
    if (ab != front_hidden) P8(0xD800u + c) = set[3];
    else STASH(&set[3], COLOR(ab) + c, 1);
}

/* Tegner de markerede celler: kortet, stykkerne og navnet. */
static void compose(u8 ab)
{
    u32 ground = entry(E_MAP_PIXELS);
    u16 c = 0;
    u8 cx, cy, i, k;
    for (cy = 0; cy < 25; ++cy)
        for (cx = 0; cx < 40; ++cx, ++c) {
            u32 row, stuck = 0;
            if (!(touched[c >> 3] & (1 << (c & 7)))) continue;
            row = ground + cy * 1280u + (u16)cx * 4;
            for (i = 0; i < 32; i += 4, row += 160)
                FETCH(CELL + i, row, 4);
            for (k = 0; k <= TRIBES; ++k) {
                const struct stamp *s = &shown[k];
                u8 u = (u8)(cx - s->x), v = (u8)(cy - s->y);
                if (u >= s->w || v >= s->h) continue;
                FETCH(ROW, map_data + (s->off[0] | (u16)s->off[1] << 8 | (u32)s->off[2] << 16)
                      + (u16)(v * s->w + u) * 32u, 32);
                for (i = 0; i < 32; ++i)
                    if (ROW[i] != 255) {
                        CELL[i] = ROW[i];
                        stuck |= (u32)1 << i;
                    }
            }
            cell_out(c, ab, stuck);
        }
}

static u8 tribe_under(u16 x, u8 y)
{
    static u8 t;
    FETCH(&t, map_data + 256 + (u16)(y / 8) * 40 + x / 8, 1);
    return t;
}

static void draw_map(void)
{
    u8 i;
    FETCH(DIST, map_data, 256);
    hover = tribe_under(curx, cury);
    load_screen(E_MAP);
    memset(touched, 0, sizeof touched);
    for (i = 0; i < TRIBES; ++i) {
        record(&shown[i], (u8)(i * (LEVELS + 1)));
        record(&shown[i], (u8)(i * (LEVELS + 1) + done(shown[i].tribe)));
        touch(&shown[i]);
    }
    record(&shown[TRIBES], (u8)(NAMES + hover));
    touch(&shown[TRIBES]);
    compose(front_hidden);
}

/* Markoeren er flyttet til en anden stamme: kun navneskiltet tegnes om. */
static void rename_map(u8 t)
{
    hover = t;
    record(&shown[TRIBES], (u8)(NAMES + t));
    memset(touched, 0, sizeof touched);
    touch(&shown[TRIBES]);
    compose(front_hidden ^ 1);
}

/* ---------- forhaandsvisning og resultat ---------- */
static void draw_preview(void)
{
    u8 n = level_no;
    load_screen(E_PREVIEW + n);
    patch((u16)(E_COUNT + tribe * FULL + front_total(n) - 1), front_hidden);
    if (SAVE->now.medal[n])
        patch((u16)(E_LEVEL_PATCH + n * 5 + SAVE->now.medal[n] - 1), front_hidden);
    if (n % LEVELS != LEVELS - 1 && level_open((u8)(n + 1)))
        patch((u16)(E_LEVEL_PATCH + n * 5 + 3), front_hidden);
    if (no_data) patch(E_NOTICE + N_NODATA, front_hidden);
}

/* Programmets fjorten kommentarer (menus.rs: comment). */
static u8 comment(void)
{
    int lost = res_total - res_saved, d;
    if (res_medal == 3) return 14;
    if (res_medal == 2) {
        if (lost - res_gold < 7) return (u8)(14 - lost > 7 ? 14 - lost : 7);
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
    patch((u16)(E_SAVED + res_saved - 1), front_hidden);
}

static void pointer_place(void)
{
    u16 x = curx + 13;          /* som irq.s */
    P8(0xD000) = (u8)x;
    P8(0xD002) = (u8)x;
    P8(0xD010) = (x >> 8) ? 3 : 0;
    P8(0xD001) = (u8)(cury + 40);
    P8(0xD003) = (u8)(cury + 40);
}

void front_show(void)
{
    u32 at = entry(E_POINTER);
    u8 i;
    P8(0xD015) = 0;
    for (i = 0; i < 2; ++i) {
        FETCH(sprite_at[i], at, 128);
        P8(screen_at[i] + 0x3f8) = (u8)((sprite_at[i] & 0x3fff) >> 6);
        P8(screen_at[i] + 0x3f9) = (u8)(((sprite_at[i] & 0x3fff) >> 6) + 1);
    }
    P8(0xD027) = 1;             /* haanden hvid, omridset sort */
    P8(0xD028) = 0;
    P8(0xD017) = 0; P8(0xD01B) = 0; P8(0xD01C) = 0; P8(0xD01D) = 0;
    redraw = 1;
}

static void go(u8 to)
{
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

void front_open(int n)
{
    if (n >= 0) preview((u8)n);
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
        sfx = 4;
        if (res_saved >= SAVE->now.saved[n]) {
            SAVE->now.saved[n] = res_saved;
            SAVE->now.medal[n] = res_medal;
        }
        store();
    }
    res_complete = (u8)(done(tribe) == LEVELS);
    go(S_RESULT);
}

static void notice(u8 n)
{
    patch((u16)(E_NOTICE + n), front_hidden ^ 1);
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
                sfx = 2;
                store();
            }
            return -1;
        }
        if (y >= 142 && y < 164) {
            if (x < 68) go(S_MAP);
            else if (x >= 122 && x < 190) preview(next_of(tribe));
            else if (x >= 248) {
                if (!SAVE->has_kept) notice(N_NOSAVE);
                else {
                    memcpy(&SAVE->now, &SAVE->kept, sizeof SAVE->now);
                    notice(store() ? N_LOADED : N_SAVEFAIL);
                }
            } else return -1;
        } else if (y >= 176) {
            if (x >= 106 && x < 206) notice(N_PRACTICE);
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
        } else if (y >= 0x7a && y <= 0x9a && x >= 0x118 && x <= 0x138) {
            if (lev != LEVELS - 1 && level_open((u8)(level_no + 1)))
                preview((u8)(level_no + 1));
        } else {
            sfx = 1;
            return level_no;
        }
        break;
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
    sfx = 1;
    return -1;
}

/* Spiller en scene (intro/), der ligger dér, hvor indlaeseren ogsaa hoerer til. */
static u8 play_scene(u16 group, u8 what)
{
#ifdef AUTOTEST                 /* proeven kommer aldrig hertil, og dens program er stoerre */
    (void)group, (void)what;
    return 0;
#else
    u8 was = P8(0xD031), own = front_palettes(), next = 0;
    loader_in();
    if (load_scene(group, own)) {
        P8(0xD031) = 0;         /* afspilleren regner med 1 MHz */
        next = intro_run(own ? (u8)(what | 0x80) : what);
        P8(0xD031) = was;
        front_show();
    }
    mouse_click = 0;            /* klik, mens der blev hentet, gaelder ikke kortet */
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
    u8 i;
    /* joystick og taster: langsomt i starten, saa hurtigere */
    if (held & (IN_UP | IN_DOWN | IN_LEFT | IN_RIGHT)) {
        for (i = 0; i < frames; ++i) {
            u8 step;
            if (speed < 24) ++speed;
            step = (u8)(1 + speed / 6);
            if (held & IN_LEFT) curx = curx > step ? curx - step : 0;
            if (held & IN_RIGHT) curx = curx + step < 319 ? curx + step : 319;
            if (held & IN_UP) cury = cury > step ? cury - step : 0;
            if (held & IN_DOWN) cury = cury + step < 199 ? (u8)(cury + step) : 199;
        }
    } else speed = 0;
    mouse_moved = 0;
    if (screen == S_PREVIEW && cury < 64) cury = 64;

    if (scene) scenes(frames);
    else if (!redraw) {
        /* hoejre museknap (og mellemrum) virker ogsaa som tilbage */
        if ((pressed & (IN_MENU | IN_PAUSE)) && screen != S_MAIN) go(S_MAIN);
        else if ((pressed & IN_AGAIN) && screen == S_RESULT) play = level_no;
        else if (pressed & IN_FIRE) play = click(curx, cury);
        else if (screen == S_MAP) {
            u8 t = tribe_under(curx, cury);
            if (t != hover) rename_map(t);
        }
    }
    if (redraw && scene != SCENE_AWARD) {   /* talismanen kommer foer kortet */
        redraw = 0;
        switch (screen) {
        case S_MAIN:
            load_screen(E_MAIN);
            break;
        case S_MAP:
            draw_map();
            break;
        case S_PREVIEW:
            if (cury < 64) cury = 64;
            draw_preview();
            break;
        default:
            draw_result();
            break;
        }
        use_palette(screen == S_MAIN ? 0 : screen == S_MAP ? 1 : 2);
        flip();
    }
    if (play >= 0) use_palette(255);    /* banerne er regnet til de normale farver */
    pointer_place();
    spr_on = 1;                 /* irq.s flytter nu haanden med musen */
    P8(0xD015) = 3;
    return play;
}

/* Kaldes fra main.c, naar banen ikke findes (uden Command Interface). */
void front_no_data(void)
{
    front_show();
    go(S_PREVIEW);
    no_data = 1;
}

uint8_t front_palettes(void) { return set_base != 0; }

uint8_t front_init(void)
{
    static u8 head[8];
    FETCH(head, FRONT_DATA, 8);
    if (memcmp(head, "L2FE", 4)) return 0;
    palette_init();
    map_data = entry(E_MAP_DATA);
    /* filen gaar forud for det, der ligger i REU'en */
    loader_in();
    if (!load_save(SAVE, sizeof *SAVE)) FETCH(SAVE, FRONT_SAVE, sizeof *SAVE);
    if (memcmp(SAVE->magic, "L2S1", 4)) {
        memset(SAVE, 0, sizeof *SAVE);
        memcpy(SAVE->magic, "L2S1", 4);
    }
    return 1;
}

/* Effekterne paa skaermen: skud, eksplosioner, flammer, straaler, reb, ballon,
   faldskaerm, roeg, koelle, plask, draaber, lunten og stumperne (pc:
   level_view.rs og bobs i l2-sim). Alt udledes af figurernes og skuddenes
   tilstand; kun eksplosioner og skud i vandet melder sig selv (fx_add).

   Filen oversaettes uden LTO og ligger i sit eget stykke (link.ld: .fxov),
   der deler adresser med kernen: her maa intet kaldes i kernen ud over
   bob_draw, som ligger sidst i den. Det, der skal huskes fra billede til
   billede, staar i .fxstate (foerst i stykket), som gemmes i REU'en igen. */
#include <stdint.h>
#include "core.h"
#include "reu.h"
#include "fx.h"

typedef uint8_t u8;
typedef int8_t s8;
typedef uint16_t u16;

#define P8(a) (*(volatile u8 *)(a))
#define STATE __attribute__((section(".fxstate")))

#define R_OBJECTS 0x40000ul
#define R_LINKS 0x41000ul   /* 64 a 6 byte: adresse (to ord), art */
/* c64-gfx */
#define R_COLS 0x30004ul
#define R_ANIMHEAD 0x30c00ul
#define R_BITMAP 0x32000ul
#define R_SCREEN 0x3a000ul
#define R_XREC 0x54000ul
#define R_PROG 0x4a000ul    /* programmets $4000-$CFFF */
#define R_PATHS 0x53100ul   /* pc $386e6 */
#define R_ROPES 0x5a800ul
#define R_DROPS 0x5b000ul
#define R_FX 0x76800ul      /* common/c64fx.rs */
#define R_TILES (R_FX + 0x300)
#define R_PARTICLES (R_FX + 0x1400)

enum { SPEAR, SPINNER, BALL, BOMB, ROPE, SPLASH, BALLOON, POP, BOOM, FUSE, LASER, FLAME, CHUTE, JET, CLUB, CANNON };
#define TIMED 10
#define LEMS 100

struct image { u16 tile; u8 cols, rows; s8 dx, dy; u8 screen, frames; };
struct timed { u8 what, age; int x, y; };

extern u8 core_state[];
extern u8 fuses[];
extern u8 bob_frame[64], bob_x, bob_y, bob_page;
void bob_draw(void);

/* det, der huskes */
STATE static struct timed timed[TIMED];
STATE static u8 before[LEMS];
STATE static u8 clock;

/* tabellerne hentes hver gang */
static struct image images[16];
static u8 colour[16], plain[16];
static u8 bombs[32];
static u8 buf[256];
static u8 xr[16];
static int left, top;
static int gx, gy;          /* det, der tegnes: stedet i banen */
extern int view_cam_x, view_cam_y;  /* asm/tribe.s, saettes af view.c */
#define camx view_cam_x
#define camy view_cam_y

#include "viewinit.h"

#define NOINLINE __attribute__((noinline))

NOINLINE static void fetch(void *to, unsigned long from, u16 len)
{
    reu_cmd = 0x91;
    reu_c64 = (u16)to;
    reu_addr[0] = (u8)from;
    reu_addr[1] = (u8)(from >> 8);
    reu_addr[2] = (u8)(from >> 16);
    reu_len = len;
    reu_transfer();
}

NOINLINE static u16 word_be(const u8 *p) { return (u16)p[0] << 8 | p[1]; }

NOINLINE static void prog(u16 at, u8 len) { fetch(buf, R_PROG + (u16)(at - 0x4000), len); }

/* ---------- punkter ---------- */
/* et punkt i banens koordinater, farve v (1-3) */
NOINLINE static void dot(int x, int y)
{
    u8 v = colour[4];
    u16 at;
    u8 shift, port;
    volatile u8 *p;
    x -= left;
    y -= top;
    if ((u16)x >= 320 || (u16)y >= 160) return;
    x >>= 1;
    at = (u16)((u8)y >> 3) * 320 + (u16)((u8)x >> 2) * 8 + ((u8)y & 7);
    shift = (u8)((3 - ((u8)x & 3)) * 2);
    p = (volatile u8 *)(((u16)bob_page << 8) + at);
    __asm__ volatile("sei");
    port = P8(1);
    P8(1) = 0x34;           /* bitmappen ligger under BASIC/KERNAL */
    *p = (u8)((*p & ~(3 << shift)) | (v << shift));
    P8(1) = port;
    __asm__ volatile("cli");
}

/* ---------- billeder ---------- */
/* egne farver i feltets tomme celler: skaermen hentes forfra hvert billede */
NOINLINE static void paint(u8 cx, u8 cy, u8 screen)
{
    volatile u8 *s, *b;
    u8 i, port, v = 0;
    if (cx >= 40 || cy >= 20) return;
    s = (volatile u8 *)((bob_page == 0xa0 ? 0x8c00u : 0xc000u) + (u16)cy * 40 + cx);
    if (*s == screen) return;
    b = (volatile u8 *)(((u16)bob_page << 8) + (u16)cy * 320 + (u16)cx * 8);
    __asm__ volatile("sei");
    port = P8(1);
    P8(1) = 0x34;
    for (i = 0; i < 8; ++i) v |= b[i];
    P8(1) = port;
    __asm__ volatile("cli");
    if (!v) *s = screen;
}

/* billede frame af effekt id med pc'ens bob-sted (gx + dx, gy + dy) */
NOINLINE static void draw(u8 id, u8 frame, s8 dx, s8 dy)
{
    static struct image e;
    static u16 tile;
    static int tx, ty, bx;
    static u8 r, c, i;
    e = images[id];
    if (!e.cols) return;
    if (frame >= e.frames) frame = (u8)(e.frames - 1);
    tile = e.tile + (u16)frame * (u8)(e.cols * e.rows);
    bx = (gx + dx + e.dx - left) >> 1;
    ty = gy + dy + e.dy - top;
    for (r = e.rows; r; --r, ty += 21)
        for (c = e.cols, tx = bx; c; --c, tx += 12, ++tile) {
            if (tx <= -12 || tx >= 160 || ty <= -21 || ty >= 160) continue;
            fetch(bob_frame, R_TILES + (unsigned long)tile * 64, 64);
            if (e.screen)
                for (i = 0; i < 63; ++i)
                    if (bob_frame[i]) {
                        u8 col = (u8)((tx + (i % 3) * 4 + 4) >> 2), row = (u8)((ty + i / 3) >> 3);
                        /* uden for billedet: paint siger nej */
                        paint((u8)(col - 1), row, e.screen);
                        if (tx & 3) paint(col, row, e.screen);
                    }
            bob_x = (u8)tx;
            bob_y = (u8)ty;
            bob_draw();
        }
}

/* ---------- prikkede kurver (pc path, $1c0a) ---------- */
NOINLINE static void path(int x, int y, unsigned long table, u8 i, u8 left_way, u8 n)
{
    static const s8 dx[8] = { 0, 1, 1, 1, 0, -1, -1, -1 }, dy[8] = { -1, -1, 0, 1, 1, 1, 0, -1 };
    u8 k, code, c;
    u16 off;
    fetch(buf, table + (u16)i * 2, 2);
    off = word_be(buf);
    fetch(buf, table + off, 131);
    if (!n) n = buf[0];
    x += left_way ? -(s8)buf[1] : (s8)buf[1];
    y += (s8)buf[2];
    for (k = 0; ; ++k) {
        dot(x, y);
        if (!--n) return;
        code = buf[3 + (k >> 1)];
        code = (k & 1) ? (u8)(code & 15) : (u8)(code >> 4);
        if (left_way) code = (u8)((code + 8) & 15);
        c = code < 8 ? code : (u8)((16 - code) & 7);
        x += dx[c];
        y += dy[c];
    }
}

/* ---------- skud, reb og draaber ---------- */
static void shots(void)
{
    /* art -> effekt og hvor langt billedet staar fra skuddet */
    static const u8 image[5] = { SPINNER, BALL, BOMB, SPEAR, ROPE };
    static const s8 off[5] = { -7, 0, -1, -7, -7 };
    const u8 *p = (const u8 *)fx_shots;
    u8 i, dir, type;
    for (i = 0; i < 6; ++i, p += 32) {
        type = p[30];
        if (!p[26]) continue;
        fx_live = 1;
        if (p[28] == 5 || type > 4 || (type < 2 && p[26] == 1)) continue; /* holdt: lemmings() */
        dir = p[24] & 31;
        if (type == 0) dir &= 15;
        else if (type == 1) dir &= 3;
        else if (type == 2) dir = bombs[dir];
        gx = *(const int *)p;
        gy = *(const int *)(p + 2);
        draw(image[type], dir, off[type], off[type]);
    }
}

static void ropes(void)
{
    const u8 *r = (const u8 *)fx_ropes;     /* r_used[4], r_n[4] */
    u8 i, k, n;
    for (i = 0; i < 4; ++i) {
        n = r[4 + i];
        if (!r[i] || !n) continue;      /* 0 byte er 64 KB for REU'en */
        if (n > 64) n = 64;
        fetch(buf, R_ROPES + (u16)i * 256, (u16)n * 4);
        for (k = 0; k < n; ++k)
            dot(*(int *)&buf[k * 4], *(int *)&buf[k * 4 + 2]);
    }
}

static void drops(void)
{
    const u8 *count = (const u8 *)fx_pour;
    u8 s, i, k, n;
    for (s = 0; s < 4; ++s) {
        n = count[s];
        if (n > 80) n = 80;
        if (n) fx_live = 1;
        for (i = 0; i < n; i += 32) {
            u8 m = (u8)(n - i < 32 ? n - i : 32);
            fetch(buf, R_DROPS + (u16)s * 640 + (u16)i * 8, (u16)m * 8);
            for (k = 0; k < m; ++k) {
                int x = *(int *)&buf[k * 8];
                if (x) dot(x, *(int *)&buf[k * 8 + 2]);
            }
        }
    }
}

/* lunten over en kanon, der venter (pc run_objects, link-art 1) */
static void cannons(void)
{
    static u16 link[3], rec[7], part[4];
    static u16 last;
    u8 i;
    last = 0;
    for (i = 0; i < 64; ++i) {
        fetch(link, R_LINKS + (u16)i * 6, 6);
        if (link[2] != 1 || link[1] == last) continue;
        last = link[1];
        link[1] -= 0xa8fc;                      /* OBJECTS */
        fetch(rec, R_OBJECTS + link[1], sizeof rec);
        if (!rec[6]) continue;                  /* +$c: skudt efter; +$a: ventetid */
        fetch(part, R_OBJECTS + link[1] + 0x16 + (u16)((rec[0] - 1) * 8), 8);
        if (part[3]) continue;                  /* den skyder */
        gx = (int)part[0] + 1;
        gy = (int)part[1] + 14;
        draw(CANNON, rec[5] & 7, 0, 0);
    }
}

/* ---------- det, der varer lidt ---------- */
NOINLINE static void start(u8 what, int x, int y)
{
    u8 i, old = 0;
    for (i = 0; i < TIMED; ++i) {
        if (!timed[i].what) break;
        if (timed[i].age > timed[old].age) old = i;
    }
    if (i == TIMED) i = old;
    timed[i].what = (u8)(what + 1);
    timed[i].age = what == SPLASH;      /* pc'en taeller plasket, foer det vises */
    timed[i].x = x;
    timed[i].y = y;
}

NOINLINE static void stash(const void *from, unsigned long to, u16 len)
{
    reu_c64 = (u16)from;
    reu_addr[0] = (u8)to;
    reu_addr[1] = (u8)(to >> 8);
    reu_addr[2] = (u8)(to >> 16);
    reu_len = len;
    reu_cmd = 0x90;
    reu_transfer();
}

/* Et objekts stille dele er tilbage paa billede 0: pc'en tegner felterne ind i
   jorden (advance, animate_part), saa gravet jord gror ud. anim.s viser
   banebilledet ved billede 0, saa felterne laegges ind i det (tabellen: anim.s). */
static void ground(u16 object)
{
    static u8 h[10], e[10];
    static u16 size[2], blob;
    u8 cols, i;
    unsigned long at;
    fetch(h, R_ANIMHEAD, sizeof h);
    fetch(size, R_OBJECTS + object, 4);         /* antal dele, laengde */
    fetch(&cols, R_COLS, 1);
    at = h[6] | (u16)h[7] << 8 | (unsigned long)h[8] << 16;
    for (i = h[4]; i; --i, at += 10) {
        u16 cell;
        fetch(e, at, 10);
        if (e[1] == 0xff || e[2] != 1 || (u16)(*(u16 *)&e[6] - object) >= size[1]) continue;
        fetch(&blob, (unsigned long)h[9] << 16 | *(u16 *)&e[8], 2);
        fetch(buf, (unsigned long)h[5] << 16 | blob, 18);
        cell = (u16)e[1] * cols + e[0];
        stash(buf, R_BITMAP + (unsigned long)cell * 8, 16);
        stash(buf + 16, R_SCREEN + cell, 2);
    }
}

static void events(void)
{
    u8 i, passed = (u8)(fx_clock - clock);
    clock = fx_clock;
    for (i = 0; i < TIMED; ++i) {
        u8 what = (u8)(timed[i].what - 1);
        /* pc'en viser eksplosion og knald i eet trin */
        u8 life = what == SPLASH ? 8 : 1;
        if (!timed[i].what) continue;
        if (passed >= life || (timed[i].age += passed) >= life) timed[i].what = 0;
    }
    for (i = 0; i < fx_count; ++i) {
        int x = (int)fx_x[i], y = (int)fx_y[i];
        /* stedet er stemplets hjoerne (eksplosion) eller skuddet (plask) */
        if (fx_type[i] == FX_TILE) ground((u16)x);
        else if (fx_type[i] == FX_EXPLODE) start(BOOM, x - 6, y - 5);
        else start(SPLASH, x - 7, (y & ~7) - 20);
    }
    fx_count = 0;
}

static void timed_draw(void)
{
    u8 i;
    for (i = 0; i < TIMED; ++i)
        if (timed[i].what) {
            fx_live = 1;
            u8 what = (u8)(timed[i].what - 1);
            gx = timed[i].x;
            gy = timed[i].y;
            draw(what, what == SPLASH ? timed[i].age : 0, 0, 0);
        }
}

/* ---------- figurerne ---------- */
/* stumperne fra en eksplosion i Classic ($11278) */
static void bits(int x, int y, u8 frame)
{
    static const u8 order[16] = { 4, 2, 6, 7, 8, 9, 10, 11, 8, 9, 10, 11, 12, 13, 14, 15 };
    u8 i;
    fetch(buf, R_PARTICLES + (u16)(frame - 0x10) * 160, 160);
    for (i = 0; i < 80; ++i)
        if (buf[i * 2] != 0x80) {
            colour[4] = plain[order[(0x4f - i) & 15]];
            dot(x + (s8)buf[i * 2], y + (s8)buf[i * 2 + 1]);
        }
}

/* figurens xrec til xr */
NOINLINE static void record(u8 i) { fetch(xr, R_XREC + (u16)i * 16, 16); }

static void lemmings(void)
{
    static const u8 *l;
    static u8 i, total, exploding, state, way, frame;
    static int x, y;
    l = lems;
    total = core_state[8];
    if (total > LEMS) total = LEMS;
    for (i = 0, exploding = 0; i < total; ++i, l += 16) {
        u8 was = before[i];
        state = l[6];
        way = l[5] & 0x80;
        frame = l[8];
        gx = x = *(const int *)l;
        gy = y = *(const int *)(l + 2);
        before[i] = state;
        /* en surfer eller kajak ligger der allerede: intet plask */
        if ((state == 0x5d || state == 0x0c) && was != 0x5d && was != 0x0c && was != 0x26 && was != 0x0b)
            start(SPLASH, x - 7, (y & ~7) - 20);
        if (state == 0x40 && was == 4) start(POP, x - 32, y - 64);
        /* uden for billedet: intet at tegne (straalen og ballonen rager op) */
        if (l[13] || x - left < -90 || x - left > 410) continue;
        if (fuses[i] && fuses[i] < 75) {     /* pc: vises fra det foerste trin, den braender */
            u8 hx, hy, dx = state == 0 ? 6 : state == 0x40 ? 4 : 0;
            if (tribe) {
                record(i);
                hx = xr[10];
                hy = xr[11];
            } else {
                fetch(xr, R_FX + 0x100 + (u16)state * 2, 2);
                hx = xr[0];
                hy = xr[1];
            }
            draw(FUSE, fuses[i] / 15, (s8)(hx - dx), (s8)(hy - 7));
        }
        if (state == 0x18) {
            if (frame == 0x10) draw(BOOM, 0, -13, -14);
            if (!tribe && frame >= 0x10 && frame < 0x45 && exploding < 8) {
                ++exploding;
                bits(x, y, frame);
            }
        }
        if (!tribe) continue;
        switch (state) {
        /* pc'ens skaerm, ballon og koelle kommer foerst i trinnet efter skiftet */
        case 0x28:
            if (was == state) draw(CHUTE, frame, -8, -20);
            break;
        case 4:
            if (was != state) break;
            prog((u16)(0x6194 + (u16)frame * 4), 4);
            gy = y - (int)word_be(buf + 2);
            draw(BALLOON, (u8)word_be(buf), -7, 0);
            break;
        case 0x10:          /* bolden og snurretoppen i haanden (pc throws) */
        case 0x1b: {
            s8 dx, dy;
            u8 ball = state == 0x10;
            if (!frame) break;
            record(i);
            if (xr[2]) {
                if (frame >= 13) break;
                prog((u16)(0x780c + (u16)frame * 4), 4);
                dx = (s8)buf[1];
                dy = (s8)(buf[3] - ball);
                dx = (s8)(way ? -dx - 5 : dx + 4);
                if (ball) dx -= 2;
            } else {        /* i tilloeb: fra foer de to skridt */
                if (frame >= 0x1a) break;
                dx = way ? 2 : -3;
                if (ball) dx -= 2;
                dy = -10;
            }
            if (ball) draw(BALL, 0, dx, dy);
            else draw(SPINNER, way ? 1 : 15, (s8)(dx - 7), (s8)(dy - 7));
            break;
        }
        case 0x0f:
            if (was != state) break;
            prog((u16)(0x8752 + (u16)frame * 2), 2);
            gx = x + (way ? -(s8)buf[0] : (s8)buf[0]);
            gy = y + (s8)buf[1];
            draw(CLUB, (u8)(frame + (way ? 32 : 0)), -8, -10);
            break;
        case 0x2b:
            record(i);
            draw(JET, xr[6] & 7, way ? -4 : -7, -2);
            break;
        case 0x24:
            record(i);
            if (xr[0]) draw(FLAME, (u8)((xr[0] & 3) + (way ? 4 : 0)), way ? -32 : 0, -12);
            break;
        case 0x17: {
            u8 k, n;
            record(i);
            n = xr[2];
            if (n > 12 || xr[3]) break;     /* xr[3]: endnu intet trin */
            gx = x + (s8)xr[10];
            gy = y - 17;
            for (k = 0; k <= n; ++k, gy -= 8)
                draw(LASER, xr[0] & 3, way ? -2 : 2, 0);
            break;
        }
        case 0x20: {        /* stangen: kurven fra v2a, v2c (pc vault) */
            u16 v28;
            record(i);
            v28 = *(u16 *)&xr[0];
            if (!v28 || v28 >= 0x1b8) break;
            prog((u16)(0x58d8 + v28 - 8 + 6), 2);
            path(*(int *)&xr[2], *(int *)&xr[4], R_PATHS, (u8)word_be(buf), way,
                 v28 < 0x80 ? (u8)(v28 >> 1) : 0);
            break;
        }
        case 0x1e:          /* skien */
        case 0x87: {
            u8 k = 5;
            if (state == 0x1e) {
                s8 vx;
                record(i);
                vx = (s8)xr[1];
                vx = (s8)((u8)(vx < 0 ? -vx : vx) >> 4);
                prog((u16)(0x4270 + (s8)(vx + ((s8)xr[0] / 16) * 6)), 1);
                k = buf[0];
            }
            path(x + (way ? 7 : -7), y - 8, R_FX + 0x100, k, way, 0);
            break;
        }
        }
    }
}

__attribute__((section(".text.fxentry"), used)) void fx_main(void)
{
    u8 i;
    if (fx_fresh == FX_START) {
        tables();
        cursor_shapes();
        return;
    }
    left = camx * 8;
    top = camy * 8;
    fetch(images, R_FX, sizeof images);
    fetch(colour, R_FX + 0x80, 16);
    fetch(plain, R_FX + 0x80, 16);
    fetch(bombs, R_FX + 0x90, 32);
    fx_live = 0;            /* skud, draaber og glimt saetter den igen */
    if (fx_fresh) {
        fx_fresh = 0;
        for (i = 0; i < TIMED; ++i) timed[i].what = 0;
        for (i = 0; i < LEMS; ++i) before[i] = 0;
        clock = fx_clock;
    }
    if (tribe) {
        if (fx_pour) drops();
        if (fx_ropes) ropes();
        if (images[CANNON].cols) cannons();
    }
    events();
    lemmings();
    if (tribe && fx_shots) shots();
    timed_draw();
}

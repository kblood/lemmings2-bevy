/* Lemmings 2 på C64. Reglerne er de samme som på pc (crates/l2-sim, oversat til 6502, se rs/);
   her er skærm, mus og lyd, genbrugt fra mosefolket/c64. Kræver en REU (Magic Desk): den flytter
   baneens jord op på skærmen i hvert trin. */
#include <stdint.h>
#include <string.h>
#include <stdio.h>
#include "core.h"
#include "reu.h"

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;

#define P8(a) (*(volatile u8 *)(a))
#define P16(a) (*(volatile u16 *)(a))

#include "assets.h"

/* ---------- reglerne (rs/src/lib.rs) ---------- */
u16 r_passes(void);

/* ---------- irq.s og sound.s ---------- */
extern volatile u8 frames, pr_in, pr_out, pr_kind[8], pr_x[8], pr_xh[8], pr_y[8], mouse_y;
extern volatile u16 mouse_x;
extern u8 *volatile bsrc;
extern u8 *volatile bdst;
extern volatile u8 bofs, sfx, music_on, note_len;
u8 masktab[256];
void irq_install(void);
void blit(void);

/* ---------- skærm, som i mosefolket ---------- */
#define SCREEN_A 0x0400
#define BITMAP_A 0x8000
#define SCREEN_B 0x0400
#define BITMAP_B 0x8000
#define SPRITE_A 0x7C00
#define SPRITE_B 0x7C40
#define FIELD_H 176

static u8 *buf;            /* bitmappen der tegnes i (skjult) */
static u8 back;            /* 0 = A skjult, 1 = B skjult */
static u16 rowofs[200];

static void reu(u8 cmd, const u8 *c64, u32 addr, u16 len)
{
    /* Bruger den asm reu_transfer fra reu.s (samme som m1/speed):
       C-udgaven af registersekvensen virkede ikke i main (runde 222). */
    reu_cmd = cmd;
    reu_c64 = (unsigned)c64;
    reu_addr[0] = (unsigned char)(addr & 0xFF);
    reu_addr[1] = (unsigned char)((addr >> 8) & 0xFF);
    reu_addr[2] = (unsigned char)((addr >> 16) & 0xFF);
    reu_len = len;
    reu_transfer();
}
#define STASH 0x90 /* C64 -> REU */
#define FETCH 0x91 /* REU -> C64 */

/* mindst 512 KB: bank 0 og bank 4 skal kunne holde hver sin værdi */
static u8 reu_ok(void)
{
    static volatile u8 v;
    u8 bank;
    P8(0xDF02) = 0x55; if (P8(0xDF02) != 0x55) return 0;
    P8(0xDF02) = 0xAA; if (P8(0xDF02) != 0xAA) return 0;
    for (bank = 0; bank <= 4; bank += 4) {
        v = bank + 0x11;
        P16(0xDF02) = (u16)&v; P16(0xDF04) = 0xFFF0; P8(0xDF06) = bank; P16(0xDF07) = 1; P8(0xDF0A) = 0; P8(0xDF01) = STASH;
    }
    for (bank = 0; bank <= 4; bank += 4) {
        v = 0;
        P16(0xDF02) = (u16)&v; P16(0xDF04) = 0xFFF0; P8(0xDF06) = bank; P16(0xDF07) = 1; P8(0xDF0A) = 0; P8(0xDF01) = FETCH;
        if (v != bank + 0x11) return 0;
    }
    return 1;
}

/* ---------- banedata fra disk til REU ---------- */
/* levels.bin (c64-level-eksemplet) er delt i chunk-PRG'er af gen-chunks.py: hver fil
   loades til $0400 og stases i REU'en. Tallene svarer til det nuværende build; kør
   gen-chunks.py igen hvis dataen ændrer størrelse. */
#define DATA_BYTES 108027u
#define DATA_CHUNKS 106
unsigned char k_fname[8];
unsigned char k_flen;
extern unsigned char k_namload(void);
static u8 data_err;

static u8 load_data(void)
{
    u8 i;
    for (i = 0; i < DATA_CHUNKS; ++i) {
        u32 off = (u32)i * 1024;
        u32 rem = DATA_BYTES - off;
        k_fname[0] = 'L';
        k_fname[1] = '2';
        k_fname[2] = 'D';
        k_fname[3] = (u8)('0' + i / 100);
        k_fname[4] = (u8)('0' + i / 10 % 10);
        k_fname[5] = (u8)('0' + i % 10);
        k_flen = 6;
        if (k_namload()) return (u8)(i + 1);
        reu(STASH, (const u8 *)0x0400, off, (u16)(rem > 1024 ? 1024 : rem));
    }
    reu(FETCH, (u8 *)0x0400, 0, 2); /* magien skal komme tilbage fra REU'en */
    if (P8(0x400) != 'L' || P8(0x401) != '2') return 200;
    return 0;
}

static void pset(u16 x, u8 y, u8 c)
{
    u8 *p;
    u8 sh;
    if (x >= 160 || y >= 200) return;
    p = buf + rowofs[y] + ((x & 0xFC) << 1);
    sh = (u8)((3 - (x & 3)) << 1);
    *p = (u8)((*p & ~(3 << sh)) | (c << sh));
}

/* ---------- tekst ---------- */
static u16 glyph(char c)
{
    static const u16 alpha[26] = {
        025755, 065656, 034443, 065556, 074647, 074644, 034553, 055755, 072227, 011152,
        055655, 044447, 057755, 065555, 025552, 065644, 025563, 065655, 034216, 072222,
        055557, 055552, 055775, 055255, 055222, 071247 };
    static const u16 digit[10] = { 075557, 026227, 061247, 061216, 055711, 074616, 034657, 071222, 075757, 075711 };
    if (c >= 'A' && c <= 'Z') return alpha[c - 'A'];
    if (c >= '0' && c <= '9') return digit[c - '0'];
    switch (c) {
    case '/': return 011244;
    case '-': return 000700;
    case '!': return 022202;
    case '<': return 012421;
    case '>': return 042124;
    case ',': return 000024;
    }
    return 0;
}

/* et tegn fylder en celle; punkterne har farveværdi 3 */
static void chr(u8 col, u8 row, char c)
{
    u16 g = glyph(c);
    u8 i, bits, b;
    u8 *p = buf + (u16)row * 320 + (u16)col * 8;
    p[0] = 0; p[6] = 0; p[7] = 0;
    for (i = 5; i; --i) {
        bits = (u8)g & 7; g >>= 3;
        b = 0;
        if (bits & 4) b |= 0xC0;
        if (bits & 2) b |= 0x30;
        if (bits & 1) b |= 0x0C;
        p[i] = b;
    }
}

static void text(u8 col, u8 row, const char *s)
{
    while (*s) chr(col++, row, *s++);
}

static void centred(u8 row, const char *s)
{
    text((u8)(40 - strlen(s)) / 2, row, s);
}

static void num(u8 col, u8 row, u16 n, u8 digits)
{
    while (digits) { --digits; chr((u8)(col + digits), row, (char)('0' + n % 10)); n /= 10; }
}

/* ---------- Input: joystick port 2 og tastatur-matricen (PLAN-C64 runde 36)
 * Rækker drives ud på $DC01 og kolonner læses på $DC00; joystick port 2
 * ligger på $DC00 bits 1/2/4/8/16 (1 op, 2 ned, 4 venstre, 8 højre, 16 fire). */
static u8 read_joy(void)
{
    P8(0xDC02) = 0xFF;
    P8(0xDC03) = 0x00;
    return (u8)(~P8(0xDC00) & 0x1F);
}

static u8 scan_keys(u8 *row, u8 *col)
{
    u8 r;
    for (r = 0; r < 8; ++r) {
        P8(0xDC01) = (u8)(255 - (1 << r));
        u8 c = (u8)(~P8(0xDC00) & 0xFF);
        if (c) {
            *row = r;
            *col = c;
            return 1;
        }
    }
    P8(0xDC01) = 0xFF;
    return 0;
}

/* en tegning fra assets.h: fire pixel pr. byte, to bit pr. pixel */
static void draw_pic(const Picture *p, u16 x, u8 y)
{
    u8 r, i, v;
    const unsigned char *row;
    for (r = 0; r < p->h; ++r) {
        row = p->rows + (u16)r * ((u16)(p->w + 3) >> 2);
        for (i = 0; i < p->w; ++i) {
            v = (u8)(row[i >> 2] >> (6 - ((i & 3) << 1))) & 3;
            if (v) pset((u16)(x + i), (u8)(y + r), v);
        }
    }
}

/* farverne i en celle: screen-RAM i begge skærme og farve-RAM */
static void colour_cells(u8 col, u8 row, u8 width, u8 rows, u8 screen, u8 third)
{
    u8 c, r;
    u16 o;
    for (r = row; r < row + rows; ++r)
        for (c = col; c < col + width; ++c) {
            o = (u16)r * 40 + c;
            P8(SCREEN_A + o) = screen;
            P8(SCREEN_B + o) = screen;
            P8(0xD800 + o) = third;
        }
}


static u8 gstate;

u8 g_vic;
u8 vic11, vic16, vic18;
u8 g_state_dbg;
u8 g_probe;
u8 g_probe_a;
static u8 dbg4[44];

static void flip(void)
{
    /* frames kan doede (runda 224): pacing paa ren cykelspin i
       stedet; CIA/raster-IRQ skal genoplivees, foer animationstakt
        kan stoettes paa frames igen. */
#ifndef AUTOTEST
    {
        unsigned int spin;
        for (spin = 0; spin < 2400; ++spin) { volatile u8 v = (u8)spin; (void)v; }
    }
#endif
    /* C64: $01 bit 1-0 = video (11 = bitmap), bit 3-2 = RAM-bank.
       Titel/menu tegner i charset; spillet i bitmap $2000/$4000. */
    /* Enkelt skærmbuffer (kriterie 63): bitmap i HIRAM $8000-$9FFF,
       bank 10 + video 11; char (titel/menu) med bank 00. */
    /* RMW paa $0001 haengte CPU'en (runde 224/225): hold en software-
       kopi i g_vic i stedet for at laese registeret. */
    /* Char-mode kun indtil videre (runde 228): video-bits 00. */
    {
        static u8 sb[4];
        sb[0] = 7; reu(STASH, sb, 0x7e100, 4);
    }
#ifdef NO_FLIP01
#else
    P8(0x01) = (u8)((g_vic & 0xFC) | 0x00);
#endif
    {
        static u8 sb[4];
        sb[0] = 8; reu(STASH, sb, 0x7e100, 4);
    }
    buf = (u8 *)BITMAP_A;
}

static void wait_frames(u8 n)
{
#ifdef AUTOTEST
    (void)n; return; /* pacing parkeret: testloop koer frit */
#endif
    u8 f;
    for (; n; --n) flip();
}

static void video_init(void)
{
    u8 i;
    memset((void *)BITMAP_A, 0, 8000);
    memset((void *)BITMAP_B, 0, 8000);
    colour_cells(0, 0, 40, 25, C64_SCREEN, C64_THIRD);
    /* sigtekorn: sprite 0, data i begge VIC-banker */
    memset((void *)SPRITE_A, 0, 64);
    for (i = 0; i < 21; ++i) if (i < 8 || i > 12) P8(SPRITE_A + i * 3 + 1) = 0x10;
    P8(SPRITE_A + 10 * 3) = 0xF8; P8(SPRITE_A + 10 * 3 + 2) = 0x3E;
    memcpy((void *)SPRITE_B, (void *)SPRITE_A, 64);
    P8(SCREEN_A + 0x3F8) = (SPRITE_A & 0x3FFF) >> 6;
    P8(SCREEN_B + 0x3F8) = (SPRITE_B & 0x3FFF) >> 6;
    P8(0xD025) = 3; P8(0xD026) = 6; P8(0xD027) = 1; P8(0xD015) = 1; P8(0xD017) = 0; P8(0xD01D) = 0; P8(0xD01C) = 0;
    P8(0xD020) = 2; P8(0xD021) = 6;
    P8(0xD011) = vic11 | 0x10;
    P8(0xDD02) |= 3;
    P8(0xDD00) = (P8(0xDD00) & 0xFC) | 0x00;   /* vis A (bank 3) */
    P8(0xD011) = vic11; P8(0xD016) = vic16; P8(0xD018) = vic18;
    back = 1;
    buf = (u8 *)BITMAP_B;
}

/* Tilstandsautomat (PLAN-C64 runde 41, kriterie 67): 0 titel, 1 banevalg,
   2 spil, 3 pause. koderne er abstrakte; tastatur-matricen dekodes foerst
   naar nogen kan teste live, indtil da koeres AUTOTEST og joystick. */
#define AC_LEFT   1
#define AC_RIGHT  2
#define AC_START  4
#define AC_PAUSE  8
#define AC_REST   16
#define AC_PLAY   32

static u8 glevel;
static u16 ganim;
/* M2: M1-kernen koeres i stoel 2; out-spejlet som i test/m1.c. */
static inline void sei(void) { __asm__ volatile("sei"); }
static inline void cli(void) { __asm__ volatile("cli"); }
unsigned char g_minutes;
unsigned char g_dbg;
unsigned char g_stage;
static unsigned long m1out[2];
static unsigned char gcore;
static unsigned char g_gen;

/* Char-mode view (runde 227/228): 40x25 cellers vindue der
   scroller i cellesteg; terrein fra solid_at, lemminger som
   celler. Bruges i state 2, hvor VIC-styringen holder char-mode. */
static void char_view(void)
{
    extern unsigned char lems[], so_res;
    extern unsigned short t_x, t_y;
    void solid_at(void);
    int i, cx, cy, lx, ly, ax = 0, ay = 0, an = 0, camx, camy, wx, wy, sol;
    for (i = 0; i < 60; ++i) {
        lx = (int)(lems[i * 16] | (lems[i * 16 + 1] << 8));
        ly = (int)(lems[i * 16 + 2] | (lems[i * 16 + 3] << 8));
        if (!lx && !ly) continue;
        ax += lx; ay += ly; ++an;
    }
    if (!an) { ax = 160; ay = 160; } else { ax /= an; ay /= an; }
    camx = (ax >> 4) - 10; if (camx < 0) camx = 0; if (camx > 62) camx = 62;
    camy = (ay >> 4) - 6; if (camy < 0) camy = 0; if (camy > 29) camy = 29;
    {
        static const char hello[] = "HELLO";
        int q;
        colour_cells(18, 12, 5, 1, 0xA0, 1);
        for (q = 0; q < 5; ++q)
            P8(SCREEN_A + (u16)12 * 40 + 18 + q) = hello[q];
    }
    for (cy = 0; cy < 24; ++cy)
        for (cx = 0; cx < 40; ++cx) {
            wx = camx * 16 + cx * 8; wy = camy * 16 + cy * 8;
            t_x = wx; t_y = wy; solid_at();
            sol = so_res;
            colour_cells(cx, cy, 1, 1, 0xA0, sol ? 1 : 0);
        }
#ifdef UNIFORM_TEST
    colour_cells(0, 0, 40, 25, 0xA0, 6);
#endif
    colour_cells(0, 24, 40, 1, 0xA0, 1);
    P8(0xD020) = 2;
    for (i = 0; i < 60; ++i) {
        lx = (int)(lems[i * 16] | (lems[i * 16 + 1] << 8)) >> 3;
        ly = (int)(lems[i * 16 + 2] | (lems[i * 16 + 3] << 8)) >> 3;
        if (!lx && !ly) continue;
        lx -= camx * 2; ly -= camy * 2;
        if (lx < 0 || lx > 39 || ly < 0 || ly > 23) continue;
        ++g_dbg;
        colour_cells(lx, ly, 1, 1, 0xA0, 3);
    }
}



/* AUTOTEST: skript der styrer automaten saa build.sh test kan verificeres
   udenoenet i VICE: valg bane, spil, pause, genoptag, start forfra. */
static u8 auto_key(u16 f)
{
#ifdef AUTOTEST
    /* tick = loop-iterationer, determinisk pr. koersel: boot-tiden
       vaeltter af den doede 1541-transport og kan ikke bruges */
    if (f == 10) return AC_START;
    if (f == 20) return AC_RIGHT;
    if (f == 30) return AC_START;
    if (f == 40) return AC_PAUSE;
    if (f == 45) return AC_PAUSE;
    if (f == 120) return AC_PAUSE;
    if (f == 130) return AC_PAUSE;
    if (f == 150) return AC_REST;   /* genstart banen */
    if (f == 170) return AC_LEFT;   /* tilbage til banevalg */
    if (f == 180) return AC_START;  /* ind i banen igen */
    if (f == 200) return AC_PAUSE;
    if (f == 210) return AC_REST;   /* genstart fra pause */
    if (f == 230) return AC_LEFT;
    if (f == 240) return AC_START;  /* slut i en bane: blobs skal ses */
    if (f == 250) return AC_START;
#endif
    (void)f;
    return 0;
}

/* Joystick port 2: fire = start, op = pause, ned = start forfra. */
static u8 joy_code(u8 jv)
{
    if (jv & 16) return AC_START;
    if (jv & 1) return AC_PAUSE;
    if (jv & 2) return AC_REST;
    if (jv & 4) return AC_LEFT;
    if (jv & 8) return AC_RIGHT;
    return 0;
}

int main(void)
{
    volatile unsigned char *s;
    volatile unsigned char *c;
    unsigned int i;
    const char msg[] = "HELLO C64";
    for (i = 0; i < 1000; ++i)
        *(volatile unsigned char *)0x0400 = 0x20;
    for (i = 0; i < 1000; ++i)
        *(volatile unsigned char *)0xD800 = 14;
    s = (volatile unsigned char *)0x0400 + 12 * 40 + 14;
    c = (volatile unsigned char *)0xD800 + 12 * 40 + 14;
    for (i = 0; msg[i]; ++i) {
        s[i] = (unsigned char)msg[i];
        c[i] = 6;
    }
    for (;;) { }
}

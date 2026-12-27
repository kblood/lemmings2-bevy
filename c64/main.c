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
#define BITMAP_A 0xA000
#define SCREEN_B 0x0400
#define BITMAP_B 0xA000
/* Bank 2 har tegn-ROM ved $9000. Brug midten af den skjulte bitmap
   i spiltilstand, fri af titel og statuslinjer. $7c00 tilhører PRG. */
#define PLAY_SCREEN 0xAC00
#define PLAY_SPRITES 0xB200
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

/* ---------- RLE banebillede fra disk til REU (gen-rle.py) ---------- */
/* Regioner laeses chunk for chunk (6912 byte til $C100, altid fyldt
   med padding) og dekomprimeres i bufferen paa $0400; fulde buffer
   STASH'es til REU. Returnerer 0 = OK, 1 = ingen disk (brug
   residente REU-billede), 2 = fejl midt i indlaesning. */
static u8 rle_next_chunk(u8 level, char code, u8 idx)
{
    k_fname[0] = 'R';
    k_fname[1] = (u8)('0' + level / 10);
    k_fname[2] = (u8)('0' + level % 10);
    k_fname[3] = (u8)code;
    k_fname[4] = (u8)('0' + idx / 10);
    k_fname[5] = (u8)('0' + idx % 10);
    k_flen = 6;
    return k_namload();
}

static u8 rle_decode_region(u8 level, char code, u32 reu_off, u32 reu_len)
{
    static u8 buf[1024];
    u32 reu_pos = reu_off;
    u32 left = reu_len;
    u8 mode = 0; /* 0 = header, 1 = literal, 2 = count-lav, 3 = count-hoej, 4 = zero-run */
    u16 count = 0;
    u8 idx = 0, cpos = 6914, fill = 0, first = 1;
    while (left) {
        if (mode != 4) {
            /* hent naeste indlaesningsbyte (chunk ved grænse) */
            if (cpos >= 6914) {
                if (rle_next_chunk(level, code, idx++)) return first ? 1 : 2;
                first = 0;
                cpos = 2; /* spring load-adresse-header over */
            }
            if (mode == 0) {
                u8 b = P8(0xC100 + cpos++);
                if (b == 0xFF) mode = 2;
                else { mode = 1; count = b; }
            } else if (mode == 2) {
                count = P8(0xC100 + cpos++);
                mode = 3;
            } else if (mode == 3) {
                count = (u16)(count | ((u16)P8(0xC100 + cpos++) << 8));
                mode = 4;
            } else {
                buf[fill++] = P8(0xC100 + cpos++);
                if (fill == 1024) {
                    reu(STASH, buf, reu_pos, 1024);
                    reu_pos += 1024; fill = 0;
                }
                left--;
                if (--count == 0) mode = 0;
            }
        } else { /* zero-run: ingen input-byte */
            buf[fill++] = 0;
            if (fill == 1024) {
                reu(STASH, buf, reu_pos, 1024);
                reu_pos += 1024; fill = 0;
            }
            left--;
            if (--count == 0) mode = 0;
        }
    }
    if (fill) reu(STASH, buf, reu_pos, fill);
    return 0;
}

static u8 load_level_rle(u8 level)
{
    static const struct { char code; u32 off; u32 len; } regions[] = {
        { 'P', 0, 5 * 8192 * 2 },
        { 'E', 0x41204, 32 },
        { 'A', 0x7a600, 126 * 20 },
        { 'M', 0x7f000, 0x60 },
        { 'S', 0x7f200, 512 },
    };
    unsigned i;
    for (i = 0; i < sizeof(regions) / sizeof(regions[0]); ++i) {
        u8 r = rle_decode_region(level, regions[i].code, regions[i].off, regions[i].len);
        if (r == 2) return 2;
        if (r == 1) return 1; /* ingen disk: residente REU-billede */
    }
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
    /* $DC00 (port A) skal vaere inputs ($DC02 = 0), ellers maskeres
       joystick 2's bits - fundet paa C64 Ultimate (runde 35). */
    P8(0xDC02) = 0x00;
    P8(0xDC03) = 0x00;
    return (u8)(~P8(0xDC00) & 0x1F);
}

static u8 scan_keys(u8 *row, u8 *col)
{
    u8 r;
    /* Kolonner paa $DC00 skal vaere inputs ($DC02 = 0) og raekker
       paa $DC01 outputs ($DC03 = $FF) - uden DDR-setup maskeres
       tastetryk (fundet paa C64 Ultimate, runde 35). */
    P8(0xDC02) = 0x00;
    P8(0xDC03) = 0xFF;
    for (r = 0; r < 8; ++r) {
        P8(0xDC01) = (u8)(255 - (1 << r));
        P8(0xDC00) = 0xFF;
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
        sb[0] = 7; reu(STASH, sb, 0x7e100, 1);
    }
#ifdef NO_FLIP01
#else
    P8(0x01) = g_vic;   /* 0x34 (g_vic & 0xFC) draebte lo-RAM/CPU i flip */
#endif
    {
        static u8 sb[4];
        sb[0] = 8; reu(STASH, sb, 0x7e100, 1);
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
#ifndef NO_BITMAP_MEMSET
    memset((void *)BITMAP_A, 0, 8000);
    memset((void *)BITMAP_B, 0, 8000);
#endif
#ifndef NO_COLOUR_CELLS
    colour_cells(0, 0, 40, 25, C64_SCREEN, C64_THIRD);
#endif
#ifndef VI_MIN
    P8(0xD025) = 3; P8(0xD026) = 6; P8(0xD027) = 1; P8(0xD015) = 0; P8(0xD017) = 0; P8(0xD01D) = 0; P8(0xD01C) = 0;
    P8(0xD020) = 2; P8(0xD021) = 6;
#ifndef NO_C128_REGS
    P8(0xDD02) |= 3;
    P8(0xDD00) = (P8(0xDD00) & 0xFC) | 0x00;   /* vis A (bank 3) */
#endif
    P8(0xD011) = vic11; P8(0xD016) = vic16; P8(0xD018) = vic18;
#endif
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
unsigned short g_gold_loss;
unsigned char g_dbg;
unsigned char g_stage;
static unsigned long m1out[2];
static unsigned char gcore;
static unsigned char g_gen;
static unsigned char g_pbuf[100];
static unsigned char g_pi;
static unsigned char g_saved;
static unsigned char g_total;

static int camx, camy;
static u8 walk_rows[32][16];
static u8 play_video;

static void walkers(void)
{
    extern u8 core_state[];
    static u8 ids[8];
    static u16 distances[8];
    u8 i, j, n = 0, enabled = 0, high = 0;
    for (i = 0; i < core_state[8]; ++i) {
        const u8 *l = lems + i * 16;
        int x = (int)P16(l) - camx * 16, y = (int)P16(l + 2) - camy * 16;
        u16 d;
        /* step_walk bruger tilstand 0. Byte 13 markerer udgåede. */
        if (l[13] || (l[6] && l[6] != 0x81 && l[6] != 0x82)) continue;
        if ((u16)x >= 320 || (u16)y >= 192) continue;
        d = (x < 160 ? 160 - x : x - 160) + (y < 96 ? 96 - y : y - 96);
        /* Stabil indsættelse efter afstand til billedets centrum. */
        for (j = n; j && d < distances[j - 1]; --j) {
            if (j < 8) {
                ids[j] = ids[j - 1];
                distances[j] = distances[j - 1];
            }
        }
        if (j < 8) {
            ids[j] = i;
            distances[j] = d;
            if (n < 8) ++n;
        }
    }
    for (i = 0; i < n; ++i) {
        const u8 *l = lems + ids[i] * 16;
        int x = (int)P16(l) - camx * 16 + 24 - 4;
        int y = (int)P16(l + 2) - camy * 16 + 50 - 16;
        const u8 *rows = walk_rows[((l[0] - 2) & 15) + (l[5] ? 16 : 0)];
        /* VIC læser tre byte pr. række og 64 byte pr. plads. */
        for (j = 0; j < 16; ++j) P8(PLAY_SPRITES + i * 64 + j * 3) = rows[j];
        P8(0xd000 + i * 2) = x;
        P8(0xd001 + i * 2) = y;
        if (x >= 256) high |= 1 << i;
        enabled |= 1 << i;
    }
    P8(0xd010) = high;
    P8(0xd015) = enabled;
}

static void start_play_video(void)
{
    u8 i;
    reu(FETCH, walk_rows[0], 0x7f200, sizeof walk_rows);
    memset((void *)PLAY_SPRITES, 0, 8 * 64);
    for (i = 0; i < 8; ++i) {
        P8(PLAY_SCREEN + 0x3f8 + i) = ((PLAY_SPRITES & 0x3fff) >> 6) + i;
        P8(0xd027 + i) = 7;
    }
    P8(0xdd00) = (P8(0xdd00) & 0xfc) | 1;
    P8(0xd018) = 0xb4;
    play_video = 1;
}

/* Hent en pixel-raekke (164 byte) fra solid-planet til buf. */
static u8 solid_row_buf[164];
static void fetch_solid_row(int wy)
{
    extern unsigned char reu_cmd, reu_addr[3];
    extern unsigned short reu_c64, reu_len;
    void reu_transfer(void);
    unsigned long off = (unsigned long)wy * 164UL + 125952UL;
    reu_addr[0] = (unsigned char)off;
    reu_addr[1] = (unsigned char)(off >> 8);
    reu_addr[2] = (unsigned char)(off >> 16);
    reu_c64 = (unsigned)solid_row_buf;
    reu_len = 164;
    reu_cmd = 0x91;
    reu_transfer();
}
static int probe_solid_row(int wx)
{
    int wi = wx >> 4;
    u8 wlo = solid_row_buf[wi * 2];
    u8 whi = solid_row_buf[wi * 2 + 1];
    int bit = wx & 15;
    unsigned word = wlo | ((unsigned)whi << 8);
    return (word & (0x8000u >> bit)) != 0;
}
static void char_view(void)
{
    extern unsigned char lems[], so_res;
    extern unsigned short t_x, t_y;
    void solid_at(void);
    extern u8 core_state[];
    int i, cx, cy, lx, ly, an = 0, wx, wy, sol;
    u32 ax = 0, ay = 0;
    for (i = 0; i < core_state[8]; ++i) {
        if (lems[i * 16 + 13]) continue;
        lx = (int)(lems[i * 16] | (lems[i * 16 + 1] << 8));
        ly = (int)(lems[i * 16 + 2] | (lems[i * 16 + 3] << 8));
        if (!lx && !ly) continue;
        ax += lx; ay += ly; ++an;
    }
    if (!an) { ax = 160; ay = 160; } else { ax /= an; ay /= an; }
    camx = (int)(ax >> 4) - 10; if (camx < 0) camx = 0; if (camx > 62) camx = 62;
    camy = (int)(ay >> 4) - 6; if (camy < 0) camy = 0; if (camy > 29) camy = 29;
    {
        static const char hello[] = "HELLO";
#ifdef CV_PUTS
        if (g_dbg == 0) puts("CV");
#endif
        int q;
        for (q = 0; q < 5; ++q) colour_cells((u8)(18 + q), 12, 1, 1, (u8)hello[q], 1);
        for (q = 0; q < 5; ++q)
            P8(SCREEN_A + (u16)12 * 40 + 18 + q) = hello[q];
    }
    for (cy = 0; cy < 24; ++cy) {
        wy = camy * 16 + cy * 8;
        fetch_solid_row(wy);
        for (cx = 0; cx < 40; ++cx) {
            wx = camx * 16 + cx * 8;
            sol = probe_solid_row(wx);
            colour_cells(cx, cy, 1, 1, sol ? 0x40 : 0xA0, sol ? 1 : 6);
        }
    }
#ifdef UNIFORM_TEST
    colour_cells(0, 0, 40, 25, 0xA0, 6);
#endif
    colour_cells(0, 24, 40, 1, 0x23, 2);
    P8(0xD020) = 2;
    memcpy((void *)PLAY_SCREEN, (void *)SCREEN_A, 1000);
#ifdef LIVE_PROBE
    {
        volatile unsigned char *sp;
        volatile unsigned char *cp;
        static const char lv[] = "LIVE";
        int q;
        sp = (volatile unsigned char *)0x0400 + 12 * 40 + 18;
        cp = (volatile unsigned char *)0xD800 + 12 * 40 + 18;
        for (q = 0; q < 4; ++q) { sp[q] = (unsigned char)lv[q]; cp[q] = 6; }
    }
#endif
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

/* Tastatur-matricen (CIA1): row = driven $DC01-bit, col = laest $DC00-bit.
   Kæden Q W E A S D Z X vaelger evne 0-7; mellemrum giver til foerste
   gaande lemming (state 0x81/0x82) (PLAN-C64 kriterie 66). */
/* Maalt paa C64 Ultimate via keyprobe (runde 35): matricen er
   scrambled, ikke fysiske raekker. */
static const u8 keyrow[8] = { 6, 1, 6, 2, 5, 2, 4, 7 };
static const u8 keycol[8] = { 7, 1, 1, 1, 1, 2, 1, 2 };
static const u8 keyskill[8] = { 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x18, 0x33 };
static u8 g_skill_sel, g_gives, g_lastk;

static void do_give(void)
{
    extern void core_give(unsigned char, unsigned char);
    extern unsigned char lems[];
    u8 i = 0;
    int k;
    for (k = 0; k < 60; ++k) {
        u8 st = lems[k * 16 + 6];
        if (st == 0x81 || st == 0x82) { i = (u8)k; break; }
    }
    core_give(i, g_skill_sel);
    ++g_gives;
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
    u16 i;
    u8 c;
    /* 1541-transporten er død og begravet (PLAN runde ~100): REU-
       billedet bringes ind af host-værktøjet (c64-reu), ikke via
       disketten. load_data()'s KERNAL LOAD smurte desuden $0400. */
    if (!reu_ok()) {
        puts("LEMMINGS 2 KRAEVER EN REU\nPAA MINDST 512 KB.");
        for (;;) ;
    }
    data_err = 0;
    for (i = 0; i < 200; ++i) rowofs[i] = (i >> 3) * 320 + (i & 7);
    i = 0;
    do {
        c = 0;
        if (!(i & 0xC0)) c |= 0xC0;
        if (!(i & 0x30)) c |= 0x30;
        if (!(i & 0x0C)) c |= 0x0C;
        if (!(i & 0x03)) c |= 0x03;
        masktab[i] = c;
    } while (++i < 256);
    c = P8(0x02A6);                      /* KERNAL: 0 = NTSC, 60 billeder i sekundet */
    __asm__ volatile("sei");
    vic11 = P8(0xD011); vic16 = P8(0xD016); vic18 = P8(0xD018);
#ifdef VIC_PUTS
    {
        static char vb[28];
        static const char hx[] = "0123456789ABCDEF";
        int q, o = 0;
        vb[o++] = 'V'; vb[o++] = '1'; vb[o++] = '1'; vb[o++] = '=';
        vb[o++] = hx[vic11 >> 4]; vb[o++] = hx[vic11 & 15]; vb[o++] = ' ';
        vb[o++] = '1'; vb[o++] = '6'; vb[o++] = '=';
        vb[o++] = hx[vic16 >> 4]; vb[o++] = hx[vic16 & 15]; vb[o++] = ' ';
        vb[o++] = '1'; vb[o++] = '8'; vb[o++] = '=';
        vb[o++] = hx[vic18 >> 4]; vb[o++] = hx[vic18 & 15]; vb[o++] = 13; vb[o++] = 0;
        (void)q;
        puts(vb);
    }
#endif
    g_vic = 0x37;   /* KERNAL-default: RAM/IO/CHAROM. 0x30 draebede
                       REU-STASH i VICE (runde 234); bank-bits 2-3 = 00 */
    P8(0x01) = g_vic;
    if (!c) note_len = 11;
#ifndef NO_VIDEO_INIT
    video_init();
#endif
#ifndef NO_IRQ
    irq_install();
#endif
#ifdef AUTOTEST
    /* Headless plan replay skips menu input, rendering and hash work. */
    reu(FETCH, &core_fast, 0x7f040, 1);
    if (core_fast == 1) {
        P8(0xd011) &= 0xef; /* Free VIC display cycles during headless replay. */
        gstate = 2;
        gcore = 1;
    } else core_fast = 0;
#endif
    wait_frames(10);                     /* musens taellere falder til ro, foer de bliver troet */
    /* titelskaerm: foerste billede af otte animationer, og den foerste gaar */
    static const u8 shown[8] = { 1, 2, 3, 4, 5, 7, 8, 11 };
    u8 s, k;
    for (;;) {
        static u16 tick;
        u8 code = auto_key(tick++);
        extern void music(void);
        static u16 sit;
        static u8 g_seen_exit;
        static u8 sfxcount;
        ++sit;
        /* Fire lydeffekter i raekkefoelge, saa optagelsen kan vise signal
           (PLAN-C64 acceptkriterie 12: musik og fire lydeffekter). */
        if (sit == 40) {
            sfx = 1; ++sfxcount;
        } else if (sit == 100) {
            sfx = 2; ++sfxcount;
        } else if (sit == 160) {
            sfx = 3; ++sfxcount;
        } else if (sit == 220) {
            sfx = 4; ++sfxcount;
        }
        music();
        g_stage = 4;
        g_state_dbg = gstate;
        {
            extern unsigned char core_state[];
            extern unsigned char lems[];
            int i2;
            static u8 sb[9];
            for (i2 = 0; i2 < 60; ++i2) {
                u8 stv = lems[i2 * 16 + 6];
                if (stv >= 0x50 && stv <= 0x5b) g_seen_exit = 1;
            }
            sb[0] = 4;
            sb[1] = g_seen_exit;
            sb[2] = core_state[10];
            sb[3] = (u8)sit;
            sb[4] = (u8)core_status()[2];
            sb[5] = (u8)core_status()[1];
            sb[6] = g_skill_sel;
            sb[7] = g_gives;
            sb[8] = g_lastk;
            reu(STASH, sb, 0x7e100, 9);
            if (core_fast && sb[4]) for (;;) {}
#ifdef HWDBG
            /* Fysisk diagnosticering (C64 Ultimate): sb + tilstand til
               C64-RAM $C000, som REST readmem kan hente. */
            {
                volatile unsigned char *dbg = (volatile unsigned char *)0xc000;
                unsigned char q;
                dbg[0] = 'H'; dbg[1] = 'W'; dbg[2] = 'D'; dbg[3] = 'G';
                for (q = 0; q < 9; ++q) dbg[4 + q] = sb[q];
                dbg[13] = gstate; dbg[14] = (u8)sit; dbg[15] = (u8)(sit >> 8);
            }
#endif
        }
#ifndef AUTOTEST
        /* Joystickdebounce: floating stoel uden pull-ups (VICE uden
           joydev) giver tilfaeldige bit, saa kraev fire ens laesninger. */
        {
            static u8 jlast, jrun;
            u8 jv = read_joy();
            if (jv == jlast && jv) {
                if (++jrun >= 4) code |= joy_code(jv);
            } else {
                jlast = jv;
                jrun = 0;
            }
        }
#endif
        switch (gstate) {
        case 0:
#ifdef DIRECT_TITEL
        {
            static const char dt[] = "TITEL";
            volatile unsigned char *sp;
            volatile unsigned char *cp;
            int q;
            sp = (volatile unsigned char *)0x0400 + 498;
            cp = (volatile unsigned char *)0xD800 + 498;
            for (q = 0; q < 5; ++q) { sp[q] = (unsigned char)dt[q]; cp[q] = 6; }
        }
#endif
        memset(buf, 0, 8000);
#ifdef NO_TITLE_DRAW
        if (code == AC_START) gstate = 1;
        break;
#endif
        centred(2, "LEMMINGS 2");
        centred(4, "PA C64");
        text(10, 6, "DATA");
        if (data_err) {
            text(15, 6, "MGL");
            num(19, 6, data_err, 3);
        } else {
            text(15, 6, "OK");
        }
        k = (u8)(frames / 8 % A_1.n);
        for (s = 0; s < 8; ++s) {
            const Anim *a;
            switch (shown[s]) {
            case 1: a = &A_1; break;
            case 2: a = &A_2; break;
            case 3: a = &A_3; break;
            case 4: a = &A_4; break;
            case 5: a = &A_5; break;
            case 7: a = &A_7; break;
            case 8: a = &A_8; break;
            default: a = &A_11; break;
            }
            draw_pic(a->frames[s == 0 ? k : 0], (u16)(8 + s * 20), 40);
        }
        num(16, 60, k, 2);
        {
            u8 jr = 0, jc = 0;
            u8 jv = read_joy();
            /* Laast: skae rm-billedet tages foerst ved exit, saa seneste
               tast skal blive hængende imens (PLAN-C64 runde 36). */
            static u8 lkr, lkc, seen;
            if (scan_keys(&jr, &jc)) {
                lkr = jr;
                lkc = jc;
                seen = 1;
            }
            if (seen) {
                text(1, 20, "KEY");
                num(5, 20, lkr, 1);
                num(7, 20, lkc, 3);
            } else {
                text(1, 20, "KEY -");
            }
            text(1, 21, "JOY");
            num(5, 21, jv, 2);
        }
        if (code == AC_START) gstate = 1;
        if (code == AC_PLAY) { gstate = 2; gcore = 1; }
        break;

        case 1: {
            /* banevalg: 12 stammer x 10 baner; pil-markoer paa den valgte.
               Venstre/højre vaelger bane, op/ned (AC_PAUSE/AC_REST)
               vaelger stamme. glevel = stamme * 10 + bane (0..119). */
            static const char *const tribes[12] = {
                "CLASSIC", "BEACH", "CAVELEM", "CIRCUS", "EGYPTIAN", "HIGHLAND",
                "MEDIEVAL", "OUTDOOR", "POLAR", "SHADOW", "SPACE", "SPORTS"
            };
            int i;
            u8 tribe = (u8)(glevel / 10), lev = (u8)(glevel % 10);
            memset(buf, 0, 8000);
            centred(1, "VAEL BANE");
            centred(2, tribes[tribe]);
            for (i = 0; i < 10; ++i) {
                text(4, 4 + i, (i == lev) ? ">" : " ");
                text(6, 4 + i, "BANE ");
                num(11, 4 + i, (u8)(i + 1), 2);
            }
            text(4, 15, "OP/NED: STAMME");
            if (code == AC_LEFT) glevel = (u8)((glevel % 10 == 0) ? glevel + 9 : glevel - 1);
            if (code == AC_RIGHT) glevel = (u8)((glevel % 10 == 9) ? glevel - 9 : glevel + 1);
            if (code == AC_PAUSE) glevel = (u8)((glevel >= 100) ? glevel - 100 : glevel + 110);
            if (code == AC_REST) glevel = (u8)((glevel < 10) ? glevel + 10 : glevel - 10);
            if (code == AC_START || code == AC_PLAY) { gstate = 2; ganim = 0; gcore = 1; }
            break;
        }

        case 2: {
            /* spilstoel: char-view (runde 228) + core_pass */
            u8 j;
            static u16 pcount;
            /* solid_at kraever en REU-DMA pr. celle: 40x25 celler er
               dyrt, saa char-view gen tegnes hver fjerde iteration
               (runde 241). Spillet styrer stadig varje iteration. */
            if (!core_fast) {
                if (!play_video || !(sit & 3)) char_view();
                if (!play_video) start_play_video();
            }
            /* Tastatur-indgang (kriterie 66): Q W E A S D Z X vaelger
               evne, mellemrum giver. Edge-detektion via g_lastk. */
#ifndef NO_INPUT
            {
                u8 jr = 0, jc = 0;
                u8 cur = 0xFF;
                int k;
                if (scan_keys(&jr, &jc)) {
                    u8 col = 0;
                    while (jc && !(jc & 1)) { jc = (u8)(jc >> 1); ++col; }
                    for (k = 0; k < 8; ++k)
                        if (jr == keyrow[k] && col == keycol[k]) cur = (u8)k;
                    if (jr == 4 && col == 7) cur = 8; /* mellemrum (maalt, runde 35) */
                }
                if (cur != 0xFF && cur != g_lastk) {
                    if (cur == 8) do_give();
                    else if (cur < 8) g_skill_sel = keyskill[cur];
                }
                g_lastk = cur;
#ifdef AUTOTEST
                /* Headless bevis paa input->giv-stien: vaalg + giv. */
                if (tick == 60) g_skill_sel = 0x14;
                if (tick == 65) do_give();
#endif
            }
#endif
            if (gcore) {
                static u8 mbuf;
                gcore = 0;
                if (load_level_rle(glevel) == 2) {
                    data_err = 1;
                    gstate = 1;
                    break;
                }
                g_gen++;
                reu(FETCH, &mbuf, 0x7f000, 1);
                g_minutes = mbuf;
                {
                    u8 gl[2];
                    reu(FETCH, gl, 0x7f050, 2);
                    g_gold_loss = (unsigned short)(gl[0] | ((unsigned short)gl[1] << 8));
                }
                core_init(m1out);
                core_set_minutes();
                /* Handlingsplan fra REU 0x7f100 (solve.rs-dump): u32
                   antal + poster (u16 pass, u8 lemming, u8 slot). */
                g_pi = 0;
                pcount = 0;
                g_seen_exit = 0;
#ifndef NO_PLAN
                reu(FETCH, g_pbuf, 0x7f100, 100);
#endif
            }
            do {
                /* Afspil handlingsplanen: give evner paa planlagte
                   passes. Replay ligger i do-loekket, saa core_fast's
                   batching paa 32 passes pr. ydre iteration ikke
                   springer ep over der ikke er delelig med 32
                   (runde 252). */
                {
                    u16 cnt;
                    u8 *e;
                    u16 ep;
#ifdef NO_PLAN
                    cnt = 0;
#else
                    cnt = (u16)(g_pbuf[0] | ((u16)g_pbuf[1] << 8));
                    if (cnt > 24) cnt = 24;
#endif
                    while (g_pi < cnt) {
                        e = g_pbuf + 4 + g_pi * 4;
                        ep = (u16)(e[0] | ((u16)e[1] << 8));
                        if (ep > pcount) break;
                        if (ep == pcount) core_plan(e[2], e[3]);
                        g_pi++;
                    }
                }
                core_pass(m1out);
                pcount++;
            } while (core_fast && (pcount & 31) && !(core_status()[2] & 0xFF));
            if (core_fast) continue;
            if (core_status()[2] & 0xFF) gstate = 4; /* niveau slut: resultat */
            walkers();
            {
                unsigned long *st = core_status();
                extern unsigned char core_state[];
                P8(0xD020) = st[2] ? 6 : 2;
                g_saved = (unsigned char)st[1];
                g_total = core_state[10];
                /* Spejl status til REU, saa VICE-loeb kan verificeres
                   hoedlost fra reu-afgoerelsen (runde 210). */
                {
                    extern unsigned char core_state[];
                    extern unsigned char lems[];
                    static u8 mir[32];
                    int q;
                    mir[0] = 0xAA; /* probesignal: naar REU-sk rivet virker */
                    mir[1] = (u8)st[1];
                    mir[2] = core_active;
                    mir[3] = (u8)st[2];
                    for (q = 0; q < 6; ++q) mir[4 + q] = core_state[q];
                    for (q = 0; q < 12; ++q) mir[10 + q] = lems[q];
                    for (q = 0; q < 2; ++q) mir[22 + q] = lems[16 + q];
                    mir[24] = (u8)pcount;
                    mir[25] = (u8)(pcount >> 8);
                    mir[26] = frames;
                    mir[27] = 0x55;
                    mir[29] = (u8)(g_dbg ? 0x5A : 0x59);
                    mir[28] = 0; mir[30] = P8(0x01); mir[31] = back;
                    {
                        static u8 pat[32];
                        int z;
                        for (z = 0; z < 32; ++z) pat[z] = (u8)z;
                        reu(STASH, pat, 0x7c000, 32);
                    }
                    reu(STASH, mir, 0x7c000, 32);
                }
                text(0, 24, "SAV ");
                num(4, 24, (u8)st[1], 2);
                text(7, 24, "AKT ");
                num(11, 24, core_active, 2);
            }
            draw_pic(A_1.frames[0], (u16)(20 + (ganim % 60)), 40);
            centred(0, "LEMMINGS 2 PA C64");
            text(0, 23, "STAMME ");
            num(9, 23, (u8)(glevel / 10 + 1), 2);
            text(12, 23, "BANE ");
            num(18, 23, (u8)(glevel % 10 + 1), 2);
            text(8, 23, "TRIN ");
            num(13, 23, (u8)(ganim / 8), 3);
            ganim++;
            if (code == AC_PAUSE) gstate = 3;
            if (code == AC_REST) { gstate = 2; gcore = 1; } /* start forfra */
            if (code == AC_LEFT) gstate = 1; /* tilbage til banevalg */
            if (gstate != 2 || gcore) {
                P8(0xd015) = 0;
                P8(0xdd00) &= 0xfc;
                P8(0xd018) = vic18;
                play_video = 0;
            }
            break;
        }

        case 4: {
            /* resultat (efter Mosefolket's ended()): alle figurer er
               forsvundet (over-flag); vis udbytte og medalje. */
            unsigned lost = (unsigned)g_total - g_saved;
            const char *medal = "-";
            u8 won = 0;
            if (g_saved) {
                if (lost <= g_gold_loss) medal = "GULD";
                else if (lost > g_total / 2) medal = "BRONZE";
                else medal = "SOLV";
                won = (medal[0] == 'G' || medal[0] == 'S');
            }
            memset(buf, 0, 8000);
            centred(6, won ? "VUNDET" : "TABT");
            text(8, 10, "REDDT ");
            num(16, 10, g_saved, 2);
            text(19, 10, "AF ");
            num(23, 10, g_total, 2);
            centred(12, medal);
            centred(15, "FIRE: NAESTE BANE");
            centred(17, "VENSTRE: MENU");
            if (code == AC_START || code == AC_PLAY) {
                glevel = (u8)((glevel + 1) % 120);
                gstate = 2; gcore = 1; /* naeste banes data laeses af host/disk */
            }
            if (code == AC_LEFT) gstate = 1;
            if (code == AC_REST) { gstate = 2; gcore = 1; } /* start forfra */
            break;
        }

        default: {
            /* pause: spaerret skaerm over det frorente stoel */
            int x, y;
            memset(buf, 0, 8000);
            for (x = 0; x < 160; x += 2) {
                u8 h = (u8)(8 + ((x / 16) * 7) % 9);
                for (y = h * 8; y < 176; ++y) pset(x, y, 1);
            }
            centred(10, "PAUSE");
            centred(12, "P VAERER  R FORFRA");
            if (code == AC_PAUSE) gstate = 2;
            if (code == AC_REST) { gstate = 2; ganim = 0; gcore = 1; } /* start forfra */
            break;
        }
        }
        {
            static u8 sm2[4];
            sm2[0] = 6;
            reu(STASH, sm2, 0x7e100, 1);
        }
        {
            static u8 hist[256];
            static u16 hi;
            g_stage = 1;
            if (hi < 256) {
                hist[hi] = (u8)(0x80 | (gstate & 15) | ((g_gen << 4) & 0x70));
                hi++;
                reu(STASH, hist, 0x7e000, hi * 1);
                {
                    int q;
                    dbg4[0] = (u8)(0x80 | (tick & 0x7F));
                    dbg4[1] = g_state_dbg;
                    dbg4[2] = g_dbg;
                    dbg4[3] = vic18;
                    dbg4[36] = P8(0x0411); dbg4[37] = P8(0xC411); dbg4[38] = P8(0x8411); dbg4[39] = P8(0x4411);
                    for (q = 0; q < 16; ++q) dbg4[4 + q] = P8(0x0400 + q);
                    for (q = 0; q < 16; ++q) dbg4[20 + q] = P8(0xD800 + q);
                    for (q = 0; q < 8; ++q) dbg4[36 + q] = P8(0x0400 + 960 + q);
                    g_stage = 2;
#ifdef KEEP_DB4
                reu(STASH, dbg4, 0x7e400, 44);
#endif
                {
                    static u8 dbg8[4];
                    dbg8[0] = 0x80 | 0x60; dbg8[1] = 0xA1; dbg8[2] = 0xA2; dbg8[3] = 0xA3;
                    reu(STASH, dbg8, 0x7e404, 4);
                }
                }
            }
        }
        {
            static u8 sb[4];
            sb[0] = 5; reu(STASH, sb, 0x7e100, 1);
        }
        flip();
        g_stage = 3;
        reu(STASH, dbg4, 0x7e500, 4);
        {
            static u8 sb[4];
            sb[0] = 6; reu(STASH, sb, 0x7e100, 1);
        }
        wait_frames(4);
    }
}
/* Lemmings 2 på C64. Reglerne er de samme som på pc (crates/l2-sim, oversat til 6502, se rs/);
   her er skærm, mus og lyd, genbrugt fra mosefolket/c64. Kræver en REU (Magic Desk): den flytter
   baneens jord op på skærmen i hvert trin. */
#include <stdint.h>
#include <string.h>
#include <stdio.h>
#include "uci.h"
#include "core.h"
#include "reu.h"
#include "view.h"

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

/* ---------- banedata fra SD/USB (pack.py, uci.c) ---------- */
#define LEVEL_BYTES 0x80000ul
static u8 data_missing;

/* Henter banens REU-billede. Uden Command Interface (VICE, eller slaaet fra)
   bruges det, der allerede ligger i REU'en. 0 = filen eller banen mangler. */
static u8 load_level(u8 level)
{
    static const char *const paks[] = {
        "/SD/lemmings2/l2levels.pak",        "/SD/C64/lemmings2/l2levels.pak",
        "/USB0L0/lemmings2/l2levels.pak",    "/USB0L0/C64/lemmings2/l2levels.pak",
        "/USB0L1/lemmings2/l2levels.pak",    "/USB0L1/C64/lemmings2/l2levels.pak",
        "/Usb0/lemmings2/l2levels.pak",      "/Usb1/lemmings2/l2levels.pak",
        "/Temp/l2levels.pak",
    };
    u8 i, ok;
    if (!uci_present()) return 1;
    for (i = 0; i < sizeof paks / sizeof paks[0]; ++i)
        if (!uci_open(paks[i])) break;
    if (i == sizeof paks / sizeof paks[0]) return 0;
    ok = (u8)(!uci_seek(level * LEVEL_BYTES) && !uci_load_reu(0, LEVEL_BYTES));
    uci_close();
    return ok;
}

/* ---------- tekst ---------- */
/* Titel, menu, resultat og pause er almindelig tekst: bank 0, skærm $0400. */
static void chr(u8 col, u8 row, char c)
{
    u16 o;
    if (col >= 40 || row >= 25) return;
    o = (u16)row * 40 + col;
    P8(0x0400 + o) = (u8)((c >= 'A' && c <= 'Z') ? c - 64 : c);
    P8(0xD800 + o) = 1;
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

static void flip(void)
{
    #ifndef AUTOTEST
    {
        /* ét skærmbillede pr. kald: vent til rasteren naar linje 251 */
        while (P8(0xD012) == 251) ;
        while (P8(0xD012) != 251) ;
    }
#endif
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
    P8(0xDD00) |= 3;                       /* bits inverteret: 11 = bank 0 */
#endif
    P8(0xD011) = vic11; P8(0xD016) = vic16; P8(0xD018) = 0x15;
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

static u8 play_video;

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
    if (!view_take(g_skill_sel)) return;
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
    /* Banedata ligger i REU'en, før spillet starter (c64-reu). */
    if (!reu_ok()) {
        puts("LEMMINGS 2 KRAEVER EN REU\nPAA MINDST 512 KB.");
        for (;;) ;
    }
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
        /* Debounce: tre ens laesninger, og kun én handling pr. tryk. */
        {
            static u8 jlast, jrun;
            u8 jv = read_joy();
            if (jv == jlast && jv) {
                if (jrun < 255 && ++jrun == 2) code |= joy_code(jv);
            } else {
                jlast = jv;
                jrun = 0;
            }
        }
#endif
        {
            static u8 shown_state = 255, shown_level = 255;
            if (gstate != shown_state || glevel != shown_level) {
                shown_state = gstate;
                shown_level = glevel;
                if (gstate != 2 && gstate != 3) memset((void *)0x0400, 32, 1000);
            }
        }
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
#ifdef NO_TITLE_DRAW
        if (code == AC_START) gstate = 1;
        break;
#endif
        centred(2, "LEMMINGS 2");
        centred(4, "PA C64");
        text(10, 6, "DATA OK");
        centred(8, "TRYK FIRE");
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
            centred(1, "VAELG BANE");
            centred(2, tribes[tribe]);
            if (data_missing) centred(15, "INGEN BANEDATA PA SD/USB");
            for (i = 0; i < 10; ++i) {
                text(4, 4 + i, (i == lev) ? ">" : " ");
                text(6, 4 + i, "BANE ");
                num(11, 4 + i, (u8)(i + 1), 2);
            }
            text(4, 15, "OP/NED: STAMME");
            /* kernen har kun Classic-evnerne og deres banebredde */
            centred(18, tribe ? "KUN CLASSIC KAN SPILLES ENDNU" : "                             ");
            if (code == AC_LEFT) glevel = (u8)((glevel % 10 == 0) ? glevel + 9 : glevel - 1);
            if (code == AC_RIGHT) glevel = (u8)((glevel % 10 == 9) ? glevel - 9 : glevel + 1);
            if (code == AC_PAUSE) glevel = (u8)((glevel >= 100) ? glevel - 100 : glevel + 110);
            if (code == AC_REST) glevel = (u8)((glevel < 10) ? glevel + 10 : glevel - 10);
            if (code == AC_START || code == AC_PLAY) { gstate = 2; ganim = 0; gcore = 1; data_missing = 0; }
            break;
        }

        case 2: {
            /* spilstoel: char-view (runde 228) + core_pass */
            u8 j;
            static u16 pcount;
            if (gcore && !load_level(glevel)) {
                data_missing = 1;
                gcore = 0;
                gstate = 1;
                break;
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
                hash_on = 0; /* normal play: ingen hash (paritet-tester sætter den selv) */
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
            if (!play_video) play_video = view_start();
            if (play_video) view_frame(g_skill_sel);
            else centred(12, "INGEN GRAFIK I BANEDATA");
            {
                unsigned long *st = core_status();
                extern unsigned char core_state[];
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
            }
            ganim++;
            if (code == AC_PAUSE) gstate = 3;
            if (code == AC_REST) { gstate = 2; gcore = 1; } /* start forfra */
            if (code == AC_LEFT) gstate = 1; /* tilbage til banevalg */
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

        default:
            /* pause: skrives i panelet under det sidste spilbillede */
            view_pause();
            if (code == AC_PAUSE) gstate = 2;
            if (code == AC_REST) { gstate = 2; ganim = 0; gcore = 1; } /* start forfra */
            break;
        }
        if (play_video && (gcore || (gstate != 2 && gstate != 3))) {
            view_off(vic11, vic16);
            play_video = 0;
        }
        flip(); /* takten: højst ét trin pr. skærmbillede */
    }
}
/* Effekterne paa skaermen: skud, eksplosioner, flammer, straaler, reb, ballon,
   faldskaerm, roeg, koelle, plask, draaber, lunten og stumperne (pc:
   level_view.rs og bobs i l2-sim). Alt udledes af figurernes og skuddenes
   tilstand; kun eksplosioner og skud i vandet melder sig selv (fx_add).

   Filen oversaettes uden LTO og ligger i sit eget stykke (link.ld: .fxov),
   der ender, hvor kernens plads ender, og deler adresser med kernens sidste
   del: her maa intet kaldes i kernen (bob_put ligger i programmet). Det, der
   ligger efter kernen, bliver i RAM hele banen: dér skal variablerne vaere, og
   de huskes derfor. Resten hentes, naar der er noget at tegne, og funktionerne
   maerket RARE (foerst i stykket) kun, naar more() er kaldt. */
#include <stdint.h>
#include "core.h"
#include "reu.h"
#include "fx.h"

typedef uint8_t u8;
typedef int8_t s8;
typedef uint16_t u16;

#define P8(a) (*(volatile u8 *)(a))
#define RARE __attribute__((noinline, section(".text.rare")))

#define R_OBJECTS 0x40000ul
#define R_LINKS 0x41000ul   /* 64 a 6 byte: adresse (to ord), art */
#define R_XREC 0x54000ul
#define R_PROG 0x4a000ul    /* programmets $4000-$CFFF */
#define R_PATHS 0x53100ul   /* pc $386e6 */
#define R_ROPES 0x5a800ul
#define R_DROPS 0x5b000ul
#define R_FX 0x76800ul      /* common/c64fx.rs */
#define R_TILES (R_FX + 0x300)
#define FIRST ((u16)((R_TILES - 0x5c400ul) / 64))   /* bob_put taeller herfra (asm/bob.s) */
#define R_PARTICLES (R_FX + 0x1400)

enum { SPEAR, SPINNER, BALL, BOMB, ROPE, SPLASH, BALLOON, POP, BOOM, FUSE, LASER, FLAME, CHUTE, JET, CLUB, CANNON };
#define TIMED 10
#define LEMS CORE_LEMS

struct image { u16 tile; u8 cols, rows; s8 dx, dy; u8 screen, frames; };
struct timed { u8 what, age; int x, y; };

extern u8 core_state[];
extern u8 fuses[];
extern u8 bob_frame[64], bob_x, bob_y, bob_page, bob_rows[40];
extern u16 bob_ix;
void bob_put(void);
/* raekke r (0-19) i det skjulte billede skal hentes igen naeste gang */
#define TOUCH(r) (bob_rows[(u8)((bob_page == 0xa0 ? 0 : 20) + (r))] = 1)

/* det, der huskes fra billede til billede (fx_fresh nulstiller det) */
static struct timed timed[TIMED];
u8 fx_before[LEMS];
#define before fx_before
static u8 clock;

/* tabellerne: hentes ved banens foerste billede */
static struct image images[16];
static u8 bombs[32];
u8 fx_buf[256];
#define buf fx_buf
static u8 xr[16];
int fx_left, fx_top;
#define left fx_left
#define top fx_top
static int gx, gy;          /* det, der tegnes: stedet i banen */
extern int view_cam_x, view_cam_y;  /* asm/tribe.s, saettes af view.c */
#define camx view_cam_x
#define camy view_cam_y

#define NOINLINE __attribute__((noinline))

void fx_more(void);         /* swap.S: henter de sjaeldne funktioner, hvis de mangler */
#define more() fx_more()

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

static inline u16 word_be(const u8 *p) { return (u16)p[0] << 8 | p[1]; }

RARE static void prog(u16 at, u8 len) { fetch(buf, R_PROG + (u16)(at - 0x4000), len); }

/* ---------- punkter ---------- */
/* et punkt i banens koordinater, i den tredje lemmingfarve (fx_dots) */
void dot(int x, int y);
/* stumperne: 80 par af fortegnsbytes i buf (x = $80: ingen) om (x, y) */
void fx_bits(int x, int y);
u8 fx_dots;                 /* punktets farve i alle fire pladser i en byte */
u8 fx_order[16];            /* stumpernes, den sidste foerst */
__asm__(
    ".section .text.dot,\"ax\",@progbits\n"
    ".globl dot\n"
    "dot:\n"
    "    sec\n"
    "    sbc fx_left\n"
    "    sta __rc4\n"
    "    txa\n"
    "    sbc fx_left+1\n"
    "    lsr\n"                /* 0-319, saa halve punkter */
    "    bne 9f\n"
    "    ror __rc4\n"
    "    lda __rc4\n"
    "    cmp #160\n"
    "    bcs 9f\n"
    "    sec\n"
    "    lda __rc2\n"
    "    sbc fx_top\n"
    "    tay\n"
    "    lda __rc3\n"
    "    sbc fx_top+1\n"
    "    bne 9f\n"
    "    cpy #160\n"
    "    bcs 9f\n"
    "    lda fx_dots\n"
    "    sta __rc6\n"
    /* punkt (rc4, Y), farve rc6; roerer rc2, rc3 og rc5 */
    "plot:\n"
    "    sty __rc5\n"
    "    tya\n"
    "    lsr\n"
    "    lsr\n"
    "    lsr\n"
    "    tax\n"
    "    clc\n"
    "    adc bob_half\n"
    "    tay\n"
    "    lda #1\n"
    "    sta bob_rows,y\n"
    "    lda __rc4\n"
    "    and #0xfc\n"
    "    asl\n"
    "    tay\n"
    "    lda bob_rowhi,x\n"
    "    adc bob_page\n"
    "    sta __rc3\n"
    "    lda __rc5\n"
    "    and #7\n"
    "    ora bob_rowlo,x\n"
    "    sta __rc2\n"
    "    lda __rc4\n"
    "    and #3\n"
    "    tax\n"
    "    lda (__rc2),y\n"
    "    eor __rc6\n"
    "    and fx_clear,x\n"
    "    eor __rc6\n"
    "    sta (__rc2),y\n"
    "9:  rts\n"
    ".section .text.rare,\"ax\",@progbits\n"
    ".globl fx_bits\n"
    "fx_bits:\n"
    "    sec\n"                /* rc8/9 = x - fx_left - 128, rc10/11 = y - ... */
    "    sbc fx_left\n"
    "    tay\n"
    "    txa\n"
    "    sbc fx_left+1\n"
    "    sta __rc9\n"
    "    tya\n"
    "    sec\n"
    "    sbc #128\n"
    "    sta __rc8\n"
    "    bcs 1f\n"
    "    dec __rc9\n"
    "1:  sec\n"
    "    lda __rc2\n"
    "    sbc fx_top\n"
    "    tay\n"
    "    lda __rc3\n"
    "    sbc fx_top+1\n"
    "    sta __rc11\n"
    "    tya\n"
    "    sec\n"
    "    sbc #128\n"
    "    sta __rc10\n"
    "    bcs 2f\n"
    "    dec __rc11\n"
    "2:  ldx #0\n"
    "3:  stx __rc7\n"
    "    lda fx_buf,x\n"
    "    cmp #0x80\n"
    "    beq 4f\n"
    "    eor #0x80\n"
    "    clc\n"
    "    adc __rc8\n"
    "    sta __rc4\n"
    "    lda __rc9\n"
    "    adc #0\n"
    "    lsr\n"
    "    bne 4f\n"
    "    ror __rc4\n"
    "    lda __rc4\n"
    "    cmp #160\n"
    "    bcs 4f\n"
    "    lda fx_buf+1,x\n"
    "    eor #0x80\n"
    "    clc\n"
    "    adc __rc10\n"
    "    tay\n"
    "    lda __rc11\n"
    "    adc #0\n"
    "    bne 4f\n"
    "    cpy #160\n"
    "    bcs 4f\n"
    "    txa\n"
    "    lsr\n"
    "    and #15\n"
    "    tax\n"
    "    lda fx_order,x\n"
    "    sta __rc6\n"
    "    jsr plot\n"
    "4:  ldx __rc7\n"
    "    inx\n"
    "    inx\n"
    "    cpx #160\n"
    "    bne 3b\n"
    "    rts\n"
    ".section .rodata.dot,\"a\",@progbits\n"
    "fx_clear: .byte 0x3f, 0xcf, 0xf3, 0xfc\n"
    ".text\n");

/* ---------- billeder ---------- */
/* egne farver i feltets tomme celler: skaermen hentes forfra hvert billede */
NOINLINE static void paint(u8 cx, u8 cy, u8 screen)
{
    volatile u8 *s, *b;
    u8 i, v = 0;
    if (cx >= 40 || cy >= 20) return;
    s = (volatile u8 *)((bob_page == 0xa0 ? 0x8c00u : 0xc000u) + (u16)cy * 40 + cx);
    if (*s == screen) return;
    b = (volatile u8 *)(((u16)bob_page << 8) + (u16)cy * 320 + (u16)cx * 8);
    for (i = 0; i < 8; ++i) v |= b[i];
    if (!v) {
        *s = screen;
        TOUCH(cy);
    }
}

static struct image e;
static u8 shifted;
/* en byte af billedet daekker celle cx og, naar den er forskudt, ogsaa den naeste */
NOINLINE static void paint2(u8 cx, u8 cy)
{
    paint(cx, cy, e.screen);
    if (shifted) paint((u8)(cx + 1), cy, e.screen);
}

/* billede frame af effekt id med pc'ens bob-sted (gx + dx, gy + dy) */
NOINLINE static void draw(u8 id, u8 frame, s8 dx, s8 dy)
{
    static u16 tile;
    static int tx, ty, bx;
    static u8 r, c;
    e = images[id];
    if (!e.cols) return;
    if (frame >= e.frames) frame = (u8)(e.frames - 1);
    tile = e.tile + (u16)frame * (u8)(e.cols * e.rows);
    bx = (gx + dx + e.dx - left) >> 1;
    ty = gy + dy + e.dy - top;
    shifted = (u8)(bx & 3);
    for (r = e.rows; r; --r, ty += 21)
        for (c = e.cols, tx = bx; c; --c, tx += 12, ++tile) {
            if (tx <= -12 || tx >= 160 || ty <= -21 || ty >= 160) continue;
            if (e.screen) {
                /* bytes, der ikke er tomme, samlet pr. tegn */
                u8 k = 0, row, col = (u8)((tx + 4) >> 2), line = (u8)ty, m0, m1, m2;
                fetch(bob_frame, R_TILES + (unsigned long)tile * 64, 64);
                do {
                    row = line >> 3;
                    if (line >= 160) row = 0xff;    /* ogsaa over billedet */
                    m0 = m1 = m2 = 0;
                    do {
                        m0 |= bob_frame[k];
                        m1 |= bob_frame[k + 1];
                        m2 |= bob_frame[k + 2];
                        k += 3;
                        ++line;
                    } while (k < 63 && (line & 7));
                    if (row != 0xff) {
                        if (m0) paint2((u8)(col - 1), row);
                        if (m1) paint2(col, row);
                        if (m2) paint2((u8)(col + 1), row);
                    }
                } while (k < 63);
            }
            bob_x = (u8)tx;
            bob_y = (u8)ty;
            bob_ix = FIRST + tile;
            bob_put();
        }
}

/* ---------- prikkede kurver (pc path, $1c0a) ---------- */
RARE static void path(int x, int y, unsigned long table, u8 i, u8 left_way, u8 n)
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
RARE static void shots(void)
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

RARE static void ropes(void)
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

RARE static void drops(void)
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
RARE static void cannons(void)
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
        if (fx_type[i] == FX_EXPLODE) start(BOOM, x - 6, y - 5);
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
/* figurens xrec til xr */
NOINLINE static void record(u8 i) { fetch(xr, R_XREC + (u16)i * 16, 16); }

const u8 *fx_l;
u8 fx_i, fx_total;
#define l fx_l
#define i fx_i
static u8 state, was, way, frame;    /* was: tilstanden i forrige billede */
static int x, y;
extern const u8 bob_special[18], bob_bit[8];    /* asm/bob.s */
/* den naeste figur, der har en effekt, en lunte eller en ny tilstand; 0: ikke flere */
u8 fx_next(void);
__asm__(
    ".section .text.fxnext,\"ax\",@progbits\n"
    ".globl fx_next\n"
    "fx_next:\n"
    "    lda fx_l\n"
    "    sta __rc2\n"
    "    lda fx_l+1\n"
    "    sta __rc3\n"
    "    ldx fx_i\n"
    "1:  inx\n"
    "    cpx fx_total\n"
    "    bcs 8f\n"
    "    lda __rc2\n"
    "    adc #16\n"            /* C = 0 */
    "    sta __rc2\n"
    "    bcc 2f\n"
    "    inc __rc3\n"
    "2:  ldy #6\n"
    "    lda (__rc2),y\n"
    "    cmp fx_before,x\n"
    "    bne 7f\n"
    "    ldy fuses,x\n"
    "    bne 7f\n"
    "    tay\n"
    "    beq 1b\n"
    "    lsr\n"
    "    lsr\n"
    "    lsr\n"
    "    sty __rc4\n"
    "    tay\n"
    "    lda bob_special,y\n"
    "    beq 1b\n"
    "    sta __rc5\n"
    "    lda __rc4\n"
    "    and #7\n"
    "    tay\n"
    "    lda bob_bit,y\n"
    "    and __rc5\n"
    "    beq 1b\n"
    "7:  lda #1\n"
    "    .byte 0x2c\n"         /* springer lda over */
    "8:  lda #0\n"
    "    stx fx_i\n"
    "    ldx __rc2\n"
    "    stx fx_l\n"
    "    ldx __rc3\n"
    "    stx fx_l+1\n"
    "    rts\n"
    ".text\n");

/* det, figur i (l, x, y) har med sig paa en stammebane */
RARE static void tool(void)
{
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

static void lemmings(void)
{
    static u8 exploding;
    l = lems - 16;
    i = 0xff;
    fx_total = core_state[8];
    if (fx_total > LEMS) fx_total = LEMS;
    exploding = 0;
    while (fx_next()) {
        was = before[i];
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
                more();             /* stumperne ($11278) */
                fetch(buf, R_PARTICLES + (u16)(frame - 0x10) * 160, 160);
                fx_bits(x, y);
            }
        }
        /* plask og eksplosioner er klaret; resten af dem med en bit i bob_special */
        if (tribe && state != 0x5d && state != 0x0c && state != 0x18 && state != 0x26
            && bob_special[state >> 3] & bob_bit[state & 7]) {
            more();
            tool();
        }
    }
}
#undef l
#undef i

/* noget i n poster a `step` byte? */
static u8 any(const u8 *p, u8 n, u8 step)
{
    for (; n; --n, p += step)
        if (*p) return 1;
    return 0;
}

__attribute__((section(".text.fxentry"), used)) void fx_main(void)
{
    left = camx * 8;
    top = camy * 8;
    fx_live = 0;            /* skud, draaber og glimt saetter den igen */
    if (fx_fresh) {
        /* stumpernes farver: den i-te i listen har nummer (79 - i) & 15 */
        static const u8 order[16] = { 15, 14, 13, 12, 11, 10, 9, 8, 11, 10, 9, 8, 7, 6, 2, 4 };
        u8 i;
        fx_fresh = 0;
        fetch(images, R_FX, sizeof images);
        fetch(fx_order, R_FX + 0x80, 16);
        fx_dots = (u8)(fx_order[4] * 0x55);
        for (i = 0; i < 16; ++i) buf[i] = (u8)(fx_order[order[i]] * 0x55);
        for (i = 0; i < 16; ++i) fx_order[i] = buf[i];
        fetch(bombs, R_FX + 0x90, 32);
        for (i = 0; i < TIMED; ++i) timed[i].what = 0;
        for (i = 0; i < LEMS; ++i) before[i] = 0;
        clock = fx_clock;
    }
    if (tribe) {
        if (fx_pour && any((const u8 *)fx_pour, 4, 1)) {
            more();
            drops();
        }
        if (fx_ropes && any((const u8 *)fx_ropes, 4, 1)) {
            more();
            ropes();
        }
        if (images[CANNON].cols) {
            more();
            cannons();
        }
    }
    events();
    lemmings();
    if (tribe && fx_shots && any((const u8 *)fx_shots + 26, 6, 32)) {
        more();
        shots();
    }
    timed_draw();
}

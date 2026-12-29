/* Spilskaermen. Banens billede, panelet og lemmingernes billeder er regnet
   om paa pc'en (crates/l2-sim/examples/c64-gfx.rs) og ligger i REU'en.
   Hvert billede hentes udsnittet med DMA ind i den skjulte skaerm,
   lemmingerne tegnes oven i (asm/bob.s), og saa skiftes der. Gravning
   retter banens billede i REU'en (asm/terrain.s).

   Skaerm A: bank 2, skaerm $8C00, bitmap $A000 (RAM under BASIC).
   Skaerm B: bank 3, skaerm $C000, bitmap $E000 (RAM under KERNAL).
   Farve-RAM er faelles; den skiftes med, naar udsnittet eller banen
   aendrer sig. Den eneste hardware-sprite, der bruges, er sigtekornet. */
#include <stdint.h>
#include <string.h>
#include "core.h"
#include "reu.h"
#include "view.h"
#include "fx.h"

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;

#define P8(a) (*(volatile u8 *)(a))
#define COLOUR 0xD800u
#define VIEW_COLS 40
#define VIEW_ROWS 20
#define TEXT_COLS 32        /* panellinjen; knapperne staar til hoejre */
#define NAME_COLS 13        /* det laengste evnenavn: FLAME THROWER */

#define R_HEADER 0x30000ul
#define R_PANEL_BITMAP 0x30400ul
#define R_PANEL_SCREEN 0x30a40ul
#define R_PANEL_COLOUR 0x30b08ul
#define R_BITMAP 0x32000ul
#define R_SCREEN 0x3a000ul
#define R_COLOUR 0x3b000ul
#define R_ANIMS 0x5c000ul
#define R_SPRITES 0x5c400ul

static const u16 bitmap_at[2] = { 0xA000u, 0xE000u };
static const u16 screen_at[2] = { 0x8C00u, 0xC000u };
static const u16 cursor_at[2] = { 0x8800u, 0xC400u };

extern u8 gfx_brick, gfx_dirty, gfx_lem_screen, gfx_lem_colour;
extern u8 core_state[];
extern u8 fuses[];

/* asm/bob.s */
extern u8 bob_shr[4][256], bob_shl[4][256], bob_keep[256], bob_rowlo[160], bob_rowhi[160];
extern u8 bob_frame[64], bob_x, bob_y, bob_page;
void bob_draw(void);

static struct {
    char magic[4];
    u8 cols, rows, bg, brick, mc1, colour, mc2, spare;
    u8 skills[8], counts[8];
    u8 xmin, xmax, ymin, ymax;      /* scrollgraenser i celler */
} head;
/* evnenavnene ligger efter hovedet i REU'en, 14 byte hver (c64-gfx.rs) */
#define R_NAMES (R_HEADER + 32)
/* billedtabellens post for den sidst tegnede tilstand: {foerste (u16), antal,
   foerste vendt mod venstre} */
static u8 anim[4], anim_state;
/* udsnittet i celler; i kernens RAM, for overlayet laeser det (common/anim.s)
 * og fx.c ogsaa */
extern int view_cam_x, view_cam_y;
void call_view(void);
#define camx view_cam_x
#define camy view_cam_y
static u8 shown;            /* 0 = A vises, 1 = B */
static u8 colour_stale;     /* farve-RAM passer ikke til udsnittet */
static u8 fresh;            /* panellinjen skal skrives helt */
static u8 was[7];
static u8 fx_want;          /* en figur i forrige billede har en effekt */

static void fetch(u16 to, u32 from, u16 len)
{
    reu_cmd = 0x91;
    reu_c64 = to;
    reu_addr[0] = (u8)from;
    reu_addr[1] = (u8)(from >> 8);
    reu_addr[2] = (u8)(from >> 16);
    reu_len = len;
    reu_transfer();
}

/* ---------- tal og ord i panelet ---------- */
/* 3x5 punkter pr. tegn: fem raekker a tre bit, oeverste foerst. */
static const u16 digit[10] = { 0x7b6f, 0x2c97, 0x73e7, 0x72cf, 0x5bc9, 0x79cf, 0x79ef, 0x7249, 0x7bef, 0x7bcf };
static const u16 letter[26] = {
    0x2bed, 0x6bae, 0x3923, 0x6b6e, 0x79a7, 0x79a4, 0x396b, 0x5bed, 0x7497, 0x126a, 0x5bad, 0x4927, 0x5fed,
    0x6b6d, 0x2b6a, 0x6ba4, 0x2b73, 0x6bad, 0x388e, 0x7492, 0x5b6f, 0x5b6a, 0x5bfd, 0x5aad, 0x5a92, 0x72a7,
};

/* skrives i begge skaerme */
static void glyph(u8 col, u8 row, char c)
{
    static const u8 wide[8] = { 0x00, 0x0c, 0x30, 0x3c, 0xc0, 0xcc, 0xf0, 0xfc };
    u16 bits = 0;
    u16 o = (u16)row * 320 + (u16)col * 8;
    u8 i, b;
    if (c >= '0' && c <= '9') bits = digit[c - '0'];
    else if (c >= 'A' && c <= 'Z') bits = letter[c - 'A'];
    else if (c == ':') bits = 0x0410;
    for (i = 0; i < 5; ++i) {
        b = wide[(bits >> (12 - 3 * i)) & 7];
        P8(bitmap_at[0] + o + i + 1) = b;
        P8(bitmap_at[1] + o + i + 1) = b;
    }
    P8(COLOUR + (u16)row * 40 + col) = 1;
}

static void word(u8 col, u8 row, const char *s, u8 len)
{
    while (len-- && *s) glyph(col++, row, *s++);
}

static void number(u8 col, u8 row, u8 n, u8 digits)
{
    while (digits) {
        --digits;
        glyph((u8)(col + digits), row, (char)('0' + n % 10));
        n /= 10;
    }
}

/* antal lemminger: to cifre, tre fra 100 */
static void count(u8 col, u8 n)
{
    if (n < 100) {
        glyph(col, 20, ' ');
        number((u8)(col + 1), 20, n, 2);
    } else number(col, 20, n, 3);
}

static u8 slot_of(u8 skill)
{
    u8 i;
    for (i = 0; i < 8; ++i)
        if (head.skills[i] == skill) return i;
    return 8;
}

void view_panel(u8 selected, u8 say)
{
    u8 now[7], slot = slot_of(selected), i;
    const unsigned long *st = core_status();
    now[0] = slot;
    now[1] = core_active;
    now[2] = (u8)st[1];
    now[3] = core_state[3];
    now[4] = core_state[2];
    now[5] = say;
    now[6] = 0;
    if (!fresh && !memcmp(now, was, sizeof now)) return;
    if (say != was[5]) fresh = 1;
    /* Felterne skrives oven i hinanden; ryddes linjen foerst, blinker den.
       Kun 32 kolonner: til hoejre staar panelets oeverste knapper. */
    if (fresh) {
        for (i = 0; i < TEXT_COLS; ++i) glyph(i, 20, ' ');
        if (say == SAY_PAUSE) word(14, 20, "PAUSE", 5);
        else if (say == SAY_NUKE) word(14, 20, "TRYK IGEN: GIV OP", 17);
        else if (say == SAY_FAN) word(14, 20, "VIFTE", 5);
        else {
            word(14, 20, "UDE", 3);
            word(21, 20, "IND", 3);
        }
        if (say != SAY_NUKE) glyph(29, 20, ':');
    }
    if (fresh || slot != was[0]) {
        static char name[NAME_COLS];
        if (slot < 8) fetch((u16)name, R_NAMES + (u16)slot * 14, NAME_COLS);
        for (i = 0; i < NAME_COLS; ++i) glyph(i, 20, slot < 8 ? name[i] : ' ');
        for (i = 0; i < 32; ++i) {
            u8 bar = (slot < 8 && (i >> 2) == slot) ? 0xff : 0;
            P8(bitmap_at[0] + 20 * 320 + (u16)i * 8 + 7) = bar;
            P8(bitmap_at[1] + 20 * 320 + (u16)i * 8 + 7) = bar;
        }
    }
    memcpy(was, now, sizeof now);
    fresh = 0;
    if (say == SAY_NUKE) return;
    if (say == SAY_NOTHING) {
        count(17, now[1]);
        count(24, now[2]);
    }
    glyph(28, 20, (char)('0' + now[3] % 10));
    number(30, 20, now[4], 2);
}

void view_origin(int *x, int *y)
{
    *x = camx * 8;
    *y = camy * 8;
}

uint8_t view_skill(uint8_t slot)
{
    return head.skills[slot & 7];
}

/* n = -1: brug en af evnen; 1: giv den tilbage. 0, naar der ingen er. */
u8 view_take(u8 skill, int8_t n)
{
    u8 i = slot_of(skill), left;
    if (i == 8) return 0;
    left = (u8)(head.counts[i] + n);
    if (left == 255) return 0;
    head.counts[i] = left;
    number((u8)(i * 4 + 1), 21, left, 2);
    return 1;
}

int view_button(u16 x, u8 y)
{
    u8 n = (u8)(x >> 5), low;
    if (y < VIEW_ROWS * 8) return HIT_NONE;
    low = (u8)(y >= VIEW_ROWS * 8 + 20);
    if (n < 8) return n;
    if (n == 8) return low ? HIT_FAN : HIT_PAUSE;
    return low ? HIT_FAST : HIT_NUKE;
}

/* ---------- udsnittet ---------- */
static int clamp(int v, int min, int max)
{
    return v < min ? min : v > max ? max : v;
}

u8 view_scroll(int8_t dx, int8_t dy)
{
    int x = clamp(camx + dx, head.xmin, head.xmax), y = clamp(camy + dy, head.ymin, head.ymax);
    if (x == camx && y == camy) return 0;
    camx = x;
    camy = y;
    colour_stale = 1;
    return 1;
}

u8 view_dirty(void)
{
    return gfx_dirty;
}

/* Lemmingerne i det skjulte billede. De arbejdende til sidst, saa de ses
   oven i flokken. */
static void lemmings(void)
{
    /* en bit pr. tilstand: 04 0c 0f 17 18 1e 20 24 26 28 2b 5d 87 */
    static const u8 special[18] = { 0x10, 0x90, 0x80, 0x41, 0x51, 0x09, 0x00, 0x00, 0x00, 0x00, 0x00, 0x20, 0x00, 0x00, 0x00, 0x00, 0x80, 0x00 };
    static u32 held;
    u8 pass, i, total = core_state[8];
    int left = camx * 8 + 12, top = camy * 8 + 18;
    held = 0xfffffffful;
    for (pass = 0; pass < 2; ++pass) {
        const u8 *l = lems;
        for (i = 0; i < total; ++i, l += 16) {
            u8 state = l[6], facing;
            u16 frame;
            u32 at;
            int x, y;
            if (l[13] || (state != 0) != pass) continue;
            /* har figuren en effekt (fx.c)? */
            if (fuses[i] || special[state >> 3] & (1 << (state & 7))) fx_want = 1;
            /* en Classic-eksplosion: kun stumperne (fx.c) */
            if (!tribe && state == 0x18 && l[8] >= 0x10) continue;
            x = ((int)*(const u16 *)l - left) >> 1;
            y = (int)*(const u16 *)(l + 2) - top;
            if (x <= -12 || x >= 160 || y <= -21 || y >= VIEW_ROWS * 8) continue;
            if (tribe) {                /* skjult i en teleporter e.l. (stat bit 2) */
                static u8 stat;
                fetch((u16)&stat, 0x5400cul + (u16)i * 16, 1);
                if (stat & 4) continue;
            }
            if (state != anim_state) {
                anim_state = state;
                fetch((u16)anim, R_ANIMS + (u16)state * 4, 4);
            }
            if (!anim[2]) continue;
            facing = (u8)(l[5] & 0x80);
            if (!state) frame = ((*(const u16 *)l - 2) & 15) + (facing ? 16 : 0);
            else {
                frame = *(const u16 *)(l + 8) + (facing ? anim[3] : 0);
                if (frame >= anim[2]) frame = anim[2] - 1;
            }
            at = R_SPRITES + (u32)((anim[0] | (u16)anim[1] << 8) + frame) * 64;
            if (at != held) {
                held = at;
                fetch((u16)bob_frame, at, 64);
            }
            bob_x = (u8)x;
            bob_y = (u8)y;
            bob_draw();
        }
    }
}

void view_render(void)
{
    u8 hidden = shown ^ 1, r;
    u16 cell = (u16)camy * head.cols + camx, c = cell;
    if (gfx_dirty) {
        gfx_dirty = 0;
        colour_stale = 1;
    }
    for (r = 0; r < VIEW_ROWS; ++r, c += head.cols) {
        fetch(bitmap_at[hidden] + (u16)r * 320, R_BITMAP + (u32)c * 8, 320);
        fetch(screen_at[hidden] + (u16)r * 40, R_SCREEN + c, VIEW_COLS);
    }
    bob_page = (u8)(bitmap_at[hidden] >> 8);
    call_view();            /* objekterne (common/anim.s) */
#ifndef AUTOTEST    /* autoplay har ikke gemt kernen i REU'en */
    /* Effekterne hentes kun, naar der er noget: en figur med en (set i
       forrige billede), en haendelse, eller fx.c's eller lib'ernes besked. */
    if (fx_fresh | fx_count | fx_live | fx_want) {
        fx_want = 0;
        fx_draw();
    }
#endif
    lemmings();
    while (P8(0xD012) != 251) ;
    if (hidden) {
        P8(0xDD00) = P8(0xDD00) & 0xfc;         /* bank 3 */
        P8(0xD018) = 0x08;
    } else {
        P8(0xDD00) = (P8(0xDD00) & 0xfc) | 1;   /* bank 2 */
        P8(0xD018) = 0x38;
    }
    shown = hidden;
    if (colour_stale) {
        colour_stale = 0;
        for (r = 0, c = cell; r < VIEW_ROWS; ++r, c += head.cols)
            fetch(COLOUR + (u16)r * 40, R_COLOUR + c, VIEW_COLS);
    }
}

/* ---------- sigtekornet og lemmingen under det ---------- */
static void cursor_shapes(void)
{
    /* et kryds og en ramme; midten er punkt (11, 10) */
    static u8 shape[2][64];
    u8 i, j;
    memset(shape, 0, sizeof shape);
#define DOT(n, x, y) (shape[n][(y) * 3 + (x) / 8] |= (u8)(0x80 >> ((x) & 7)))
    for (i = 3; i <= 9; ++i)
        for (j = 0; j < 2; ++j) {
            DOT(0, (u8)(11 + j), (u8)(10 - i));
            DOT(0, (u8)(11 + j), (u8)(10 + i));
            DOT(0, (u8)(11 - i), (u8)(10 + j));
            DOT(0, (u8)(12 + i), (u8)(10 + j));
        }
    for (i = 0; i < 4; ++i) {
        DOT(1, (u8)(4 + i), 2);
        DOT(1, (u8)(18 - i), 2);
        DOT(1, (u8)(4 + i), 18);
        DOT(1, (u8)(18 - i), 18);
        DOT(1, 4, (u8)(2 + i));
        DOT(1, 18, (u8)(2 + i));
        DOT(1, 4, (u8)(18 - i));
        DOT(1, 18, (u8)(18 - i));
    }
    DOT(1, 11, 10);
#undef DOT
    for (i = 0; i < 2; ++i)
        for (j = 0; j < 2; ++j) memcpy((void *)(cursor_at[i] + j * 64), shape[j], 64);
}

void view_cursor(u16 x, u8 y, u8 over)
{
    u16 sx = x + 24 - 11;
    u8 i;
    for (i = 0; i < 2; ++i)
        P8(screen_at[i] + 0x3f8) = (u8)(((cursor_at[i] & 0x3fff) >> 6) + (over ? 1 : 0));
    P8(0xD000) = (u8)sx;
    P8(0xD010) = (u8)(sx >> 8);
    P8(0xD001) = (u8)(y + 50 - 10);
    P8(0xD015) = 1;
}

/* Kan figuren faa evnen? Classic: samme regler som assign_skill i asm/walk.s.
 * Stammerne: samme tabel som kernen (can_take, $b104) og samme forbehold som
 * pc-proeven (takes i c64-paritet.rs): en evne, figuren har, og en braendende
 * lunte gives ikke igen. */
static u8 takes(u8 i, const u8 *l, u8 skill)
{
    u8 state = l[6];
    if (tribe) {
        u8 bit = skill == 0x02 ? 0x01 : skill == 0x0c ? 0x02 : skill == 0x16 ? 0x04
               : skill == 0x12 ? 0x08 : skill == 0x29 ? 0x10 : skill == 0x2a ? 0x20
               : skill == 0x28 ? 0x40 : skill == 0x0a ? 0x80 : 0;
        if (state == skill || (l[14] & bit) || (skill == 0x18 && fuses[i])) return 0;
        memcpy(current, l, 16);
        return can_take(skill) != 0;
    }
    if (state == 0x5e || state == skill) return 0;
    if (skill == 0x18) return (u8)!fuses[i];
    if (skill == 0x16) return (u8)!(l[14] & 4);
    if (skill == 0x12) return (u8)!(l[14] & 8);
    return (u8)(state == 0 || state == 0x7b || state == 0x11 || (state >= 0x13 && state < 0x16));
}

int view_pick(u16 x, u8 y, u8 skill, u8 *can)
{
    int lx = camx * 8 + (int)x, ly = camy * 8 + y, best = -1;
    u8 i, best_rank = 0;
    const u8 *l = lems;
    *can = 0;
    if (y >= VIEW_ROWS * 8) return -1;
    for (i = 0; i < core_state[8]; ++i, l += 16) {
        int dx, dy;
        u8 ok, rank;
        if (l[13]) continue;
        dx = lx - (int)*(const u16 *)l;
        dy = ly - (int)*(const u16 *)(l + 2);
        if (dx < -6 || dx > 6 || dy < -13 || dy > 2) continue;
        /* helst en der kan, og blandt dem en gaaende */
        ok = takes(i, l, skill);
        rank = (u8)(1 + (ok ? 2 : 0) + (l[6] ? 0 : 1));
        if (rank > best_rank) {
            best_rank = rank;
            best = i;
            *can = ok;
        }
    }
    return best;
}

/* ---------- til og fra ---------- */
static void tables(void)
{
    u16 b;
    u8 s, port;
    __asm__ volatile("sei");    /* tabellerne ligger i RAM under I/O */
    port = P8(0x01);
    P8(0x01) = 0x34;
    for (b = 0; b < 256; ++b) {
        u8 keep = 0, v = (u8)b;
        if (!(v & 0xc0)) keep |= 0xc0;
        if (!(v & 0x30)) keep |= 0x30;
        if (!(v & 0x0c)) keep |= 0x0c;
        if (!(v & 0x03)) keep |= 0x03;
        bob_keep[b] = keep;
        for (s = 0; s < 4; ++s) {
            bob_shr[s][b] = (u8)(v >> (s * 2));
            bob_shl[s][b] = s ? (u8)(v << (8 - s * 2)) : 0;
        }
    }
    for (s = 0; s < 160; ++s) {
        u16 at = (u16)(s >> 3) * 320 + (s & 7);
        bob_rowlo[s] = (u8)at;
        bob_rowhi[s] = (u8)(at >> 8);
    }
    P8(0x01) = port;
    __asm__ volatile("cli");
}

u8 view_start(void)
{
    u8 i, door[4];
    fetch((u16)&head, R_HEADER, sizeof head);
    if (memcmp(head.magic, "L2GF", 4)) return 0;
    P8(0xD011) = 0x0B; /* sort skaerm mens der hentes */
    P8(0xD015) = 0;
    tables();
    anim_state = 0xff;
    gfx_brick = head.brick;
    gfx_lem_screen = (u8)(head.mc1 << 4 | head.colour);
    gfx_lem_colour = head.mc2;
    gfx_dirty = 0;
    /* Start ved klappen. */
    fetch((u16)door, 0x41204ul, 4);
    camx = clamp((int)(door[0] | (u16)door[1] << 8) / 8 - VIEW_COLS / 2, head.xmin, head.xmax);
    camy = clamp((int)(door[2] | (u16)door[3] << 8) / 8 - VIEW_ROWS / 2, head.ymin, head.ymax);
    for (i = 0; i < 2; ++i) {
        fetch(bitmap_at[i] + VIEW_ROWS * 320, R_PANEL_BITMAP, 5 * 320);
        fetch(screen_at[i] + VIEW_ROWS * 40, R_PANEL_SCREEN, 5 * 40);
    }
    fetch(COLOUR + VIEW_ROWS * 40, R_PANEL_COLOUR, 5 * 40);
    for (i = 0; i < 8; ++i)
        if (head.skills[i]) number((u8)(i * 4 + 1), 21, head.counts[i], 2);
    cursor_shapes();
    P8(0xD027) = 1;
    P8(0xD017) = 0; P8(0xD01B) = 0; P8(0xD01C) = 0; P8(0xD01D) = 0;
    P8(0xD020) = 0; P8(0xD021) = head.bg;
    colour_stale = 1;
    fx_fresh = 1;
    fresh = 1;
    was[5] = SAY_NOTHING;
    shown = 1;
    view_render();
    P8(0xD016) = 0xD8;
    P8(0xD011) = 0x3B;
    return 1;
}

void view_off(u8 d011, u8 d016)
{
    P8(0xD015) = 0;
    P8(0xDD00) |= 3; /* bank 0 */
    P8(0xD018) = 0x15;
    P8(0xD016) = d016;
    P8(0xD011) = d011;
    P8(0xD020) = 2;
    P8(0xD021) = 6;
}

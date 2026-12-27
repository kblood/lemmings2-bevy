/* Spilskaermen. Banens billede, panelet og lemmingernes sprites er regnet
   om paa pc'en (crates/l2-sim/examples/c64-gfx.rs) og ligger i REU'en; her
   hentes det synlige udsnit. Gravning retter billedet i asm/terrain.s.

   VIC-bank 3: skaerm $C000, sprites $C400, bitmap $E000 (RAM under
   KERNAL; DMA og CPU skriver til RAM, og CPU'en laeser den aldrig). */
#include <stdint.h>
#include <string.h>
#include "core.h"
#include "reu.h"
#include "view.h"

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;

#define P8(a) (*(volatile u8 *)(a))
#define SCREEN 0xC000u
#define SPRITES 0xC400u
#define BITMAP 0xE000u
#define COLOUR 0xD800u
#define VIEW_COLS 40
#define VIEW_ROWS 20

#define R_HEADER 0x30000ul
#define R_PANEL_BITMAP 0x30400ul
#define R_PANEL_SCREEN 0x30a40ul
#define R_PANEL_COLOUR 0x30b08ul
#define R_BITMAP 0x32000ul
#define R_SCREEN 0x3a000ul
#define R_COLOUR 0x3b000ul
#define R_ANIMS 0x5c000ul
#define R_SPRITES 0x5c400ul

extern u8 gfx_rowlo[32], gfx_rowhi[32], gfx_brick, gfx_dirty;
extern u8 core_state[];

static struct {
    char magic[4];
    u8 cols, rows, bg, brick, mc1, colour, mc2, spare;
    u8 skills[8], counts[8], pad[4];
    char names[8][10];
} head;
static int camx, camy;
static u8 fresh, turn;
static u8 shown[5];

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

static void glyph(u8 col, u8 row, char c)
{
    static const u8 wide[8] = { 0x00, 0x0c, 0x30, 0x3c, 0xc0, 0xcc, 0xf0, 0xfc };
    u16 bits = 0;
    u8 i;
    volatile u8 *to = (volatile u8 *)(BITMAP + (u16)row * 320 + (u16)col * 8);
    if (c >= '0' && c <= '9') bits = digit[c - '0'];
    else if (c >= 'A' && c <= 'Z') bits = letter[c - 'A'];
    else if (c == ':') bits = 0x0410;
    for (i = 0; i < 5; ++i) to[i + 1] = wide[(bits >> (12 - 3 * i)) & 7];
    P8(COLOUR + (u16)row * 40 + col) = 1;
}

static void word(u8 col, u8 row, const char *s, u8 len)
{
    while (len-- && *s) glyph(col++, row, *s++);
}

static void number(u8 col, u8 row, u8 n)
{
    glyph(col, row, (char)('0' + n / 10 % 10));
    glyph((u8)(col + 1), row, (char)('0' + n % 10));
}

static u8 slot_of(u8 skill)
{
    u8 i;
    for (i = 0; i < 8; ++i)
        if (head.skills[i] == skill) return i;
    return 8;
}

static void panel(u8 selected)
{
    u8 now[5], slot = slot_of(selected), i;
    const unsigned long *st = core_status();
    now[0] = slot;
    now[1] = core_active;
    now[2] = (u8)st[1];
    now[3] = core_state[3];
    now[4] = core_state[2];
    if (!fresh && !memcmp(now, shown, sizeof now)) return;
    /* Felterne skrives oven i hinanden; ryddes linjen foerst, blinker den. */
    if (fresh) {
        for (i = 0; i < 40; ++i) glyph(i, 20, ' ');
        word(13, 20, "UDE", 3);
        word(22, 20, "REDDET", 6);
        glyph(36, 20, ':');
    }
    if (fresh || slot != shown[0]) {
        for (i = 0; i < 10; ++i) glyph(i, 20, slot < 8 ? head.names[slot][i] : ' ');
        for (i = 0; i < 32; ++i) P8(BITMAP + 20 * 320 + (u16)i * 8 + 7) = (slot < 8 && (i >> 2) == slot) ? 0xff : 0;
    }
    memcpy(shown, now, sizeof now);
    number(17, 20, now[1]);
    number(29, 20, now[2]);
    glyph(35, 20, (char)('0' + now[3] % 10));
    number(37, 20, now[4]);
}

u8 view_take(u8 skill)
{
    u8 i = slot_of(skill);
    if (i == 8 || !head.counts[i]) return 0;
    number((u8)(i * 4 + 1), 21, --head.counts[i]);
    return 1;
}

void view_pause(void)
{
    word(13, 20, "  PAUSE             ", 20);
    /* linjen skrives helt forfra naeste gang */
    fresh = 1;
}

/* ---------- udsnittet ---------- */
static void window(void)
{
    u8 r;
    u16 cell = (u16)camy * head.cols + camx;
    for (r = 0; r < VIEW_ROWS; ++r, cell += head.cols) {
        fetch(BITMAP + (u16)r * 320, R_BITMAP + (u32)cell * 8, 320);
        fetch(SCREEN + (u16)r * 40, R_SCREEN + cell, VIEW_COLS);
        fetch(COLOUR + (u16)r * 40, R_COLOUR + cell, VIEW_COLS);
    }
}

static int clamp(int v, int max)
{
    return v < 0 ? 0 : v > max ? max : v;
}

/* Foelg midten af flokken; smaa udsving flytter ikke billedet. */
static u8 follow(void)
{
    u32 ax = 0, ay = 0;
    u8 i, n = 0;
    int tx, ty, oldx = camx, oldy = camy;
    for (i = 0; i < core_state[8]; ++i) {
        const u8 *l = lems + i * 16;
        if (l[13]) continue;
        ax += *(const u16 *)l;
        ay += *(const u16 *)(l + 2);
        ++n;
    }
    if (!n) return 0;
    tx = clamp((int)(ax / n / 8) - VIEW_COLS / 2, head.cols - VIEW_COLS);
    ty = clamp((int)(ay / n / 8) - VIEW_ROWS / 2, head.rows - VIEW_ROWS);
    if (tx > camx + 6) ++camx;
    else if (tx + 6 < camx) --camx;
    if (ty > camy + 2) ++camy;
    else if (ty + 2 < camy) --camy;
    return (u8)(camx != oldx || camy != oldy);
}

/* ---------- lemmingerne ---------- */
/* Otte sprites. Arbejdende lemminger foerst; er der flere gaaende, end der
   er plads til, skiftes de til at blive vist. */
static void lemmings(void)
{
    static u8 ids[60];
    u8 i, k, n = 0, busy = 0, used = 0, high = 0, enabled = 0;
    for (i = 0; i < core_state[8]; ++i) {
        const u8 *l = lems + i * 16;
        int dx = (int)*(const u16 *)l - camx * 8;
        int dy = (int)*(const u16 *)(l + 2) - camy * 8;
        if (l[13] || (u16)(dx + 12) >= 332 || (u16)dy > VIEW_ROWS * 8) continue;
        ids[n++] = i;
        if (l[6]) { k = ids[busy]; ids[busy] = i; ids[n - 1] = k; ++busy; }
    }
    if ((u8)(n - busy) > (u8)(8 - busy) && busy < 8) turn = (u8)((turn + 1) % (n - busy));
    else turn = 0;
    for (k = 0; k < n && used < 8; ++k) {
        u8 at = k < busy ? k : (u8)(busy + (u8)(k - busy + turn) % (u8)(n - busy));
        const u8 *l = lems + ids[at] * 16;
        u16 x = *(const u16 *)l, y = *(const u16 *)(l + 2), frame;
        u8 left = (u8)(l[5] & 0x80), anim[4];
        int sx, dy;
        fetch((u16)anim, R_ANIMS + (u32)(l[6] & 0x7f) * 4, 4);
        if (!anim[2]) continue;
        if (!l[6]) frame = ((x - 2) & 15) + (left ? 16 : 0);
        else {
            frame = *(const u16 *)(l + 8) + (left ? anim[3] : 0);
            if (frame >= anim[2]) frame = anim[2] - 1;
        }
        fetch(SPRITES + (u16)used * 64, R_SPRITES + (u32)((anim[0] | (u16)anim[1] << 8) + frame) * 64, 64);
        sx = (int)x - camx * 8 + 12;
        dy = (int)y - camy * 8;
        P8(0xD000 + used * 2) = (u8)sx;
        P8(0xD001 + used * 2) = (u8)(dy + 50 - 18);
        if (sx >= 256) high |= (u8)(1 << used);
        enabled |= (u8)(1 << used);
        ++used;
    }
    P8(0xD010) = high;
    P8(0xD015) = enabled;
}

/* ---------- til og fra ---------- */
u8 view_start(void)
{
    u8 i, door[3];
    u16 row = 0;
    fetch((u16)&head, R_HEADER, sizeof head);
    if (memcmp(head.magic, "L2GF", 4)) return 0;
    P8(0xD011) = 0x0B; /* sort skaerm mens der hentes */
    P8(0xD015) = 0;
    for (i = 0; i < 32; ++i, row += (u16)head.cols * 8) {
        gfx_rowlo[i] = (u8)row;
        gfx_rowhi[i] = (u8)(row >> 8);
    }
    gfx_brick = head.brick;
    gfx_dirty = 0;
    /* Start ved klappen. */
    fetch((u16)door, 0x7f001ul, 3);
    camx = clamp((int)(door[0] | (u16)door[1] << 8) / 8 - VIEW_COLS / 2, head.cols - VIEW_COLS);
    camy = clamp(door[2] / 8 - VIEW_ROWS / 2, head.rows - VIEW_ROWS);
    fetch(BITMAP + VIEW_ROWS * 320, R_PANEL_BITMAP, 5 * 320);
    fetch(SCREEN + VIEW_ROWS * 40, R_PANEL_SCREEN, 5 * 40);
    fetch(COLOUR + VIEW_ROWS * 40, R_PANEL_COLOUR, 5 * 40);
    for (i = 0; i < 8; ++i) number((u8)(i * 4 + 1), 21, head.counts[i]);
    window();
    for (i = 0; i < 8; ++i) {
        P8(SCREEN + 0x3f8 + i) = (u8)(((SPRITES & 0x3fff) >> 6) + i);
        P8(0xD027 + i) = head.colour;
    }
    P8(0xD017) = 0; P8(0xD01B) = 0; P8(0xD01D) = 0; P8(0xD01C) = 0xff;
    P8(0xD025) = head.mc1; P8(0xD026) = head.mc2;
    P8(0xD020) = 0; P8(0xD021) = head.bg;
    P8(0xDD00) = P8(0xDD00) & 0xfc; /* bank 3 */
    P8(0xD018) = 0x08;
    P8(0xD016) = 0xD8;
    P8(0xD011) = 0x3B;
    fresh = 1;
    return 1;
}

void view_frame(u8 selected)
{
    u8 moved = follow();
    if (moved || gfx_dirty) {
        gfx_dirty = 0;
        window();
    }
    lemmings();
    panel(selected);
    fresh = 0;
}

void view_off(u8 d011, u8 d016)
{
    P8(0xD015) = 0;
    P8(0xD01C) = 0;
    P8(0xDD00) |= 3; /* bank 0 */
    P8(0xD018) = 0x15;
    P8(0xD016) = d016;
    P8(0xD011) = d011;
    P8(0xD020) = 2;
    P8(0xD021) = 6;
}

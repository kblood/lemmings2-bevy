/* Spilskaermen. Banens billede, panelet og lemmingernes billeder er regnet
   om paa pc'en (crates/l2-sim/examples/c64-gfx.rs) og ligger i REU'en.
   Hvert billede hentes udsnittet med DMA ind i den skjulte skaerm,
   lemmingerne tegnes oven i (asm/bob.s), og saa skiftes der. Gravning
   retter banens billede i REU'en (asm/terrain.s).

   Skaerm A: bank 2, skaerm $8C00, bitmap $A000 (RAM under BASIC).
   Skaerm B: bank 3, skaerm $C000, bitmap $E000 (RAM under KERNAL).
   Farve-RAM er faelles; den skiftes med, naar udsnittet eller banen
   aendrer sig. Hardware-sprites: 0 er sigtekornet, 2 og 3 er rammen paa
   panelet (dobbelt stoerrelse). */
#include <stdint.h>
#include <string.h>
#include "core.h"
#include "reu.h"
#include "view.h"
#include "fx.h"
#include "pick.h"

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;

#define P8(a) (*(volatile u8 *)(a))
/* panellinjen (raekke 20), kolonner som pc'ens: navnet, og tallene efter hver sit tegn */
#define NAME_COLS 14
#define ASK_COLS 17         /* "CLICK AGAIN: NUKE" gaar til det foerste tegn */
#define ALIVE_COL 18
#define SAVED_COL 23
#define TIME_COL 28

extern u8 gfx_dirty;
extern u8 core_state[];
extern u8 fuses[];
extern volatile u8 spr_x8;  /* irq.s */

/* asm/bob.s */
extern u8 bob_frame[64], bob_x, bob_y, bob_page;
void bob_draw(void);
void bob_dye(void);

struct view_head view_head;     /* banens; hentes af start.c */
#define head view_head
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
u8 panel_mode, panel_slot;
/* det, panelet viser: navn, levende, reddede, minutter, sekunder; rammens sted og trin */
static u8 was[5], frame_at, frame_clock, frame_turn;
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
    /* evnernes antal staar en linje lavere, fri af rammen */
    u16 o = (u16)row * 320 + (u16)col * 8 + row - 19;
    u8 i, b;
    if (c >= '0' && c <= '9') bits = digit[c - '0'];
    else if (c >= 'A' && c <= 'Z') bits = letter[c - 'A'];
    else if (c == ':') bits = 0x0410;
    for (i = 0; i < 5; ++i) {
        b = wide[(bits >> (12 - 3 * i)) & 7];
        P8(bitmap_at[0] + o + i) = b;
        P8(bitmap_at[1] + o + i) = b;
    }
    P8(COLOUR + (u16)row * 40 + col) = 1;
}

void view_number(u8 col, u8 row, u8 n, u8 digits)
{
    while (digits) {
        --digits;
        glyph((u8)(col + digits), row, (char)('0' + n % 10));
        n /= 10;
    }
}

/* Rammen om det, der er valgt: evnen, eller knappen for Pause, Nuke, Fan eller Fast.
   Stregerne loeber rundt med trinnene, som pc'ens (c64-gfx.rs: frames). */
static void frame(void)
{
    u8 at = panel_mode ? (u8)(panel_mode + 7) : panel_slot, i;
    u16 shapes = panel_mode ? 256 : 0, x;
    if (at == frame_at && fx_clock == frame_clock) return;
    frame_clock = fx_clock;
    if (++frame_turn > 2) frame_turn = 0;
    for (i = 0; i < 2; ++i) {
        fetch(frame_shape[i], R_FRAMES + 64 + shapes + (u16)frame_turn * 64, 64);
        fetch(frame_shape[i] + 64, R_FRAMES + shapes, 64);
    }
    if (at == frame_at) return;
    frame_at = at;
    x = (u16)(at < 8 ? at : 8 + (at & 1)) * 32 + 24;
    P8(0xD004) = (u8)x;
    P8(0xD006) = (u8)x;
    spr_x8 = x > 255 ? 0x0c : 0;        /* i $D010 med sigtekornets (irq.s) */
    at = (u8)(50 + VIEW_ROWS * 8 + (at < 8 ? 8 : at < 10 ? 0 : 20));
    P8(0xD005) = at;
    P8(0xD007) = at;
}

void view_panel(u8 ask)
{
    const unsigned long *st = core_status();
    u8 now[5], i, n;
    now[0] = ask ? 8 : panel_slot;
    /* levende: dem, der ikke er doede; de reddede taeller med (pc Sim::alive) */
    now[2] = (u8)st[1];
    now[1] = (u8)(core_state[10] - core_state[8] + core_active + now[2]);
    now[3] = core_state[3];
    now[4] = core_state[2];
    if (now[0] != was[0]) {
        static char name[ASK_COLS];
        if (!ask) fetch((u16)name, R_NAMES + (u16)panel_slot * NAME_COLS, NAME_COLS);
        for (i = 0; i < ASK_COLS; ++i) glyph(i, 20, ask ? "CLICK AGAIN: NUKE"[i] : name[i]);
    }
    if (now[1] != was[1]) {
        n = now[1];
        if (n < 100) glyph(ALIVE_COL + 2, 20, ' ');
        view_number(ALIVE_COL, 20, n, n < 100 ? 2 : 3);
    }
    if (now[2] != was[2]) view_number(SAVED_COL, 20, now[2], 2);
    if (now[3] != was[3]) {
        view_number(TIME_COL, 20, now[3], 1);
        glyph(TIME_COL + 1, 20, ':');
    }
    if (now[4] != was[4]) view_number(TIME_COL + 2, 20, now[4], 2);
    memcpy(was, now, sizeof was);
    frame();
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

u8 view_take(u8 slot)
{
    if (!head.skills[slot] || !head.counts[slot]) return 0;
    view_number((u8)(slot * 4 + 1), 21, --head.counts[slot], 2);
    return 1;
}

u8 view_press(u8 button)
{
    if (button < 8) {
        /* en tom eller opbrugt plads kan ikke vaelges */
        if (!head.skills[button] || !head.counts[button]) return 0;
        panel_slot = button;
        panel_mode = MODE_NORMAL;
    } else {
        if (button == HIT_FAST && !core_active) return 0;
        button -= 7;
        panel_mode = panel_mode == button && button != MODE_NUKE ? MODE_NORMAL : button;
    }
    return 1;
}

u8 view_click(void)
{
    u8 got = pick_give(head.skills[panel_slot], head.counts[panel_slot]);
    if (got == PICK_GIVEN) view_take(panel_slot);
    return got;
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
            if (l[14]) at |= 0x80000000ul;      /* haar og dragt byttet; REU'en ser kun 24 bit */
            if (at != held) {
                held = at;
                fetch((u16)bob_frame, at, 64);
                if (l[14]) bob_dye();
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

/* ---------- sigtekornet og lemmingerne under det (pick.c) ---------- */
void view_cursor(u16 x, u8 y, u8 over)
{
    u16 sx = x + 24 - 11;
    u8 i;
    for (i = 0; i < 2; ++i)
        P8(screen_at[i] + 0x3f8) = (u8)(((cursor_at[i] & 0x3fff) >> 6) + (over ? 1 : 0));
    P8(0xD000) = (u8)sx;
    P8(0xD010) = (u8)(sx >> 8) | spr_x8;
    P8(0xD001) = (u8)(y + 50 - 10);
    P8(0xD015) = 0x0D;
}

u8 view_hover(u16 x, u8 y)
{
    if (y >= VIEW_ROWS * 8) return 0;
    return pick_find((u16)(camx * 8) + x, (u16)(camy * 8) + y);
}

/* ---------- til og fra ---------- */
/* Foerste billede; resten af banestarten staar i start.c, som ligger i bitmap A og er
   vaek herefter. */
void view_first(void)
{
    anim_state = 0xff;
    colour_stale = 1;
    memset(was, 0xff, sizeof was);
    frame_at = 0xff;
    shown = 1;
    view_render();
    P8(0xD016) = 0xD8;
    P8(0xD011) = 0x3B;
}

void view_off(u8 d011, u8 d016)
{
    P8(0xD015) = 0;
    spr_x8 = 0;
    P8(0xDD00) |= 3; /* bank 0 */
    P8(0xD018) = 0x15;
    P8(0xD016) = d016;
    P8(0xD011) = d011;
    P8(0xD020) = 2;
    P8(0xD021) = 6;
}

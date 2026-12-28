/* Lemmings 2 paa C64. Reglerne er de samme som paa pc (crates/l2-sim,
   haandoversat til 6502 i asm/); her er styring og takt under spillet, view.c
   tegner spilskaermen, og front.c er menuerne. Kraever en REU. */
#include <stdint.h>
#include <string.h>
#include <stdio.h>
#include "front.h"
#include "uci.h"
#include "intro/intro.h"
#include "core.h"
#include "reu.h"
#include "view.h"

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;

#define P8(a) (*(volatile u8 *)(a))
#define P16(a) (*(volatile u16 *)(a))

/* ---------- irq.s og sound.s ---------- */
/* irq.s: musik, lydeffekter og mus */
extern volatile u8 sfx, mhead, mtail, mouse_live, mouse_moved, mouse_click, spr_on, cury;
extern volatile u16 curx;
extern u8 mring[1024];    /* i RAM under I/O: kun DMA med reu_transfer_ram */
void irq_install(void);
extern u8 core_state[];
/* swap.s: kernen og menuerne deler samme RAM; skift, foer den anden kaldes */
void swap_front(void);
void swap_kernel(void);

static void reu_set(u8 cmd, const u8 *c64, u32 addr, u16 len)
{
    reu_cmd = cmd;
    reu_c64 = (unsigned)c64;
    reu_addr[0] = (u8)addr;
    reu_addr[1] = (u8)(addr >> 8);
    reu_addr[2] = (u8)(addr >> 16);
    reu_len = len;
}

static void reu(u8 cmd, const u8 *c64, u32 addr, u16 len)
{
    reu_set(cmd, c64, addr, len);
    reu_transfer();
}
#define STASH 0x90 /* C64 -> REU */
#define FETCH 0x91 /* REU -> C64 */

/* mindst 512 KB: bank 0 og bank 4 skal kunne holde hver sin vaerdi */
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

/* C64 Ultimate kan koere hurtigere end 1 MHz, naar "Turbo Control" staar
   paa "C64U Turbo Registers". Paa andre maskiner sker der ingenting.
   Under indlaesning koeres der 1 MHz: uci.c taeller sin ventetid. */
static void turbo(u8 on)
{
    P8(0xD031) = on ? 15 : 0;
}

/* ---------- banedata fra SD/USB (pack.py, uci.c) ---------- */
#define LEVEL_BYTES 0x80000ul

static const char *pak_path;    /* den pakke, der sidst blev aabnet */

static u8 open_pak(void)
{
    static const char *const paks[] = {
        "/SD/lemmings2/l2levels.pak",        "/SD/C64/lemmings2/l2levels.pak",
        "/USB0L0/lemmings2/l2levels.pak",    "/USB0L0/C64/lemmings2/l2levels.pak",
        "/USB0L1/lemmings2/l2levels.pak",    "/USB0L1/C64/lemmings2/l2levels.pak",
        "/Usb0/lemmings2/l2levels.pak",      "/Usb1/lemmings2/l2levels.pak",
        "/Temp/l2levels.pak",
    };
    u8 i;
    for (i = 0; i < sizeof paks / sizeof paks[0]; ++i)
        if (!uci_open(paks[i])) break;
    if (i == sizeof paks / sizeof paks[0]) return 0;
    pak_path = paks[i];
    return 1;
}

/* Uden Command Interface (VICE): banen kopieres fra VICE_LEVELS, hvis den er
   lagt dertil (vice.sh). Ellers bruges det, der ligger i REU'en, medmindre den
   er maerket som en anden bane ($7F053). */
static u8 copy_level(u8 level)
{
    static u8 b[4];
    u32 from = VICE_LEVELS + level * LEVEL_BYTES, o;
    reu(FETCH, b, from + 0x30000ul, 4);
    /* kun Classic-banerne ligger paa VICE_LEVELS; laengere oppe er der andet */
    if (level >= 10 || memcmp(b, "L2GF", 4)) {
        reu(FETCH, b, 0x7f053ul, 2);
        return (u8)(b[0] != 0xB5 || b[1] == level);
    }
    for (o = 0; o < LEVEL_BYTES; o += 0x200) {
        reu(FETCH, (u8 *)0x9e00, from + o, 0x200);
        reu(STASH, (u8 *)0x9e00, o, 0x200);
    }
    return 1;
}

/* Henter banens REU-billede. 0 = filen eller banen mangler. */
static u8 load_level(u8 level)
{
    u8 ok;
    if (!uci_present()) {
        turbo(1);
        ok = copy_level(level);
        turbo(0);
        return ok;
    }
    if (!open_pak()) return 0;
    ok = (u8)(!uci_seek(level * LEVEL_BYTES) && !uci_load_reu(0, LEVEL_BYTES));
    uci_close();
    return ok;
}

/* ---------- musik ---------- */
/* REU $80000 (build/music.bin): "L2MU", u16 billeder i titel- og slutmelodien;
   melodierne paa +$10 og +$20000 med 16 byte pr. billede. Stammernes tolv
   (build/tunes.bin) har hver en plads a $18000 med "L2TU", u16 billeder og
   registrene fra +16. Pladserne krydser ingen 512 KB-graense. I l2levels.pak
   ligger music.bin efter banerne og tunes.bin paa TUNES_PAK; uden Command
   Interface skal begge vaere lagt i REU'en (image.py). */
#define MUSIC 0x80000ul
#define TUNES_PAK 0x4840000ul
#define TUNE_SLOT 0x18000ul
#define TRIBES 12
#define TITLE TRIBES            /* 0..11 er stammerne */
#define ENDING (TRIBES + 1)
#define SILENT 255
/* pladsernes REU-adresser / 256 */
static const u16 tune_slot[TRIBES] = {
    0xB000, 0xB180, 0xB300, 0xB480, 0xB600,
    0xB800, 0xB980, 0xBB00, 0xBC80, 0xBE00,
    0x5000, 0x5180,
};
static u16 title_len, ending_len, tune_len, tune_pos;
static u32 tune_at;
static u8 tune = SILENT;
static u8 tune_head[8];

static void music_load(void)
{
    if (uci_present() && open_pak()) {
        u32 at = TUNES_PAK;
        u8 i;
        if (!uci_seek(120 * LEVEL_BYTES)) uci_load_reu(MUSIC, 0x40000ul);
        for (i = 0; i < TRIBES; ++i, at += TUNE_SLOT)
            if (!uci_seek(at)) uci_load_reu((u32)tune_slot[i] << 8, TUNE_SLOT);
        uci_close();
    }
    reu(FETCH, tune_head, MUSIC, 8);
    if (memcmp(tune_head, "L2MU", 4)) return;
    title_len = (u16)(tune_head[4] | (u16)tune_head[5] << 8);
    ending_len = (u16)(tune_head[6] | (u16)tune_head[7] << 8);
}

static void music_fill(void)
{
    if (!tune_len) return;
    for (;;) {
        u8 h = mhead;
        u16 n = (u8)(mtail - h - 1) & 63, left = tune_len - tune_pos;
        if (n < 8) return;
        if (n > 64u - h) n = 64u - h;
        if (n > left) n = left;
        reu_set(FETCH, mring + (u16)h * 16, tune_at + (u32)tune_pos * 16, (u16)(n * 16));
        reu_transfer_ram();
        tune_pos += n;
        if (tune_pos >= tune_len) tune_pos = 0;
        mhead = (u8)((h + n) & 63);
    }
}

static void music_select(u8 t)
{
    if (t == tune) return;
    tune = t;
    tune_pos = 0;
    tune_len = 0;               /* SILENT, eller melodien mangler */
    if (t == TITLE) {
        tune_at = MUSIC + 0x10ul;
        tune_len = title_len;
    } else if (t == ENDING) {
        tune_at = MUSIC + 0x20000ul;
        tune_len = ending_len;
    } else if (t < TRIBES) {
        tune_at = (u32)tune_slot[t] << 8;
        reu(FETCH, tune_head, tune_at, 8);
        if (!memcmp(tune_head, "L2TU", 4))
            tune_len = (u16)(tune_head[4] | (u16)tune_head[5] << 8);
        tune_at += 16;
    }
    __asm__ volatile("sei");
    mtail = mhead;
    P8(0xD404) = 0; P8(0xD40B) = 0; P8(0xD412) = 0;
    __asm__ volatile("cli");
    music_fill();
}

/* ---------- takten ---------- */
/* CIA2: timer A taeller et skaermbillede i 1 MHz-cyklusser (ogsaa med turbo),
   timer B taeller billederne. */
static u16 frame_count(void)
{
    u8 hi, lo;
    do {
        hi = P8(0xDD07);
        lo = P8(0xDD06);
    } while (hi != P8(0xDD07));
    return (u16)~(lo | (u16)hi << 8);
}

static void frame_timer(u8 pal)
{
    u16 cycles = pal ? 19656 : 17095;
    P8(0xDD0E) = 0;
    P8(0xDD0F) = 0;
    P16(0xDD04) = cycles - 1;
    P16(0xDD06) = 0xFFFF;
    P8(0xDD0F) = 0x51;
    P8(0xDD0E) = 0x11;
}

/* ---------- joystick port 2 og tastatur ---------- */
#ifdef SCRIPT
static u16 script_zero;      /* tabellens tider taeller fra banens start */
static u8 script_give;       /* 1 + (lemming << 3 | evnens plads) fra tabellen */
#endif

static u8 mouse_held;       /* musens venstre knap er nede */

/* 1 + evnens plads (0-7), eller 0 */
static u8 key_skill;

/* tast: linje paa $DC01 (bit 3-5) og kolonne paa $DC00 (bit 0-2) */
#define K(row, col) ((row) << 3 | (col))
static u8 key(u8 k)
{
    P8(0xDC01) = (u8)~(1 << (k >> 3));
    return (u8)!(P8(0xDC00) & (1 << (k & 7)));
}

static u16 read_input(void)
{
    /* Q W E A S D Z X og 1-8 vaelger evne */
    static const u8 letters[8] = { K(6,7), K(1,1), K(6,1), K(2,1), K(5,1), K(2,2), K(4,1), K(7,2) };
    static const u8 digits[8] = { K(0,7), K(3,7), K(0,1), K(3,1), K(0,2), K(3,2), K(0,3), K(3,3) };
    u16 in;
    u8 i, joy, mouse;
    __asm__ volatile("sei");    /* afbrydelsen laeser musen paa samme porte */
    P8(0xDC02) = 0x00;          /* port A og joystick 2: indgange */
    P8(0xDC03) = 0x00;
    mouse = (u8)(~P8(0xDC01) & 0x11);
    mouse_held = (u8)(mouse & 0x10);
    P8(0xDC03) = 0xFF;
    P8(0xDC01) = 0xFF;
    joy = (u8)(~P8(0xDC00) & 0x1F);
#ifdef SCRIPT
    /* Proever uden joystick: tabel i REU af {u16 billede, u8 joystick}. */
    {
        static u8 row[4];
        static u16 at;
        static u8 held;
        reu(FETCH, row, 0x7f800ul + (u32)at * 4, 4);
        if ((u16)(frame_count() - script_zero) >= (row[0] | (u16)row[1] << 8)) {
            held = row[2];
            if (held & 0x80) {          /* byte 3: giv en evne uden at sigte */
                script_give = (u8)(row[3] + 1);
                held = 0;
            }
            ++at;
        }
        joy = held;
    }
#endif
    in = joy;
    key_skill = 0;
    if (!joy && !mouse) {       /* joystick, mus og taster deler linjer */
        for (i = 0; i < 8; ++i)
            if (key(letters[i]) || key(digits[i])) key_skill = (u8)(i + 1);
        if (key(K(4,7))) in |= IN_PAUSE;        /* mellemrum */
        if (key(K(1,2))) in |= IN_AGAIN;        /* R */
        if (key(K(5,2))) in |= IN_FAN;          /* F */
        if (key(K(4,4)) || key(K(7,7))) in |= IN_MENU;  /* M, RUN/STOP */
        if (key(K(1,0))) in |= IN_FIRE;         /* RETURN */
        {
            u8 shift = (u8)(key(K(7,1)) || key(K(4,6)));
            if (key(K(2,0))) in |= shift ? IN_LEFT : IN_RIGHT;
            if (key(K(7,0))) in |= shift ? IN_UP : IN_DOWN;
        }
    }
    P8(0xDC01) = 0xFF;
    P8(0xDC02) = 0xC0;          /* POT-indgangene tilbage til port 1 */
    P8(0xDC00) = 0x40;
    __asm__ volatile("cli");
    return in;
}

/* ---------- spillet ---------- */
#define S_FRONT 0             /* menuerne (front.c) */
#define S_PLAY 2

static u8 state, level;
static u8 mouse_used;           /* musen scroller ved kanten */
static u8 starting;             /* banen skal hentes og startes */
static u8 showing;              /* spilskaermen er fremme */
static u8 vic11, vic16;
static unsigned long m1out[2];
unsigned char g_minutes;        /* core_set_minutes laeser den */
static u16 gold_loss;
#ifdef AUTOTEST
static u16 passes;
#endif

static u8 speed, scroll_wait;
static u8 skill, paused, fast, armed, pending, acc, per_pass, sel_sent, gives;
/* Musen til stammernes kerne: viften valgt, knappen holdes, og et tryk, der
   endnu ikke er naaet til et trin. */
static u8 fan_mode, pointer_held, pointer_hit, pointer_down;

/* Testudgaven spiller banens loesning fra REU $7F100 (u32 antal, saa poster
   af u16 pass, u8 lemming, u8 plads). I spillet maa den ikke koeres. */
#ifdef AUTOTEST
static u8 plan[100], plan_at;
static void plan_step(void)
{
    u8 n = plan[0] > 24 ? 24 : plan[0];
    while (plan_at < n) {
        u8 *e = plan + 4 + plan_at * 4;
        u16 at = (u16)(e[0] | (u16)e[1] << 8);
        if (at > passes) break;
        if (at == passes) core_plan(e[2], e[3]);
        ++plan_at;
    }
}
#endif

/* Status til REU $7E100, som test/autplay.sh laeser. */
static void report(void)
{
    static u8 sb[9];
    static u8 seen_exit, turns;
    u8 i;
    if (core_fast)
        for (i = 0; i < core_state[8]; ++i)
            if (lems[i * 16 + 6] >= 0x50 && lems[i * 16 + 6] <= 0x5b) seen_exit = 1;
    sb[0] = 4;
    sb[1] = seen_exit;
    sb[2] = core_state[10];
    sb[3] = ++turns;
    sb[4] = (u8)core_status()[2];
    sb[5] = (u8)core_status()[1];
    sb[6] = sel_sent;
    sb[7] = gives;
    sb[8] = 0;
    reu(STASH, sb, 0x7e100ul, 9);
#ifdef SCRIPT
    {
        static u8 at[4];
        at[0] = (u8)curx;
        at[1] = (u8)(curx >> 8);
        at[2] = cury;
        at[3] = core_active;
        reu(STASH, at, 0x7e110ul, 4);
    }
#endif
}

static void no_data(void)
{
    swap_front();
    front_no_data();
}

static void start_level(void)
{
    u8 b[2];
    turbo(0);
    if (!load_level(level)) {
        no_data();
        state = S_FRONT;
        return;
    }
    swap_kernel();
    reu(FETCH, b, 0x7f000ul, 1);
    g_minutes = b[0];
    reu(FETCH, b, 0x7f050ul, 2);
    gold_loss = (u16)(b[0] | (u16)b[1] << 8);
    core_init(m1out);
    if (core_missing == CORE_NO_OVERLAY) {  /* stammens kode mangler */
        no_data();
        state = S_FRONT;
        return;
    }
    core_set_minutes();
    hash_on = 0;                /* hash bruges kun af paritetsproeverne */
    /* proever kan bede om flere end stammens 60 (hoejst 100) */
    reu(FETCH, b, 0x7f052ul, 1);
    if (b[0] && b[0] <= 100) core_state[10] = b[0];
#ifdef AUTOTEST
    passes = 0;
    reu(FETCH, plan, 0x7f100ul, sizeof plan);
    plan_at = 0;
#endif
    paused = fast = armed = pending = acc = 0;
    fan_mode = pointer_held = pointer_hit = pointer_down = 0;
}

static void end_level(void)
{
    u8 saved = (u8)core_status()[1];
    report();                   /* mens kernen er her */
    swap_front();
    front_result(level, saved, core_state[10], (int)gold_loss);
    state = S_FRONT;
}

/* Musen og billedets sted til kernen foer et trin (pc game.rs take_input).
   Et tryk, der gav en evne, naar ikke herned. */
static void pointer(void)
{
    int x, y;
    view_origin(&x, &y);
    kmouse_x = (unsigned)(x + (int)curx);
    kmouse_y = (unsigned)(y + cury);
    kview_x = (unsigned)(x - 16);
    kview_y = (unsigned)(y - 16);
    if (!pointer_held) pointer_down = 0;
    kmouse_keys = (u8)(((pointer_hit || pointer_down) ? 1 : 0) | (fan_mode ? 2 : 0));
    if (pointer_hit) pointer_down = 1;
    pointer_hit = 0;
}

/* Sigtekorn, scrolling, evner og knapper. Returnerer 1, hvis billedet skal
   tegnes om. */
static u8 control(u16 held, u16 pressed, u8 frames)
{
    u8 redraw = 0, can = 0, i;
    int target;
    int8_t sx = 0, sy = 0;

    /* sigtekornet: langsomt i starten, saa hurtigere */
    if (held & (IN_UP | IN_DOWN | IN_LEFT | IN_RIGHT)) {
        for (i = 0; i < frames; ++i) {
            u8 step;
            if (speed < 24) ++speed;
            step = (u8)(1 + speed / 8);
            if (held & IN_LEFT) curx = curx > step ? curx - step : 0;
            if (held & IN_RIGHT) curx = curx + step < 319 ? curx + step : 319;
            if (held & IN_UP) cury = cury > step ? cury - step : 0;
            if (held & IN_DOWN) cury = cury + step < 199 ? (u8)(cury + step) : 199;
        }
    } else speed = 0;

    /* scroll, naar man bliver ved mod en kant */
    if ((held & IN_LEFT) && curx < 8) sx = -1;
    if ((held & IN_RIGHT) && curx > 311) sx = 1;
    if ((held & IN_UP) && cury < 8) sy = -1;
    if ((held & IN_DOWN) && cury > 191) sy = 1;
    if (held & (IN_UP | IN_DOWN | IN_LEFT | IN_RIGHT)) mouse_used = 0;
    if (mouse_moved) { mouse_moved = 0; mouse_used = 1; }
    if (mouse_used) {
        if (curx < 2) sx = -1;
        if (curx > 317) sx = 1;
        if (cury < 2) sy = -1;
        if (cury > 197) sy = 1;
    }
    scroll_wait = (u8)(scroll_wait > frames ? scroll_wait - frames : 0);
    if ((sx || sy) && !scroll_wait) {
        redraw |= view_scroll(sx, sy);
        scroll_wait = 2;
    }

    if (key_skill) skill = view_skill((u8)(key_skill - 1));
#ifdef SCRIPT
    if (script_give && !pending) {
        u8 g = (u8)(script_give - 1);
        script_give = 0;
        skill = view_skill((u8)(g & 7));
        if (view_take(skill)) {
            core_give((u8)(g >> 3), skill);
            pending = 1;
            sel_sent = skill;
            ++gives;
        }
    }
#endif
    if (pressed & IN_PAUSE) paused ^= 1;
    if (pressed & IN_FAN && tribe) fan_mode ^= 1;
    target = view_pick(curx, cury, skill, &can);
    if (pressed & IN_FIRE) {
        int button = view_button(curx, cury);
        if (button >= 0 && button < 8) skill = view_skill((u8)button);
        else if (button == HIT_PAUSE) paused ^= 1;
        else if (button == HIT_FAST) fast ^= 1;
        else if (button == HIT_FAN) fan_mode = (u8)(tribe && !fan_mode);
        else if (button == HIT_NUKE) {
            /* som i originalen skal der to tryk til */
            if (armed) { sfx = 3; end_level(); }
            else armed = 100;
        } else if (button >= 0) {
        } else if (tribe && (fan_mode || aiming != 0xff)) {
            pointer_hit = 1;        /* klikket er viftens eller sigtets */
        } else if (target >= 0 && can && !pending && !(tribe && aim_lock) && view_take(skill)) {
            core_give((u8)target, skill);
            pending = 1;            /* een evne pr. trin */
            sfx = 1;
            sel_sent = skill;
            ++gives;
        } else pointer_hit = 1;     /* gynger, kanoner og kontakter */
    }
    /* holdt knap paa banen: kun til viften, sigtet og kanonerne */
    pointer_held = (u8)((held & IN_FIRE || mouse_held) && cury < 160);
    armed = (u8)(armed > frames ? armed - frames : 0);
    view_cursor(curx, cury, (u8)(target >= 0));
    return redraw;
}

static void play(u16 held, u16 pressed, u8 frames)
{
    u8 redraw, steps = 0, per;
    redraw = control(held, pressed, frames);
    if (state != S_PLAY) return;
    per = fast ? 1 : per_pass;
    if (!paused) acc = (u8)(acc + frames);
    /* bliver tegningen for langsom, saenkes tempoet i stedet for at hakke */
    while (acc >= per && steps < 2 && !(u8)core_status()[2]) {
#ifdef AUTOTEST
        plan_step();
#endif
        if (tribe) pointer();
        core_pass(m1out);
#ifdef AUTOTEST
        ++passes;
#endif
        music_fill();
        ++steps;
        acc -= per;
        pending = 0;
    }
    if (acc > per) acc = per;
    if (steps || redraw || view_dirty()) view_render();
    music_fill();
    view_panel(skill, armed ? SAY_NUKE : paused ? SAY_PAUSE : fan_mode ? SAY_FAN : SAY_NOTHING);
    if ((u8)core_status()[2]) end_level();
}

int main(void)
{
    u16 last, previous = 0, stable = 0;
    u8 pal, front_on = 1;
    if (!reu_ok()) {
        /* smaa bogstaver vises som store i tegnsaettet */
        puts("lemmings 2 kraever en reu\npaa mindst 8 mb.");
        for (;;) ;
    }
    pal = P8(0x02A6);               /* KERNAL: 0 = NTSC, 60 billeder i sekundet */
    per_pass = pal ? 4 : 5;         /* 12,5 og 12 trin i sekundet */
    __asm__ volatile("sei");
    vic11 = P8(0xD011) & 0x7F;  /* bit 8 af raster-afbrydelsens linje */
    vic16 = P8(0xD016);
    P8(0x01) = 0x37;
    P8(0xDD02) |= 3;
    view_off(vic11, vic16);
    P8(0xD011) = 0x0B;          /* sort skaerm mens der hentes */
    music_load();
    curx = 144;                 /* paa PLAY, og ved siden af forhaandsvisningens pile, */
    cury = 152;                 /* saa to tryk paa fire starter banen */
    irq_install();
    frame_timer(pal);
#ifdef AUTOTEST
    /* test/autplay.sh: spil banen i REU'en uden billede, saa hurtigt det gaar */
    reu(FETCH, &core_fast, 0x7f040ul, 1);
    if (core_fast == 1) {
        P8(0xD011) &= 0xEF;
        state = S_PLAY;
        start_level();
        while (!(u8)core_status()[2]) {
            plan_step();
            core_pass(m1out);
            if (!(++passes & 31) || (u8)core_status()[2]) report();
        }
        for (;;) ;
    }
    core_fast = 0;
#endif
    /* skaermbillederne ligger efter de 120 baner og 256 KB musik i pakken */
    swap_front();
    if (!front_init(pak_path, 120 * LEVEL_BYTES + 0x40000ul)) {
        view_off(vic11, vic16);
        puts("mangler skaermbillederne (front.bin)\ni reu'en. se c64/lagring.md.");
        for (;;) ;
    }
#if !defined(AUTOTEST) && !defined(SCRIPT)
    intro_run(pak_path);        /* springes over med fire eller RETURN (intro/) */
#endif
    front_show();
    front_open(-1);
    /* uden Command Interface (VICE) ligger kun nogle baner i REU'en; startprogrammet
       skriver den valgtes nummer i $7F053-54, og saa aabnes den */
    {
        static u8 chosen[2];
        reu(FETCH, chosen, 0x7f053ul, 2);
        if (chosen[0] == 0xB5 && chosen[1] < 120) front_open(chosen[1]);
    }
    turbo(1);
    last = frame_count();
    for (;;) {
        u16 now, raw, held, pressed;
        u8 frames;
        do {
            music_fill();
            now = frame_count();
        } while (now == last);
        frames = (u8)(now - last > 8 ? 8 : now - last);
        last = now;

        /* to ens laesninger foer en aendring tros */
        raw = read_input();
        held = raw == previous ? raw : stable;
        previous = raw;
        pressed = held & ~stable;
        stable = held;
        {   /* museklik er husket af afbrydelsen, ogsaa naar loekken er langsom */
            u8 click;
            __asm__ volatile("sei");
            click = mouse_click;
            mouse_click = 0;
            __asm__ volatile("cli");
            if (click & 0x10) pressed |= IN_FIRE;
            if (click & 0x01) pressed |= IN_PAUSE;
        }
        mouse_live = 1;
        if (state != S_PLAY) {
            int n;
            music_select(front_ending ? ENDING : TITLE);
            if (!front_on) {
                front_on = 1;
                turbo(1);
                swap_front();
                front_show();
            }
            n = front_tick(held, pressed, frames);
            if (n >= 0) {
                level = (u8)n;
                state = S_PLAY;
                starting = 1;
                front_on = 0;
            }
            continue;
        }
        front_on = 0;
        if (starting) {
            static u8 b;
            starting = 0;
            music_select(SILENT);
            spr_on = 0;
            P8(0xD015) = 0;
            start_level();
            if (state != S_PLAY) continue;
            /* kampagnen: saa mange som blev reddet paa banen foer */
            reu(FETCH, &b, 0x7f052ul, 1);
            if (!b) core_state[10] = front_total(level);
            showing = view_start();
            if (!showing) {
                no_data();
                state = S_FRONT;
                continue;
            }
            skill = view_skill(0);
            curx = 160;
            cury = 80;
            turbo(1);
            spr_on = 1;
            music_select(level / 10);     /* banens stamme */
            last = frame_count();
#ifdef SCRIPT
            script_zero = last;
#endif
        } else {
            if (pressed & IN_AGAIN) starting = 1;
            else if (pressed & IN_MENU) {
                swap_front();
                front_open(-1);
                state = S_FRONT;
            } else if (showing) {
                play(held, pressed, frames);
                if (state == S_PLAY) report();  /* ellers er kernen skiftet ud */
            }
        }
        if (showing && (starting || state != S_PLAY)) {
            spr_on = 0;
            view_off(vic11, vic16);
            P8(0xD011) &= 0xEF; /* sort indtil naeste billede */
            turbo(1);
            showing = 0;
        }
    }
}

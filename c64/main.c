/* Lemmings 2 paa C64. Reglerne er de samme som paa pc (crates/l2-sim,
   haandoversat til 6502 i asm/); her er titel, menu, styring og takt, og
   view.c tegner spilskaermen. Kraever en REU. */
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

/* ---------- irq.s og sound.s ---------- */
/* irq.s: musik, lydeffekter og mus */
extern volatile u8 sfx, mhead, mtail, mouse_live, mouse_moved, mouse_click, spr_on, cury;
extern volatile u16 curx;
extern u8 mring[1024];
void irq_install(void);
extern u8 core_state[];

static void reu(u8 cmd, const u8 *c64, u32 addr, u16 len)
{
    reu_cmd = cmd;
    reu_c64 = (unsigned)c64;
    reu_addr[0] = (u8)addr;
    reu_addr[1] = (u8)(addr >> 8);
    reu_addr[2] = (u8)(addr >> 16);
    reu_len = len;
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
static u8 data_missing;

/* Henter banens REU-billede. Uden Command Interface (VICE, eller slaaet fra)
   bruges det, der allerede ligger i REU'en. 0 = filen eller banen mangler. */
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
    return (u8)(i < sizeof paks / sizeof paks[0]);
}

static u8 load_level(u8 level)
{
    u8 ok;
    if (!uci_present()) return 1;
    if (!open_pak()) return 0;
    ok = (u8)(!uci_seek(level * LEVEL_BYTES) && !uci_load_reu(0, LEVEL_BYTES));
    uci_close();
    return ok;
}

/* ---------- musik ---------- */
/* REU $80000: "L2MU", u16 billeder i titelmelodien, u16 i banens; melodierne
   ligger paa +$10 og +$20000 med 16 byte pr. billede. Ligger efter banerne i
   l2levels.pak; uden Command Interface skal den vaere lagt i REU'en. */
#define MUSIC 0x80000ul
#define SILENT 255
static u16 tune_len[2], tune_pos;
static u8 tune = SILENT;

static void music_load(void)
{
    static u8 head[8];
    if (uci_present() && open_pak()) {
        if (!uci_seek(120 * LEVEL_BYTES)) uci_load_reu(MUSIC, 0x40000ul);
        uci_close();
    }
    reu(FETCH, head, MUSIC, 8);
    if (memcmp(head, "L2MU", 4)) return;
    tune_len[0] = (u16)(head[4] | (u16)head[5] << 8);
    tune_len[1] = (u16)(head[6] | (u16)head[7] << 8);
}

static void music_fill(void)
{
    if (tune == SILENT || !tune_len[tune]) return;
    for (;;) {
        u8 h = mhead;
        u16 n = (u8)(mtail - h - 1) & 63, left = tune_len[tune] - tune_pos;
        if (n < 8) return;
        if (n > 64u - h) n = 64u - h;
        if (n > left) n = left;
        reu(FETCH, mring + (u16)h * 16,
            MUSIC + (tune ? 0x20000ul : 0x10ul) + (u32)tune_pos * 16, (u16)(n * 16));
        tune_pos += n;
        if (tune_pos >= tune_len[tune]) tune_pos = 0;
        mhead = (u8)((h + n) & 63);
    }
}

static void music_select(u8 t)
{
    if (t == tune) return;
    tune = t;
    tune_pos = 0;
    __asm__ volatile("sei");
    mtail = mhead;
    P8(0xD404) = 0; P8(0xD40B) = 0; P8(0xD412) = 0;
    __asm__ volatile("cli");
    music_fill();
}

/* ---------- tekst ---------- */
/* Titel, menu og resultat er almindelig tekst: bank 0, skaerm $0400. */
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
#define IN_UP     0x0001
#define IN_DOWN   0x0002
#define IN_LEFT   0x0004
#define IN_RIGHT  0x0008
#define IN_FIRE   0x0010
#define IN_PAUSE  0x0020
#define IN_AGAIN  0x0040
#define IN_MENU   0x0080

#ifdef SCRIPT
static u16 script_zero;      /* tabellens tider taeller fra banens start */
#endif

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
#define S_TITLE 0
#define S_MENU 1
#define S_PLAY 2
#define S_RESULT 4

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
static u8 saved, total;

static u8 speed, scroll_wait;
static u8 skill, paused, fast, armed, pending, acc, per_pass, sel_sent, gives;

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

static void start_level(void)
{
    u8 b[2];
    turbo(0);
    if (!load_level(level)) {
        data_missing = 1;
        state = S_MENU;
        return;
    }
    reu(FETCH, b, 0x7f000ul, 1);
    g_minutes = b[0];
    reu(FETCH, b, 0x7f050ul, 2);
    gold_loss = (u16)(b[0] | (u16)b[1] << 8);
    core_init(m1out);
    if (core_missing == CORE_NO_OVERLAY) {  /* stammens kode mangler */
        data_missing = 1;
        state = S_MENU;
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
}

static void end_level(void)
{
    saved = (u8)core_status()[1];
    total = core_state[10];
    state = S_RESULT;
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
    if (pressed & IN_PAUSE) paused ^= 1;
    target = view_pick(curx, cury, skill, &can);
    if (pressed & IN_FIRE) {
        int button = view_button(curx, cury);
        if (button >= 0 && button < 8) skill = view_skill((u8)button);
        else if (button == HIT_PAUSE) paused ^= 1;
        else if (button == HIT_FAST) fast ^= 1;
        else if (button == HIT_NUKE) {
            /* som i originalen skal der to tryk til */
            if (armed) { sfx = 3; end_level(); }
            else armed = 100;
        } else if (target >= 0 && can && !pending && view_take(skill)) {
            core_give((u8)target, skill);
            pending = 1;            /* een evne pr. trin */
            sfx = 1;
            sel_sent = skill;
            ++gives;
        }
    }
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
    view_panel(skill, armed ? SAY_NUKE : paused ? SAY_PAUSE : SAY_NOTHING);
    if ((u8)core_status()[2]) end_level();
}

static void title(u16 pressed)
{
    centred(2, "LEMMINGS 2");
    centred(4, "PA C64");
    centred(8, "TRYK FIRE");
    if (pressed & IN_FIRE) state = S_MENU;
}

static void menu(u16 pressed)
{
    static const char *const tribes[12] = {
        "CLASSIC", "BEACH", "CAVELEM", "CIRCUS", "EGYPTIAN", "HIGHLAND",
        "MEDIEVAL", "OUTDOOR", "POLAR", "SHADOW", "SPACE", "SPORTS"
    };
    u8 i, tribe = (u8)(level / 10), lev = (u8)(level % 10);
    if (mouse_moved) {          /* musen peger paa en linje */
        u8 row = (u8)(cury / 8);
        mouse_moved = 0;
        if (row >= 4 && row < 14) {
            lev = (u8)(row - 4);
            level = (u8)(tribe * 10 + lev);
        }
    }
    centred(1, "VAELG BANE");
    text(14, 2, "            ");
    centred(2, tribes[tribe]);
    for (i = 0; i < 10; ++i) {
        text(14, (u8)(4 + i), (i == lev) ? ">" : " ");
        text(16, (u8)(4 + i), "BANE ");
        num(21, (u8)(4 + i), (u16)(i + 1), 2);
    }
    if (data_missing) centred(15, "INGEN BANEDATA PA SD/USB");
    centred(16, "OP/NED: STAMME  FIRE: START");
    /* kernen har kun Classic-evnerne og deres banebredde */
    centred(18, tribe ? "KUN CLASSIC KAN SPILLES ENDNU" : "                             ");
    centred(20, "JOYSTICK 2: SIGTEKORN, FIRE: GIV");
    centred(21, "MOD KANTEN: SCROLL");
    centred(22, "1-8 EVNE  SPACE PAUSE  R FORFRA  M MENU");
    if (pressed & IN_LEFT) level = (u8)(lev == 0 ? level + 9 : level - 1);
    if (pressed & IN_RIGHT) level = (u8)(lev == 9 ? level - 9 : level + 1);
    if (pressed & IN_UP) level = (u8)(level >= 10 ? level - 10 : level + 110);
    if (pressed & IN_DOWN) level = (u8)(level >= 110 ? level - 110 : level + 10);
    if (pressed & IN_FIRE) { state = S_PLAY; starting = 1; data_missing = 0; }
}

static void result(u16 pressed)
{
    u8 lost = (u8)(total - saved), won = 0;
    const char *medal = "-";
    if (saved) {
        if (lost <= gold_loss) medal = "GULD";
        else if (lost > total / 2) medal = "BRONZE";
        else medal = "SOLV";
        won = (u8)(medal[0] == 'G' || medal[0] == 'S');
    }
    centred(6, won ? "VUNDET" : "TABT");
    text(12, 10, "REDDET ");
    num(19, 10, saved, 3);
    text(23, 10, "AF ");
    num(26, 10, total, 3);
    centred(12, medal);
    centred(15, won ? "FIRE: NAESTE BANE" : "FIRE: PROEV IGEN");
    centred(17, "VENSTRE: MENU");
    if (pressed & IN_FIRE) {
        if (won) level = (u8)((level + 1) % 120);
        state = S_PLAY;
        starting = 1;
    }
    if (pressed & IN_LEFT) state = S_MENU;
    if (pressed & IN_AGAIN) { state = S_PLAY; starting = 1; }
}

int main(void)
{
    u16 last, previous = 0, stable = 0;
    u8 pal, drawn = 255, drawn_level = 255;
    if (!reu_ok()) {
        puts("LEMMINGS 2 KRAEVER EN REU\nPAA MINDST 512 KB.");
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
    music_load();
    curx = 160;
    cury = 80;
    irq_install();
    frame_timer(pal);
    /* uden Command Interface (VICE) ligger kun een bane i REU'en; startprogrammet
       skriver dens nummer i $7F053-54, saa menuen viser den rigtige */
    {
        static u8 chosen[2];
        reu(FETCH, chosen, 0x7f053ul, 2);
        if (chosen[0] == 0xB5 && chosen[1] < 120) level = chosen[1];
    }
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
        if (state != S_PLAY) music_select(0);

        if (state != drawn || level != drawn_level) {
            drawn = state;
            drawn_level = level;
            if (state != S_PLAY) memset((void *)0x0400, 32, 1000);
        }
        switch (state) {
        case S_TITLE:
            title(pressed);
            break;
        case S_MENU:
            menu(pressed);
            break;
        case S_PLAY:
            if (starting) {
                starting = 0;
                music_select(SILENT);
                spr_on = 0;
                start_level();
                if (state != S_PLAY) break;
                showing = view_start();
                if (!showing) {
                    centred(12, "INGEN GRAFIK I BANEDATA");
                    centred(14, "M: MENU");
                    break;
                }
                skill = view_skill(0);
                curx = 160;
                cury = 80;
                turbo(1);
                spr_on = 1;
                music_select(1);
                last = frame_count();
#ifdef SCRIPT
                script_zero = last;
#endif
                break;
            }
            if (pressed & IN_AGAIN) starting = 1;
            else if (pressed & IN_MENU) state = S_MENU;
            else if (showing) {
                play(held, pressed, frames);
                report();
            }
            break;
        default:
            result(pressed);
            break;
        }
        if (showing && (starting || state != S_PLAY)) {
            spr_on = 0;
            view_off(vic11, vic16);
            turbo(0);
            showing = 0;
            drawn = 255;
        }
    }
}

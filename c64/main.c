/* Lemmings 2 paa C64. Reglerne er de samme som paa pc (crates/l2-sim,
   haandoversat til 6502 i asm/); her er styring og takt under spillet, view.c
   tegner spilskaermen, og front.c er menuerne. Det, der ikke bruges under spillet,
   ligger i start.c (program- og banestart) og menu.c. Kraever en REU. */
#include <stdint.h>
#include <string.h>
#include "front.h"
#include "intro/intro.h"
#include "core.h"
#include "reu.h"
#include "snd.h"
#include "view.h"
#include "fx.h"
#include "start.h"

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;

#define P8(a) (*(volatile u8 *)(a))
#define P16(a) (*(volatile u16 *)(a))

/* ---------- irq.s og sound.s ---------- */
/* irq.s: musik, lydeffekter og mus */
extern volatile u8 mhead, mtail, mouse_live, mouse_moved, mouse_click, spr_on, cury;
extern volatile u16 curx;
extern u8 ktap[9];            /* tastaturet, se irq.s */
extern u8 mring[1024];    /* i RAM under I/O: kun DMA med reu_transfer_ram */
extern u8 core_state[];
static void reu_set(u8 cmd, const void *c64, u32 addr, u16 len)
{
    reu_cmd = cmd;
    reu_c64 = (unsigned)c64;
    reu_addr[0] = (u8)addr;
    reu_addr[1] = (u8)(addr >> 8);
    reu_addr[2] = (u8)(addr >> 16);
    reu_len = len;
}

void reu(u8 cmd, const void *c64, u32 addr, u16 len)
{
    reu_set(cmd, c64, addr, len);
    reu_transfer();
}
/* C64 Ultimate kan koere hurtigere end 1 MHz, naar "Turbo Control" staar
   paa "C64U Turbo Registers". Paa andre maskiner sker der ingenting.
   Under indlaesning koeres der 1 MHz: uci.c taeller sin ventetid.
   MiSTer ("Turbo mode: C128") og Ultimate 64 ("TurboEnable Bit") har C128'erens
   bit 0 i $D030. Efter et 0 laeses dér $FE; en almindelig C64 giver $FF, og en
   rigtig C128 $FC: dér ville 2 MHz oedelaegge billedet, saa den roeres ikke. */
__attribute__((noinline)) void turbo(u8 on)
{
    P8(0xD031) = on ? 15 : 0;
    P8(0xD030) = 0;
    if (on && P8(0xD030) == 0xFE) P8(0xD030) = 1;
}

/* ---------- musik ---------- */
/* Hver melodi har sin plads i REU'en: "L2TU", u16 billeder, u16 billedet, den
   fortsaetter fra efter det sidste, og registrene fra +16 med 16 byte pr.
   billede. Titlen og slutmelodien er build/music.bin, stammernes tolv
   build/tunes.bin; slutmelodien spilles af slutningen (intro/player.c).
   Pladserne krydser ingen 512 KB-graense. load.c henter dem: titlen ved
   start, en stammes melodi foer dens foerste bane. */
/* pladsernes REU-adresser / 256 (ogsaa load.c; musik/src/main.rs: SLOTS) */
const u16 tune_slot[TRIBES + 2] = {
    0xA000, 0xA2E0, 0xA570, 0xA800, 0xAAE0, 0xAD70,
    0xB000, 0xB2E0, 0xB570, 0xB800, 0xBAE0, 0xBD70,
    0x0800, 0x0A00,
};
u16 tune_len;
static u16 tune_pos, tune_back;
static u32 tune_at;
u8 tune = SILENT;

static void music_fill(void)
{
    snd_pump();
    if (!tune_len || tune == SILENT) return;
    for (;;) {
        u8 h = mhead;
        u16 n = (u8)(mtail - h - 1) & 63, left = tune_len - tune_pos;
        if (n < 8) return;
        if (n > 64u - h) n = 64u - h;
        if (n > left) n = left;
        reu_set(FETCH, mring + (u16)h * 16, tune_at + (u32)tune_pos * 16, (u16)(n * 16));
        reu_transfer_ram();
        tune_pos += n;
        if (tune_pos >= tune_len) tune_pos = tune_back;
        mhead = (u8)((h + n) & 63);
    }
}

void music_start(u8 t)
{
    tune = t;
    tune_pos = 0;
    tune_len = 0;               /* SILENT, eller melodien mangler */
    if (t != SILENT) {
        static u8 head[8];
        tune_at = (u32)tune_slot[t] << 8;
        reu(FETCH, head, tune_at, 8);
        if (!memcmp(head, "L2TU", 4)) {
            tune_len = *(u16 *)(head + 4);
            tune_back = *(u16 *)(head + 6);
        }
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
   timer B taeller billederne (sat af start.c). */
static u16 frame_count(void)
{
    u8 hi, lo;
    do {
        hi = P8(0xDD07);
        lo = P8(0xDD06);
    } while (hi != P8(0xDD07));
    return (u16)~(lo | (u16)hi << 8);
}

/* ---------- joystick port 2 og tastatur ---------- */
#ifdef SCRIPT
static u16 script_zero;      /* tabellens tider taeller fra forrige linje (og banens start) */
static u8 script_give;       /* 1 + (lemming << 3 | evnens plads) fra tabellen */
#endif

static u8 mouse_held;       /* musens venstre knap er nede */

/* 1 + evnens plads (0-7), eller 0 */
static u8 key_skill;

/* tast: linje paa $DC01 (bit 3-5) og kolonne paa $DC00 (bit 0-2) */
#define K(row, col) ((row) << 3 | (col))
static u16 key_held;        /* tasternes knapper; uden prel-filter */
static u8 key(u8 k)
{
    return (u8)(ktap[k >> 3] & (1 << (k & 7)));
}

static u16 read_input(void)
{
    /* Q W E A S D Z X og 1-8 vaelger evne */
    static const u8 letters[8] = { K(6,7), K(1,1), K(6,1), K(2,1), K(5,1), K(2,2), K(4,1), K(7,2) };
    static const u8 digits[8] = { K(0,7), K(3,7), K(0,1), K(3,1), K(0,2), K(3,2), K(0,3), K(3,3) };
    u16 in = 0;
    u8 i, joy, mouse;
    __asm__ volatile("sei");    /* afbrydelsen laeser musen paa samme porte */
    P8(0xDC02) = 0x00;          /* port A og joystick 2: indgange */
    P8(0xDC03) = 0x00;
    mouse = (u8)(~P8(0xDC01) & 0x11);
    mouse_held = (u8)(mouse & 0x10);
    P8(0xDC03) = 0xFF;
    P8(0xDC01) = 0xFF;
    joy = (u8)(~P8(0xDC00) & 0x1F);
    P8(0xDC02) = 0xC0;          /* POT-indgangene tilbage til port 1 */
    P8(0xDC00) = 0x40;
    __asm__ volatile("cli");
#ifdef SCRIPT
    /* Proever uden joystick: tabel i REU af {u16 billeder efter forrige linje,
       u8 joystick, u8}. Den ligger uden for banens billede. */
    {
        static u8 row[4];
        static u16 at;
        static u8 held;
        reu(FETCH, row, 0x5b0000ul + (u32)at * 4, 4);
        if ((u16)(frame_count() - script_zero) >= (row[0] | (u16)row[1] << 8)) {
            held = row[2];
            if (held & 0x80) {          /* byte 3: giv en evne uden at sigte */
                script_give = (u8)(row[3] + 1);
                held = 0;
            } else if (held & 0x60) {   /* saet markoeren: x (bit 0 er bit 8) / y */
                if (held & 0x40) curx = (u16)((held & 1) << 8 | row[3]);
                else cury = row[3];
                held = 0;
            }
            ++at;
            script_zero = frame_count();
        }
        joy = held;
    }
#endif
    key_skill = 0;
    __asm__ volatile("sei");
    if (ktap[8]) {                      /* ellers ingen scanning siden sidst */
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
        key_held = in;
    }
    snd_keys();
    for (i = 0; i < 9; ++i) ktap[i] = 0;
    __asm__ volatile("cli");
    return joy;
}

/* ---------- spillet ---------- */
#define S_FRONT 0             /* menuerne (front.c) */
#define S_PLAY 2

static u8 state, level;
static u8 mouse_used;           /* musen scroller ved kanten */
static u8 starting;             /* banen skal hentes og startes */
static u8 showing;              /* spilskaermen er fremme */
u8 vic11, vic16, per_pass, many;
static unsigned long m1out[2];
unsigned char g_minutes;        /* core_set_minutes laeser den */
u16 gold_loss;
#ifdef AUTOTEST
static u16 passes;
#endif

static u8 speed, scroll_wait;
static u8 skill, paused, fast, armed, pending, acc;
static u8 again;                /* R er trykket een gang, og nogen er reddet */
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

#if defined AUTOTEST || defined SCRIPT
static u8 sel_sent, gives;
/* Status til REU $7E100, som test/autplay.sh og play.py laeser. */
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

#define GAVE(s) (sel_sent = (s), ++gives)
#else
#define report() ((void)0)
#define GAVE(s) ((void)0)
#endif

static void no_data(void)
{
    swap_front();
    menu_no_level();
}

/* 0 = banen kan ikke startes: tilbage i menuerne */
static u8 start_level(void)
{
    u8 total = 0;
    turbo(0);
#ifdef AUTOTEST
    if (core_fast != 1)         /* autoplay: banen ligger i REU'en, start.c i RAM */
#endif
    {
        swap_front();
        total = menu_load(level);
        if (!total) return 0;
        swap_kernel();
        start_in();
    }
    if (!start_core(level, total)) {
        no_data();
        return 0;
    }
#ifdef AUTOTEST
    passes = 0;
    reu(FETCH, plan, 0x7f100ul, sizeof plan);
    plan_at = 0;
#endif
    paused = fast = armed = again = pending = acc = 0;
    fan_mode = pointer_held = pointer_hit = pointer_down = 0;
    return 1;
}

static void end_level(void)
{
    u8 saved = (u8)core_status()[1];
    report();                   /* mens kernen er her */
    swap_front();
    if (level >= 120) front_open(-1);           /* oevebanerne taeller ikke med */
    else front_result(level, saved, core_state[10], (int)gold_loss);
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
    kmouse_keys = (u8)(pointer_hit | (pointer_down ? 1 : 0) | (fan_mode ? 2 : 0));
    if (pointer_hit) pointer_down = 1;
    pointer_hit = 0;
}

/* Det valgte paa panelet: aendres det, klikker det som paa pc'en. */
static u8 choice(void)
{
    return (u8)(skill | paused << 3 | fast << 4 | fan_mode << 5 | (armed ? 64 : 0));
}

/* Sigtekorn, scrolling, evner og knapper. Returnerer 1, hvis billedet skal
   tegnes om. */
static u8 control(u16 held, u16 pressed, u8 frames)
{
    u8 redraw = 0, can = 0, i, was = choice();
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
            GAVE(skill);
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
            /* som i originalen skal der to tryk til (pc: 5 trin; her 40 billeder,
               dog mindst 10 omgange), og det foerste slaar pause, fart og vifte fra */
            if (armed && core_active && !core_state[CORE_NUKE]) {
                core_state[CORE_NUKE] = 1;
                armed = 0;
            } else armed = 40;
            paused = fast = fan_mode = 0;
        } else if (button >= 0) {
        } else if (tribe && (fan_mode || aiming != 0xff)) {
            pointer_hit = 1;        /* klikket er viftens eller sigtets */
        } else if (target >= 0 && can && !pending && !(tribe && aim_lock) && view_take(skill)) {
            core_give((u8)target, skill);
            pending = 1;            /* een evne pr. trin */
            GAVE(skill);
        } else pointer_hit = target < 0 ? 1 : 5;    /* gynger og kanoner; 4: en figur stod i vejen */
    }
    /* holdt knap paa banen: kun til viften, sigtet og kanonerne */
    pointer_held = (u8)((held & IN_FIRE || mouse_held) && cury < 160);
    /* joysticket skal bruge to omgange til hvert skift: en langsom omgang taeller kun 4 */
    if (frames > 4) frames = 4;
    if (choice() != was) snd(SND_PANEL);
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
        pointer();                  /* ogsaa Classic: jorden animeres i billedet */
        core_pass(m1out);
        ++fx_clock;
#ifdef AUTOTEST
        ++passes;
#endif
        if (snd_frame == 45 && tune == SILENT) music_start(tribe);     /* som pc'en */
        music_fill();
        ++steps;
        acc -= per;
        pending = 0;
    }
    if (acc > per) acc = per;
    if (steps || redraw || view_dirty()) view_render();
    music_fill();
    view_panel(skill, again ? SAY_AGAIN : armed ? SAY_NUKE : paused ? SAY_PAUSE : fan_mode ? SAY_FAN : SAY_NOTHING);
    if ((u8)core_status()[2]) end_level();
}

int main(void)
{
    u16 last, previous = 0, stable = 0, joystick = 0;
#ifdef AUTOTEST
    /* test/autplay.sh: spil banen i REU'en uden billede, saa hurtigt det gaar */
    reu(FETCH, &core_fast, 0x7f040ul, 1);
    if (core_fast == 1) {
        start_in();
        boot_first();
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
    start_in();
    if (boot_first()) intro_run(front_palettes());
    start_in();                 /* introen har brugt bitmap A */
    boot_menu();
    last = frame_count();
#ifdef SCRIPT
    script_zero = last;
#endif
    for (;;) {
        u16 now, raw, held, pressed;
        u8 frames;
        do {
            music_fill();
            now = frame_count();
        } while (now == last);
        frames = (u8)(now - last > 8 ? 8 : now - last);
        last = now;

        /* joystick: to ens laesninger foer en aendring tros */
        raw = read_input();
        if (raw == previous) joystick = raw;
        previous = raw;
        held = joystick | key_held;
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
            int n = menu_tick(held, pressed, frames);
            if (n >= 0) {
                level = (u8)n;
                state = S_PLAY;
                starting = 1;
            }
            continue;
        }
        if (starting) {
            starting = 0;
            tune_len = 0;
            music_start(SILENT);
            spr_on = 0;
            P8(0xD015) = 0;
            if (!start_level()) {
                state = S_FRONT;
                continue;
            }
            showing = 1;
            view_first();
            skill = view_skill(0);
            curx = 160;
            cury = 80;
            turbo(1);
            spr_on = 0x80;
            /* banens musik (start.c) begynder foerst i trin 45 (play) */
            last = frame_count();
#ifdef SCRIPT
            script_zero = last;
#endif
        } else {
            again = (u8)(again > frames ? again - frames : 0);
            if (pressed & IN_AGAIN) {
                /* er nogen reddet, er banen klaret: saa skal der to tryk til */
                if (again || !(u8)core_status()[1]) starting = 1;
                else again = 100;
            } else if (pressed & IN_MENU) end_level();  /* som pc'en: de reddede taeller */
            if (showing && !starting && state == S_PLAY) {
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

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
#include "pick.h"
#include "start.h"

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;

#define P8(a) (*(volatile u8 *)(a))
#define P16(a) (*(volatile u16 *)(a))

/* ---------- irq.s og sound.s ---------- */
/* irq.s: musik, lydeffekter og styring */
extern volatile u8 mhead, mtail, mouse_live, spr_on, cury, cur_top;
extern volatile u16 curx;
extern volatile u8 buttons, kdown[8];   /* det, der holdes nede nu */
#define EVENTS 16
extern volatile u8 ev_head, ev_tail;    /* tryk, der venter */
extern u8 ev_kind[EVENTS], ev_xlo[EVENTS], ev_line[EVENTS], ev_pic[EVENTS];
extern volatile int8_t push[2];         /* billeder ved kanten */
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

/* ---------- tryk ---------- */
/* Handlingerne fra tastetabellen i irq.s; 1-8 vaelger evnen paa pladsen */
enum {
    A_FIRE = 9, A_RIGHT, A_PAUSE, A_FAN, A_AGAIN, A_ESCAPE, A_MENU, A_FAST, A_CENTRE,
    A_MUSIC, A_LOCK, A_LEAVE, A_NEXT, A_PREV, A_SOUND,
    A_DEMO = 0x40               /* + 6: D (irq.s) */
};
#define S_FRONT 0             /* menuerne (front.c) */
#define S_PLAY 2
static u8 state;

/* Det seneste tryk: stedet og billedet, der blev vist, da det blev gjort */
u16 click_x;
u8 click_y;
static u8 click_pic;

/* Det naeste tryk i koeen, eller 0 */
static u8 next_event(void)
{
    u8 t = ev_tail, kind;
    if (t == ev_head) return 0;
    kind = ev_kind[t];
    click_pic = ev_pic[t];
    click_x = ev_xlo[t];
    if (click_pic & 0x80) click_x |= 256;
    click_pic &= 15;
    click_y = ev_line[t];
    ev_tail = (u8)((t + 1) & (EVENTS - 1));
    if (state == S_PLAY) kind &= A_DEMO - 1;    /* D: evnen paa plads 6 */
    if (kind == A_MUSIC) music_off ^= 1;
    if (kind == A_SOUND) snd_off ^= 1;
    return kind;
}

/* Glemmer det, der blev trykket paa den gamle skaerm */
void events_clear(void)
{
    ev_tail = ev_head;
    push[0] = push[1] = 0;
}

static void cursor_to(u16 x, u8 y)
{
    __asm__ volatile("sei");
    curx = x;
    cury = y;
    __asm__ volatile("cli");
}

#ifdef SCRIPT
extern volatile u8 joy_more;
static u16 script_zero;      /* tabellens tider taeller fra forrige linje (og banens start) */
static u8 script_give;       /* 1 + (lemming << 3 | evnens plads) fra tabellen */

/* Proever uden joystick: tabel i REU af {u16 billeder efter forrige linje,
   u8 joystick, u8}. Den ligger uden for banens billede. */
static void script(void)
{
    static u8 row[4];
    static u16 at;
    reu(FETCH, row, 0x5b0000ul + (u32)at * 4, 4);
    if ((u16)(frame_count() - script_zero) < (row[0] | (u16)row[1] << 8)) return;
    joy_more = 0;
    if (row[2] & 0x80) script_give = (u8)(row[3] + 1);  /* giv en evne uden at sigte */
    else if (row[2] & 0x40) cursor_to((u16)((row[2] & 1) << 8 | row[3]), cury);
    else if (row[2] & 0x20) cursor_to(curx, row[3]);
    else joy_more = row[2];
    ++at;
    script_zero = frame_count();
}
#endif

/* ---------- spillet ---------- */
static u8 level;
static u8 starting;             /* banen skal hentes og startes */
static u8 showing;              /* spilskaermen er fremme */
u8 vic11, vic16, per_pass, many;
static unsigned long m1out[2];
unsigned char g_minutes;        /* core_set_minutes laeser den */
u16 gold_loss;
#ifdef AUTOTEST
static u16 passes;
#endif

static u8 lock;                 /* scroll kun vandret (pc: S) */
static u8 scrolled;             /* udsnittet er flyttet siden sidste billede */
/* armed: billeder, hvor endnu et tryk paa atombomben gaelder */
static u8 armed, acc;
static u8 restart_in;                /* det samme for R, naar nogen er reddet */
/* panelets tilstand skiftes kun gennem view_press (view.c) */
#define paused (panel_mode == MODE_PAUSED)
#define fan_mode (panel_mode == MODE_FAN)
#define fast (panel_mode == MODE_FAST)
/* Musen til stammernes kerne: et tryk, der endnu ikke er naaet til et trin (pc: 1;
   5 = en figur stod i vejen), med stedet paa banen, og om knappen holdes. */
static u8 pointer_hit;
static u8 pointer_down;         /* 2: kernen skal se knappen oppe i naeste trin */
static int hit_x, hit_y;

/* Demoen: banen spilles af sin plan (demoplan.py), som ligger i dens billede. Raekkerne
   hentes een ad gangen; start.c nulstiller og henter hovedet. */
static u8 demo_on;              /* IS_DEMO, mens den koerer */
#ifdef SCRIPT                   /* udgaven med tabel har ikke plads til demoen */
#define demo 0
#else
#define demo demo_on
#endif
struct demo_now demo_now;
#define demo_pass demo_now.pass
#define demo_end demo_now.end
#define demo_hold demo_now.hold
#define demo_row demo_now.row
static u8 demo_who;

static void demo_next(void)
{
    demo_now.at += 4;
    reu(FETCH, &demo_row, R_DEMO + demo_now.at, 4);
}

/* Er banen slut? */
static u8 over(void)
{
    return (u8)core_status()[2] || (demo && demo_pass >= demo_end);
}

/* Efter hvert trin, som pc'en (spil-loes.rs: play): een evne, naar dens trin er regnet.
   Billedet og sigtekornet foelger figuren, der faar den naeste, eller, lige efter en evne,
   den, der fik den. Ligger hos kernen (link.ld): i programmet er der for lidt plads. */
__attribute__((noinline, section(".text.kern"))) static void demo_step(void)
{
    const u8 *l;
    ++demo_pass;
    if (demo_hold && demo_row.pass - demo_pass > 12) --demo_hold;
    else {
        demo_who = demo_row.lemming;
        panel_slot = demo_row.slot;
    }
    l = lems + (u16)demo_who * 16;
    /* endnu ikke ude, eller vaek: den foerste, der er der */
    if (demo_who >= core_state[8] || l[13])
        for (l = lems; l[13] && l != lems + 59 * 16;) l += 16;
    if (!lock && l[2]) {        /* y = 0: ingen ude */
        u16 x, y;
        view_origin(LIVE);
        x = *(const u16 *)l - (u16)view_ox;
        y = *(const u16 *)(l + 2) - 6 - (u16)view_oy;
        /* roligt, saa laenge figuren er midt i billedet: 128-191 og 64-95 */
        view_scroll((int8_t)((int)(x - 128) >> 6), (int8_t)((int)(y - 64) >> 5));
        if (x > 319) x = x >> 15 ? 0 : 319;
        if (y > 159) y = y >> 15 ? 0 : 159;
        cursor_to((u16)(curx + x + 1) >> 1, (u8)((u16)(cury + y + 1) >> 1));
    }
    if (demo_row.pass < demo_pass) {
        /* demoplan.py har set efter, at der er nok af evnen */
        if (pick_assign(demo_row.lemming, view_skill(demo_row.slot)) == PICK_GIVEN) view_take(demo_row.slot);
        demo_hold = 12;
        demo_next();
    }
}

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
        static u8 at[12];
        at[0] = (u8)curx;
        at[1] = (u8)(curx >> 8);
        at[2] = cury;
        at[3] = core_active;
        at[4] = panel_mode;
        at[5] = panel_slot;
        at[6] = tune;
        at[7] = fx_clock;
        at[8] = core_state[3];
        at[9] = core_state[2];
        at[10] = snd_frame;
        at[11] = core_state[8];
        reu(STASH, at, 0x7e110ul, sizeof at);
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
        total = menu_load(level | demo);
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
    armed = restart_in = acc = pointer_hit = pointer_down = lock = scrolled = 0;
    return 1;
}

static void end_level(void)
{
    u8 saved = (u8)core_status()[1], done = over();
    report();                   /* mens kernen er her */
    music_start(SILENT);        /* og stille paa resultatet (front.c: front_quiet) */
    swap_front();
    if (demo) {                                 /* en demo huskes ikke */
        demo_on = 0;
        front_demo(done);
    } else if (level >= 120) front_open(-1);    /* oevebanerne taeller ikke med */
    else front_result(level, saved, core_state[10], (int)gold_loss);
    state = S_FRONT;
}

/* Billedets sted til kernen: jorden, der animeres, tegnes kun i billedet (common/redraw.s) */
static void look(void)
{
    view_origin(LIVE);
    kview_x = (unsigned)(view_ox - 16);
    kview_y = (unsigned)(view_oy - 16);
}

/* Musen og billedets sted til kernen foer et trin (pc game.rs take_input).
   Et tryk, der gav en evne, naar ikke herned. */
static void pointer(void)
{
    u16 cx;
    u8 cy;
    __asm__ volatile("sei");
    cx = curx;
    cy = cury;
    __asm__ volatile("cli");
    look();
    /* holdt knap paa banen: kun til viften, sigtet og kanonerne */
    if (pointer_down == 2 || !((buttons & 0x10 || kdown[1] & 1) && cy < 160)) pointer_down = 0;
    kmouse_keys = (u8)(pointer_hit | (pointer_down ? 1 : 0) | (fan_mode ? 2 : 0));
    if (pointer_hit) {          /* trykket gaelder der, hvor det blev gjort */
        pointer_down = 1;
        kmouse_x = (unsigned)hit_x;
        kmouse_y = (unsigned)hit_y;
    } else {
        kmouse_x = (unsigned)view_ox + cx;
        kmouse_y = (unsigned)view_oy + cy;
    }
    pointer_hit = 0;
}

/* Et tryk paa banen: figuren, der var under sigtekornet paa det billede, spilleren saa */
static void click_field(void)
{
    u8 got = PICK_NONE;
    if (!fan_mode) {
        panel_mode = MODE_NORMAL;       /* et klik paa banen slaar pause og fart fra */
        if (!(tribe && aiming != 0xff)) {       /* ellers er klikket sigtets */
            view_hover(click_x, click_y, click_pic);
            got = view_click();
            if (got == PICK_GIVEN) {
                GAVE(view_skill(panel_slot));
                return;
            }
        }
    }
    if (!tribe) return;
    /* viften, sigtet, gynger, kanoner og kontakter */
    view_origin(click_pic);
    hit_x = view_ox + (int)click_x;
    hit_y = view_oy + click_y;
    pointer_hit = got == PICK_NONE ? 1 : 5;
}

/* 1, naar banen er forladt eller skal begynde forfra */
#define LEFT_LEVEL (state != S_PLAY || starting)

/* Trykkene i koeen, i raekkefoelge. Naar et af dem skal vente paa et trin, venter de
   naeste ogsaa. */
static void input(void)
{
    while (!LEFT_LEVEL && !pointer_hit) {
        u8 tail = ev_tail, a = next_event(), i;
        if (!a) return;
        if (demo) switch (a) {
        case A_FIRE: case A_RIGHT: case A_AGAIN: case A_ESCAPE: case A_MENU: case A_LEAVE:
            end_level();
            return;
        case A_PAUSE: case A_FAST: case A_LOCK:
            break;
        default:
            continue;
        }
        if (a == A_FIRE) {
            int button = view_button(click_x, click_y);
            if (button == HIT_NONE) {
                if (pointer_down) {
                    /* kernen skal se knappen oppe mellem to tryk (og en pause slutter) */
                    if (paused) panel_mode = MODE_NORMAL;
                    pointer_down = 2;
                    if (ev_head != tail) ev_tail = tail;        /* koeen kan vaere blevet fuld */
                    return;
                }
                click_field();
                continue;
            }
            if (button == HIT_NUKE) {
                /* som i originalen skal der to tryk til (pc: 5 trin; her 40 billeder,
                   dog mindst 10 omgange) */
                if (armed && core_active && !core_state[CORE_NUKE]) {
                    core_nuke();
                    armed = 0;
                } else armed = 40;
            }
            view_press((u8)button);
            continue;
        }
        if (a <= 8) view_press((u8)(a - 1));
        else switch (a) {
        case A_PAUSE: view_press(HIT_PAUSE); break;
        case A_FAST: view_press(HIT_FAST); break;
        case A_FAN: view_press(HIT_FAN); break;
        case A_NEXT:
        case A_PREV:                    /* den naeste eller forrige, der er flere af */
            tail = panel_slot;
            for (i = 7; i; --i) {
                tail = (u8)((a == A_NEXT ? tail + 1 : tail - 1) & 7);
                if (view_press(tail)) break;
            }
            break;
        case A_LOCK: lock ^= 1; break;
        case A_RIGHT:
        case A_CENTRE:
            if (click_y < 160) {        /* stedet midt i billedet */
                view_origin(click_pic);
                scrolled |= view_centre((u16)(view_ox + (int)click_x), (u16)(view_oy + click_y));
            }
            break;
        case A_AGAIN:
        case A_ESCAPE:
            /* er nogen reddet, er banen klaret: saa skal der to tryk til */
            if (restart_in || !(u8)core_status()[1]) starting = 1;
            else restart_in = 100;
            break;
        case A_MENU:
        case A_LEAVE:           /* som paa pc'en taeller de reddede */
            end_level();
            break;
        }
    }
}

/* Celler, der skal scrolles: en for hver to billeder ved kanten, ogsaa naar omgangen
   varede laenge */
static int8_t pushed(u8 axis)
{
    int8_t n;
    __asm__ volatile("sei");
    n = (int8_t)(push[axis] / 2);
    push[axis] = (int8_t)(push[axis] - n * 2);
    __asm__ volatile("cli");
    return n;
}

static void edges(void)
{
    int8_t dx = pushed(0), dy = pushed(1);
    if (lock && !demo) dy = 0;
    if (dx || dy) scrolled |= view_scroll(dx, dy);
}

/* Et af pc'ens trin: eet banetrin, i hurtig fart tre (uret og lugen foelger med). */
static void turn(void)
{
    /* i demoen er hurtig fart tre almindelige trin: lugen skal foelge planen */
    u8 n = fast ? 3 : 1, wait = demo ? 3 : core_state[4];
    /* pc'en lukker kun ud foerst i de tre: hoejst een, og de to andre taeller ikke */
    if (n == 3 && wait < 3) core_state[4] = 0;
    for (;;) {
        ticks_left = demo ? 0 : (u8)(n - 1);
#ifdef AUTOTEST
        plan_step();
#endif
        if (demo) look();           /* musen bliver, hvor start.c satte den */
        else pointer();             /* ogsaa Classic: jorden animeres i billedet */
        core_pass(m1out);
        ++fx_clock;
#ifdef AUTOTEST
        ++passes;
#endif
        if (snd_frame == 45 && tune == SILENT) music_start(tribe);     /* som pc'en */
        if (demo) demo_step();
        music_fill();
        if (!--n || over()) break;
        if (n == 2 && wait < 3) core_state[4] += 2;
    }
}

/* panelet, og paa navnets plads det, der skal trykkes endnu en gang */
static void say(void)
{
    view_panel(demo ? ASK_DEMO : restart_in ? ASK_AGAIN : armed ? ASK_NUKE : 0);
}

static void play(u8 frames)
{
    u8 turns = 0, y;
    u16 x;
    input();
    if (LEFT_LEVEL) return;
#ifdef SCRIPT
    if (script_give) {
        u8 g = (u8)(script_give - 1);
        script_give = 0;
        panel_slot = (u8)(g & 7);
        if (view_take(panel_slot)) {
            core_give((u8)(g >> 3), view_skill(panel_slot));
            GAVE(view_skill(panel_slot));
        }
    }
#endif
    __asm__ volatile("sei");
    x = curx;
    y = cury;
    __asm__ volatile("cli");
    view_cursor(view_hover(x, y, LIVE));
    restart_in = (u8)(restart_in > frames ? restart_in - frames : 0);
    say();                      /* valget ses straks, ikke foerst efter trinnet */
    edges();
    if (!paused) acc = (u8)(acc + frames);
    /* joysticket skal bruge to omgange til hvert skift: en langsom omgang taeller kun 4 */
    if (frames > 4) frames = 4;
    armed = (u8)(panel_mode == MODE_NUKE && armed > frames ? armed - frames : 0);
    /* bliver tegningen for langsom, springes billeder over; er trinnene det ogsaa,
       saenkes tempoet i stedet for at hakke */
    while (!paused && acc >= per_pass && turns < 2 && !over()) {
        if (turns) {            /* det, der er trykket imens */
            input();
            if (LEFT_LEVEL) return;
            edges();
            /* vis hellere pausen og et scroll end et trin mere */
            if (paused || scrolled) break;
        }
        turn();
        ++turns;
        acc -= per_pass;
    }
    if (acc > per_pass) acc = per_pass;
    if (turns || scrolled || view_dirty()) view_render();
    scrolled = 0;
    music_fill();
    say();
    if (over()) end_level();
}

#ifdef TEGN
#include "test/tegn.c"
#endif

int main(void)
{
    u16 last;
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
#ifdef TEGN
    tegn_run();                 /* maaler og gemmer billederne (test/tegn.py) */
#endif
    last = frame_count();
#ifdef SCRIPT
    script_zero = last;
#endif
    for (;;) {
        u16 now;
        u8 frames;
        do {
            music_fill();
            now = frame_count();
        } while (now == last);
        frames = (u8)(now - last > 8 ? 8 : now - last);
        last = now;

#ifdef SCRIPT
        script();
#endif
        mouse_live = !demo || lock;     /* L: demoens billede flyttes af spilleren */
        if (state != S_PLAY) {
            static const u8 pressed[A_MENU - A_FIRE + 1] = {
                IN_FIRE, IN_MENU, IN_PAUSE, 0, IN_AGAIN, IN_MENU, IN_MENU
            };
            u8 a = (u8)(next_event() - A_FIRE);
            int n = menu_tick(0, a < sizeof pressed ? pressed[a] : a == A_DEMO + 6 - A_FIRE ? IN_DEMO : 0, frames);
#ifdef SCRIPT
            reu(STASH, &tune, 0x7e116ul, 1);        /* som i report() */
#endif
            if (n >= 0) {
                demo_on = (u8)n & IS_DEMO;
                level = (u8)n ^ demo_on;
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
                demo_on = 0;
                continue;
            }
            showing = 1;
            view_first();
            cur_top = 0;
            cursor_to(160, 80);
            if (!demo) events_clear();      /* et tryk, mens den hentes, stopper demoen */
            turbo(1);
            spr_on = 0x80;
            /* banens musik (start.c) begynder foerst i trin 45 (turn) */
            last = frame_count();
#ifdef SCRIPT
            script_zero = last;
#endif
        } else if (showing) {
            play(frames);
            if (state == S_PLAY) report();      /* ellers er kernen skiftet ud */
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

/* Lemmings 2 paa C64. Reglerne er de samme som paa pc (crates/l2-sim,
   haandoversat til 6502 i asm/); her er styring og takt under spillet, view.c
   tegner spilskaermen, og front.c er menuerne. Det, der ikke bruges under spillet,
   ligger i start.c (program- og banestart) og menu.c. Kraever en REU. */
#include <stdint.h>
#include "front.h"
#include "intro/intro.h"
#include "core.h"
#include "reu.h"
#include "view.h"
#include "fx.h"
#include "start.h"

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;

#define P8(a) (*(volatile u8 *)(a))
#define P16(a) (*(volatile u16 *)(a))

/* ---------- irq.s og sound.s ---------- */
/* irq.s: musik, lydeffekter og styring */
extern volatile u8 sfx, mhead, mtail, mouse_live, spr_on, cury, cur_top;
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

/* ---------- musik ---------- */
/* REU $80000 (build/music.bin): "L2MU", u16 billeder i titel- og slutmelodien;
   melodierne paa +$10 og +$20000 med 16 byte pr. billede. Stammernes tolv
   (build/tunes.bin) har hver en plads a $18000 med "L2TU", u16 billeder og
   registrene fra +16. Pladserne krydser ingen 512 KB-graense. load.c henter
   dem: titlen ved start, en stammes melodi foer dens foerste bane. menu.c og
   start.c saetter tune_at og tune_len. */
u16 tune_len, tune_pos;
u32 tune_at;
u8 tune = SILENT;
static u8 muted;

static void music_fill(void)
{
    if (!tune_len || muted) return;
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

void music_start(u8 t)
{
    tune = t;
    tune_pos = 0;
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
    A_MUSIC, A_LOCK, A_LEAVE, A_NEXT, A_PREV
};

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
    if (kind == A_MUSIC) {
        muted ^= 1;
        music_start(tune);
    }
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
#define S_FRONT 0             /* menuerne (front.c) */
#define S_PLAY 2

static u8 state, level;
static u8 starting;             /* banen skal hentes og startes */
static u8 showing;              /* spilskaermen er fremme */
u8 vic11, vic16, per_pass, many;
static unsigned long m1out[2];
unsigned char g_minutes;        /* core_set_minutes laeser den */
u16 gold_loss;
#ifdef AUTOTEST
static u16 passes;
#endif

static u8 skill, paused, fast, armed, acc;
static u8 lock;                 /* scroll kun vandret (pc: S) */
static u8 scrolled;             /* udsnittet er flyttet siden sidste billede */
/* Evner, der er givet ved klik: kernen tager een pr. trin. */
#define DUE 8
static u8 due, due_lem[DUE], due_skill[DUE];
/* Musen til stammernes kerne: viften valgt, og et tryk, der endnu ikke er naaet til et
   trin, med stedet paa banen. */
static u8 fan_mode, pointer_hit;
static u8 pointer_down;         /* 2: kernen skal se knappen oppe i naeste trin */
static int hit_x, hit_y;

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
    front_no_data();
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
    paused = fast = armed = due = acc = 0;
    fan_mode = pointer_hit = pointer_down = lock = 0;
    return 1;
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
    u16 cx;
    u8 cy;
    __asm__ volatile("sei");
    cx = curx;
    cy = cury;
    __asm__ volatile("cli");
    view_origin(LIVE);
    kview_x = (unsigned)(view_ox - 16);
    kview_y = (unsigned)(view_oy - 16);
    /* holdt knap paa banen: kun til viften, sigtet og kanonerne */
    if (pointer_down == 2 || !((buttons & 0x10 || kdown[1] & 1) && cy < 160)) pointer_down = 0;
    kmouse_keys = (u8)(((pointer_hit || pointer_down) ? 1 : 0) | (fan_mode ? 2 : 0));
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

/* Vaelger evnen paa pladsen; som paa pc'en kun, naar der er flere af den. */
static u8 choose(u8 slot)
{
    if (!view_head.skills[slot] || !view_head.counts[slot]) return 0;
    skill = view_head.skills[slot];
    return 1;
}

/* Den naeste eller forrige evne, der er flere af */
static void turn(u8 step)
{
    u8 slot, i;
    for (slot = 0; slot < 7 && view_head.skills[slot] != skill; ++slot) ;
    for (i = 0; i < 7; ++i) {
        slot = (u8)((slot + step) & 7);
        if (choose(slot)) return;
    }
}

static void give(u8 lem)
{
    due_lem[due] = lem;
    due_skill[due++] = skill;
    sfx = 1;
    GAVE(skill);
}

/* Et tryk paa banen: figuren, der var under sigtekornet paa det billede, spilleren saa */
static void click_field(void)
{
    int target;
    u8 can, i;
    if (!(tribe && (fan_mode || aiming != 0xff || aim_lock))) {
        target = view_pick(click_x, click_y, skill, &can, click_pic);
        if (target >= 0 && can) {
            for (i = 0; i < due; ++i)
                if (due_lem[i] == (u8)target && due_skill[i] == skill) return;
            if (due < DUE && view_take(skill)) {
                give((u8)target);
                return;
            }
        }
    }
    if (!tribe) return;
    /* viften, sigtet, gynger, kanoner og kontakter */
    view_origin(click_pic);
    hit_x = view_ox + (int)click_x;
    hit_y = view_oy + click_y;
    pointer_hit = 1;
}

/* 1, naar banen er forladt eller skal begynde forfra */
#define LEFT_LEVEL (state != S_PLAY || starting)

/* Trykkene i koeen, i raekkefoelge. Naar et af dem skal vente paa et trin, venter de
   naeste ogsaa, men aldrig under pause, for saa kunne den ikke slaas fra. */
static void input(void)
{
    while (!LEFT_LEVEL && (paused || (due < DUE && !pointer_hit))) {
        u8 tail = ev_tail, a = next_event();
        int button;
        if (!a) return;
        if (a == A_FIRE) {
            button = view_button(click_x, click_y);
            if (button == HIT_NONE) {
                if (pointer_down && !paused) {
                    /* kernen skal se knappen oppe mellem to tryk */
                    pointer_down = 2;
                    ev_tail = tail;
                    return;
                }
                click_field();
                continue;
            }
            if (button < 8) a = (u8)(button + 1);
            else if (button == HIT_PAUSE) a = A_PAUSE;
            else if (button == HIT_FAST) a = A_FAST;
            else if (button == HIT_FAN) a = A_FAN;
            else if (button == HIT_NUKE) {
                /* som i originalen skal der to tryk til */
                if (armed) { sfx = 3; a = A_LEAVE; }
                else armed = 100;
            }
        }
        if (a <= 8) choose((u8)(a - 1));
        else switch (a) {
        case A_PAUSE: paused ^= 1; break;
        case A_FAST: fast ^= 1; break;
        case A_FAN: fan_mode = (u8)(tribe && !fan_mode); break;
        case A_NEXT: turn(1); break;
        case A_PREV: turn(255); break;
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
            starting = 1;
            break;
        case A_MENU:
            swap_front();
            front_open(-1);
            state = S_FRONT;
            break;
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
    if (lock) dy = 0;
    if (dx || dy) scrolled |= view_scroll(dx, dy);
}

static void play(u8 frames)
{
    u8 steps = 0, per, can, y;
    u16 x;
    input();
    if (LEFT_LEVEL) return;
#ifdef SCRIPT
    if (script_give && due < DUE) {
        u8 g = (u8)(script_give - 1);
        script_give = 0;
        skill = view_skill((u8)(g & 7));
        if (view_take(skill)) give((u8)(g >> 3));
    }
#endif
    armed = (u8)(armed > frames ? armed - frames : 0);
    __asm__ volatile("sei");
    x = curx;
    y = cury;
    __asm__ volatile("cli");
    view_cursor((u8)(view_pick(x, y, skill, &can, LIVE) >= 0));
    /* valget ses straks, ikke foerst efter trinnet */
#define PANEL() view_panel(skill, armed ? SAY_NUKE : paused ? SAY_PAUSE : fan_mode ? SAY_FAN : SAY_NOTHING)
    PANEL();
    edges();

    if (!paused) acc = (u8)(acc + frames);
    /* bliver tegningen for langsom, saenkes tempoet i stedet for at hakke */
    while (!paused && acc >= (per = fast ? 1 : per_pass) && steps < 2 && !(u8)core_status()[2]) {
        if (steps) {            /* det, der er trykket imens */
            input();
            if (LEFT_LEVEL) return;
            edges();
            /* vis hellere pausen og et scroll end et trin mere */
            if (paused || scrolled) break;
        }
#ifdef AUTOTEST
        plan_step();
#endif
        if (tribe) pointer();
        if (due) {
            u8 i;
            core_give(due_lem[0], due_skill[0]);
            --due;
            for (i = 0; i < due; ++i) {
                due_lem[i] = due_lem[i + 1];
                due_skill[i] = due_skill[i + 1];
            }
        }
        core_pass(m1out);
        ++fx_clock;
#ifdef AUTOTEST
        ++passes;
#endif
        music_fill();
        ++steps;
        acc = (u8)(acc - per);
    }
    per = fast ? 1 : per_pass;
    if (acc > per) acc = per;
    if (steps || scrolled || view_dirty()) view_render();
    scrolled = 0;
    music_fill();
    PANEL();
    if ((u8)core_status()[2]) end_level();
}

int main(void)
{
    u16 last;
#ifdef AUTOTEST
    /* test/autplay.sh: spil banen i REU'en uden billede, saa hurtigt det gaar */
    reu(FETCH, &core_fast, 0x7f040ul, 1);
    if (core_fast == 1) {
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
        mouse_live = 1;
        if (state != S_PLAY) {
            static const u8 pressed[A_MENU - A_FIRE + 1] = {
                IN_FIRE, IN_MENU, IN_PAUSE, 0, IN_AGAIN, IN_MENU, IN_MENU
            };
            u8 a = (u8)(next_event() - A_FIRE);
            int n = menu_tick(0, a < sizeof pressed ? pressed[a] : 0, frames);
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
            cur_top = 0;
            cursor_to(160, 80);
            events_clear();
            turbo(1);
            spr_on = 0x80;
            music_start(level / 10);      /* banens stamme (start.c) */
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

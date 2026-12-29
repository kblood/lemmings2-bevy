/* Beskeden, naar noget er galt: hvad der er sket, og hvad man kan goere ved det.
   Stykket hentes ind i bitmap B, under KERNAL ($01 = $35), og gemmer selv den skaerm, der
   var fremme (load.c: load_failed). Teksterne staar her, og de er engelske som spillet.
   Oversaettes uden LTO. */
#include <string.h>
#include "load.h"
#include "start.h"
#include "view.h"

typedef uint8_t u8;
typedef uint16_t u16;

#define P8(a) (*(volatile u8 *)(a))

extern volatile u8 sfx, mouse_click, spr_on, mhead, mtail;
extern u8 ktap[9];
extern u8 kdev;                         /* kio.s */

static u8 *cursor, *line;               /* paa tekstskaermen, $0400 */

static char drive[4] = " 1x";
/* Hele prg'en deler 50 KB, saa ordene, der gaar igen, staar her: a-t i teksterne. */
static const char *words[] = {
/* a */ "THE ",
/* b */ "L2LEVELS.PAK",
/* c */ "SD CARD OR USB",
/* d */ " DRIVE",
/* e */ "LEMMINGS2",
/* f */ "GAME DATA",
/* g */ "L2DATA",
/* h */ " IS ",
/* i */ "THERE IS NO ",
/* j */ drive,
/* k */ "\nIS DAMAGED, NOT COMPLETE, OR FROM\nANOTHER VERSION OF THE GAME.",
/* l */ "\n\nCOPY LEMMINGS2.PRG AND THE GAME DATA\n(L2LEVELS.PAK, OR ALL OF THE FOLDER\n"
        "L2DATA) AGAIN, FROM THE SAME PACKAGE.",
/* m */ "THE GAME DATA WAS NOT FOUND.\n\n",
/* n */ "THERE IS NO COMMAND INTERFACE. ON AN\nULTIMATE, SWITCH IT ON IN THE MENU (\"C64\n"
        "AND CARTRIDGE SETTINGS\"), AND PUT\nL2LEVELS.PAK IN THE FOLDER LEMMINGS2 ON\n"
        "THE SD CARD OR USB STICK.\n\n",
/* o */ "\n\nVICE: USE THE FOLDER L2DATA AS DRIVE 8.",
/* p */ "YOUR PROGRESS IS NOT SAVED.\n\n",
/* q */ "\n\nTHE GAME REMEMBERS IT UNTIL THE COMPUTER\nIS SWITCHED OFF, AND TRIES AGAIN AFTER\nTHE NEXT LEVEL.",
/* r */ "FOLDER ",
/* s */ "FIRE OR ANY KEY",
/* t */ 0,                      /* filens navn */
};
#define FILE_NAME words['t' - 'a']

/* Store bogstaver; \n er ny linje. */
static void plain(const char *s)
{
    char c;
    while ((c = *s++)) {
        if (c == '\n') cursor = line += 40;
        else *cursor++ = (u8)(c & 0x3F);
    }
}

/* Smaa bogstaver er words. */
static void say(const char *s)
{
    static char one[2];
    while ((one[0] = *s++)) plain(one[0] >= 'a' ? words[one[0] - 'a'] : one);
}

/* 0 = intet nede, 1 = fire eller en tast, 2 = RUN/STOP eller en retning paa joysticket
   (hoejre museknap er opad) */
static u8 choice(void)
{
    u8 r = 0, joy, key;
    __asm__ volatile("sei");            /* afbrydelsen bruger samme porte */
    P8(0xDC02) = 0x00;
    P8(0xDC03) = 0x00;
    joy = (u8)~(P8(0xDC00) & P8(0xDC01)) & 0x1F;
    P8(0xDC02) = 0xFF;
    P8(0xDC00) = 0x00;
    key = (u8)~P8(0xDC01);
    if (key || joy) r = 1;
    P8(0xDC00) = 0x7F;                  /* linjen med RUN/STOP */
    if (joy & 0x0F || (key && !joy && !(P8(0xDC01) & 0x80))) r = 2;
    P8(0xDC02) = 0xC0;                  /* POT-indgangene tilbage til port 1 */
    P8(0xDC00) = 0x40;
    __asm__ volatile("cli");
    return r;
}

/* Ens i fem billeder i traek: ingen prel. */
static u8 steady(void)
{
    u8 now, last = 0, n = 0;
    do {
        while (P8(0xD012) != 200) ;
        while (P8(0xD012) == 200) ;
        now = choice();
        n = now == last ? (u8)(n + 1) : 0;
        last = now;
    } while (n < 5);
    return now;
}

/* load.h: WHY_*, og derefter dem, der afhaenger af, hvor data kommer fra */
#define NO_CARD 9
#define CARD 10
#define NO_PLACE 11
#define NO_DRIVE 12
#define PAK_BROKEN 13
static const char *const texts[] = {
    0,
    "aFILE g/t\nIS MISSING.l",
    "af CANNOT BE LOADED:\niANSWER FROMdj.",
    "aFILE g/tkl",
    "b CANNOT BE FOUND ANY MORE.\n\nPUT ac\nSTICK BACK.",
    "pCHECK THAT aDISKhIN aDRIVE, AND\nTHAT IThNOT FULL OR WRITE PROTECTED.q",
    "paDRIVE DOES NOT ANSWER.q",
    "THIS LEVELhMADE FOR ANOTHER VERSION\nOF aPROGRAM.l",
    "mnif INdj.o",
    "pic STICK WITH A\nre TO SAVE IN.q",
    "pac STICK MAY BE FULL,\nWRITE PROTECTED OR TAKEN OUT.q",
    "mPUT b IN are\n(OR C64/e) ON ac\nSTICK, OR IN /TEMP.",
    "mniDRIVEj.o",
    "bkl",
};

uint8_t message(uint8_t why, const char *file, uint8_t back)
{
    static const u8 regs[7] = { 0x00, 0x11, 0x15, 0x16, 0x18, 0x20, 0x21 };
    static u8 was[7];
    u8 i, r, spr = spr_on;
    for (i = 1; i < 7; ++i) was[i] = P8(0xD000 + regs[i]);
    was[0] = P8(0xDD00);
    was[1] = 0x0B;
    reu(STASH, (void *)0x0400, UNDER_TEXT, 1000);
    reu(STASH, (void *)0xD800, UNDER_TEXT + 0x400, 1000);
    spr_on = 0;
    mtail = mhead;                      /* ringen (irq.s) toemmes: dens sidste tone staar ellers og hyler */
    P8(0xD404) = 0; P8(0xD40B) = 0; P8(0xD412) = 0;
    view_off(0x0B, 8);
    P8(0xD020) = 0;
    P8(0xD021) = 0;
    memset((void *)0x0400, ' ', 1000);
    memset((void *)0xD800, 1, 1000);    /* sort og hvid er ens i alle vores paletter */
    cursor = line = (u8 *)0x0400 + 80;
    FILE_NAME = file;
    drive[3] = 0;
    if (kdev < 10) {
        drive[1] = (char)('0' + kdev);
        drive[2] = 0;
    } else drive[2] = (char)('0' - 10 + kdev);
    if (why == WHY_SAVE) {
        if (load_by == BY_NONE) why = NO_CARD;
        else if (load_by < BY_DRIVE) why = CARD;
        else why = load_why;            /* WHY_SAVE eller WHY_SAVE_DRIVE */
    } else if (why == WHY_NODATA) {
        if (load_by == BY_NONE) why = NO_PLACE;     /* Command Interface svarer */
        else if (load_why == WHY_DRIVE) why = NO_DRIVE;
    } else if (why == WHY_BROKEN && load_by == BY_PAK) why = PAK_BROKEN;
    say(texts[why]);
    /* drevets egen besked (load.c), men ikke "00, OK" */
    if (load_by >= BY_DRIVE && load_path[0] && (load_path[0] != '0' || load_path[1] != '0')) {
        say("\n\naDRIVE SAYS:\n");
        plain(load_path);
    }
    cursor = line = (u8 *)0x0400 + 20 * 40;
    if (back != 2) say("s: TRY AGAIN");
    if (back) say(back == 2 ? "PRESS s." : "\nRUN/STOP OR JOYSTICK LEFT: GO ON WITHOUT");
    P8(0xD011) = 0x1B;
    while (steady()) ;                  /* det tryk, der foerte hertil */
    while (!(r = steady())) ;
    P8(0xD011) = 0x0B;
    while (steady()) ;                  /* menuen skal ikke have det med */
    mouse_click = 0;
    memset(ktap, 0, sizeof ktap);
    reu(FETCH, (void *)0x0400, UNDER_TEXT, 1000);
    reu(FETCH, (void *)0xD800, UNDER_TEXT + 0x400, 1000);
    for (i = 1; i < 7; ++i) P8(0xD000 + regs[i]) = was[i];
    P8(0xDD00) = was[0];
    spr_on = spr;
    return (u8)(r == 1 || !back);
}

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

extern volatile u8 sfx, mouse_click, spr_on;
extern u8 ktap[9];
extern u8 kdev;                         /* kio.s */

static u8 *cursor, *line;               /* paa tekstskaermen, $0400 */

/* Store bogstaver; \n er ny linje. */
static void say(const char *s)
{
    char c;
    while ((c = *s++)) {
        if (c == '\n') cursor = line += 40;
        else *cursor++ = (u8)(c & 0x3F);
    }
}

/* Datafilens sti. Ved Software IEC staar undermappen ikke i navnet (load.c): den er
   gruppens nummer, de tre foerste cifre, delt med 8. */
static void data_file(const char *file)
{
    static char folder[4] = "00/";
    say("THE FILE L2DATA/");
    if (load_by == BY_UCI) {
        u8 i, n = 0;
        for (i = 0; i < 3; ++i) n = (u8)(n << 4 | (file[i] <= '9' ? file[i] - '0' : file[i] - 'A' + 10));
        /* tre cifre er 12 bit; det foerste er hoejst 3 */
        n = (u8)(n >> 3 | (file[0] & 3) << 5);
        for (i = 0; i < 2; ++i) {
            u8 d = i ? n & 15 : n >> 4;
            folder[i] = (char)(d < 10 ? '0' + d : 'A' - 10 + d);
        }
        say(folder);
    }
    say(file);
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

static void where_to_copy(void)
{
    say("\n\nCOPY LEMMINGS2.PRG AND THE GAME DATA\n(L2LEVELS.PAK, OR ALL OF THE FOLDER\n"
        "L2DATA) AGAIN, FROM THE SAME PACKAGE.");
}

static const char no_ci[] =
    "THERE IS NO COMMAND INTERFACE. ON AN\nULTIMATE, SWITCH IT ON IN THE MENU (\"C64\n"
    "AND CARTRIDGE SETTINGS\"), AND PUT\nL2LEVELS.PAK IN THE FOLDER LEMMINGS2 ON\n"
    "THE SD CARD OR USB STICK.\n\n";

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
    P8(0xD404) = 0; P8(0xD40B) = 0; P8(0xD412) = 0;     /* tonen staar ellers og hyler */
    view_off(0x0B, 8);
    P8(0xD020) = 0;
    P8(0xD021) = 0;
    memset((void *)0x0400, ' ', 1000);
    memset((void *)0xD800, 1, 1000);    /* sort og hvid er ens i alle vores paletter */
    cursor = line = (u8 *)0x0400 + 80;
    switch (why) {
    case WHY_SAVE:
    case WHY_SAVE_DRIVE:
        say("YOUR PROGRESS IS NOT SAVED.\n\n");
        if (load_by == BY_NONE) say("THERE IS NO SD CARD OR USB STICK WITH A\nFOLDER LEMMINGS2 TO SAVE IN.");
        else if (load_by < BY_DRIVE)
            say("THE SD CARD OR USB STICK MAY BE FULL,\nWRITE PROTECTED OR TAKEN OUT.");
        else if (why == WHY_SAVE_DRIVE) say("THE DRIVE DOES NOT ANSWER.");
        else say("CHECK THAT THE DISK IS IN THE DRIVE, AND\nTHAT IT IS NOT FULL OR WRITE PROTECTED.");
        say("\n\nTHE GAME REMEMBERS IT UNTIL THE COMPUTER\nIS SWITCHED OFF, AND TRIES AGAIN AFTER\n"
            "THE NEXT LEVEL.");
        break;
    case WHY_BUILD:
        say("THIS LEVEL IS MADE FOR ANOTHER VERSION\nOF THE PROGRAM.");
        where_to_copy();
        break;
    case WHY_BROKEN:
        if (load_by == BY_PAK) say("L2LEVELS.PAK");
        else data_file(file);
        say("\nIS DAMAGED, NOT COMPLETE, OR FROM\nANOTHER VERSION OF THE GAME.");
        where_to_copy();
        break;
    case WHY_PAK:
        say("L2LEVELS.PAK CANNOT BE FOUND ANY MORE.\n\nPUT THE SD CARD OR USB STICK BACK.");
        break;
    case WHY_NODATA:
        say("THE GAME DATA WAS NOT FOUND.\n\n");
        if (load_by == BY_NONE) {       /* Command Interface svarer */
            say("PUT L2LEVELS.PAK IN THE FOLDER LEMMINGS2\n(OR C64/LEMMINGS2) ON THE SD CARD OR USB\nSTICK, OR IN /TEMP.");
            break;
        }
        say(no_ci);
        if (load_why == WHY_DRIVE) {
            say("THERE IS NO DRIVE ");
            break;
        }
        say("THERE IS NO GAME DATA IN DRIVE ");
        break;
    case WHY_FILE:
        data_file(file);
        say("\nIS MISSING.");
        where_to_copy();
        break;
    default:
        say("THE GAME DATA CANNOT BE LOADED:\nTHERE IS NO ANSWER FROM DRIVE ");
        break;
    }
    if (why == WHY_DRIVE || (why == WHY_NODATA && load_by != BY_NONE)) {
        if (kdev > 9) *cursor++ = '1';
        *cursor++ = (u8)('0' + kdev % 10);
        say(".");
    }
    if (why == WHY_NODATA && load_by != BY_NONE)
        say("\n\nVICE: USE THE FOLDER L2DATA AS DRIVE 8.");
    /* drevets egen besked (load.c), men ikke "00, OK" */
    if (load_by >= BY_DRIVE && load_path[0] && (load_path[0] != '0' || load_path[1] != '0')) {
        say("\n\nTHE DRIVE SAYS:\n");
        say(load_path);
    }
    cursor = line = (u8 *)0x0400 + 20 * 40;
    if (back != 2) say("FIRE OR ANY KEY: TRY AGAIN");
    if (back) say(back == 2 ? "PRESS FIRE OR ANY KEY." : "\nRUN/STOP OR JOYSTICK LEFT: GO ON WITHOUT");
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

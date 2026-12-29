/* C64-siden af test/klik.py: spiller en bane med klik i flokken gennem spillets egen
 * udpegning (pick.c) og skriver figurerne efter hvert trin.
 * REU: $5C000 u16 trin, u16 "OK"; $80000 klikkene a 16 byte {x, y, billedets sted,
 * plads ($ff = intet klik), lager, evne, trin (3 i hurtig fart), atombomben}; $100000 + trin * 2048: {over, givet, levende, reddede, slut,
 * antal, mangler} og fra +16 figurerne (100 a 16) og lunterne (100). */
#include "core.h"
#include "reu.h"
#include "../pick.h"
#include "../start.h"

unsigned char g_minutes;
extern unsigned char core_state[], fuses[];
static unsigned long out[2];
static struct { unsigned x, y, vx, vy; unsigned char slot, left, skill, ticks, nuke, pad[3]; } row;
static unsigned char seen[16];
static unsigned passes;

void reu(uint8_t cmd, const void *c64, uint32_t at, uint16_t len)
{
    reu_cmd = cmd;
    reu_c64 = (unsigned)c64;
    reu_addr[0] = (unsigned char)at;
    reu_addr[1] = (unsigned char)(at >> 8);
    reu_addr[2] = (unsigned char)(at >> 16);
    reu_len = len;
    reu_transfer();
}

/* main.c's turn */
static void turn(unsigned char n)
{
    unsigned char wait = core_state[4];
    if (n == 3 && wait < 3) core_state[4] = 0;
    for (;;) {
        ticks_left = n - 1;
        core_pass(out);
        if (!--n || core_status()[2]) break;
        if (n == 2 && wait < 3) core_state[4] += 2;
    }
}

int main(void)
{
    unsigned i;
    unsigned long at = 0x100000ul;
    reu(FETCH, &g_minutes, 0x7f000ul, 1);
    core_init(out);
    core_set_minutes();
    hash_on = 0;
    reu(FETCH, &passes, 0x5c000ul, 2);
    for (i = 0; i < passes; ++i, at += 2048) {
        reu(FETCH, &row, 0x80000ul + (unsigned long)i * 16, 16);
        kmouse_x = row.x;
        kmouse_y = row.y;
        kview_x = row.vx;
        kview_y = row.vy;
        turn(row.ticks);
        seen[0] = pick_find(row.x, row.y, LIVE, core_state[8]) != 0;
        seen[1] = row.slot != 0xff && !core_status()[2] && pick_give(row.skill, row.left) == PICK_GIVEN;
        if (row.nuke && core_active) core_nuke();
        seen[3] = (unsigned char)core_status()[1];
        seen[2] = (unsigned char)(core_state[10] - core_state[8] + core_active + seen[3]);
        seen[4] = (unsigned char)core_status()[2];
        seen[5] = core_state[8];
        seen[6] = core_missing;
        reu(STASH, seen, at, 16);
        reu(STASH, lems, at + 16, 1600);
        reu(STASH, fuses, at + 1616, 100);
    }
    passes = 0x4b4f;
    reu(STASH, &passes, 0x5c002ul, 2);
    for (;;) {}
}

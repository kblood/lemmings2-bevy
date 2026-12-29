/* Det, afspillerne (player.c, award.c) er faelles om: REU, rasterlinje, tryk og palet. */
#ifndef L2FAELLES_H
#define L2FAELLES_H

#include "intro.h"
#include "../uci.h"

typedef unsigned char u8;
typedef unsigned short u16;
typedef unsigned long u32;
#define P8(a) (*(volatile u8 *)(a))
#define P16(a) (*(volatile u16 *)(a))

#define TICK_LINE 251           /* en ramme regnes fra foerste linje under billedet */
#define UNUSED __attribute__((unused))
#define TEXT_LOW 0x8000u        /* sprites til bank 2 (menuernes kode, gemmes i REU'en) */
/* REU $7F055: "introen ligger der allerede" (load.h). Scenerne ligger paa dens plads og sletter det. */
#define INTRO_FLAG 0x7F055ul
#define INTRO_FLAG_FROM ((u16)&zero)
#define SAVED 0x5D0000ul        /* indlaeserens buffer (load.c) */
#define SAVED_LOW 0x880u         /* og haanden: herefter kommer fremgangen */

static u16 lines;               /* rasterlinjer pr. ramme (PAL/NTSC) */
static u8 zero;
static u8 machine[50], command[50];
#define palette (command + 2)

__attribute__((noinline)) static void transfer_reu(u16 c64, u32 reu, u16 len, u8 cmd)
{
    P8(0xDF02) = (u8)c64;
    P8(0xDF03) = (u8)(c64 >> 8);
    P8(0xDF04) = (u8)reu;
    P8(0xDF05) = (u8)(reu >> 8);
    P8(0xDF06) = (u8)(reu >> 16);
    P8(0xDF07) = (u8)len;
    P8(0xDF08) = (u8)(len >> 8);
    P8(0xDF01) = cmd;
}

/* REU'ens adresse taeller i VICE og den oprindelige REU kun inden for 512 KB (som front.c):
   der deles ved 64 KB-graenserne, som er billigere at regne paa. */
__attribute__((noinline)) static void dma(u16 c64, u32 reu, u16 len, u8 cmd)
{
    u16 room = (u16)(0u - (u16)reu);
    if (room && len > room) {
        transfer_reu(c64, reu, room, cmd);
        c64 += room;
        reu += room;
        len -= room;
    }
    transfer_reu(c64, reu, len, cmd);
}

/* linjer siden rammens start (linje TICK_LINE) */
__attribute__((noinline)) static u16 position(void)
{
    u8 high, low;
    u16 y;
    do {
        high = P8(0xD011);
        low = P8(0xD012);
    } while ((high ^ P8(0xD011)) & 0x80);
    y = (u16)(low | (high & 0x80) << 1);
    return y >= TICK_LINE ? y - TICK_LINE : y + lines - TICK_LINE;
}

/* fire i en af portene, venstre museknap, RETURN eller mellemrum */
static u8 pressed(void)
{
    u8 down;
    P8(0xDC00) = 0xFF;
    down = (u8)(~P8(0xDC00) | ~P8(0xDC01)) & 0x10;
    P8(0xDC00) = 0xFE;          /* kolonne 0: RETURN er raekke 1 */
    down |= (u8)~P8(0xDC01) & 0x02;
    P8(0xDC00) = 0x7F;          /* kolonne 7: mellemrum er raekke 4 */
    down |= (u8)~P8(0xDC01) & 0x10;
    P8(0xDC00) = 0xFF;
    return down;
}

__attribute__((noinline, section(".text.high.stopped"))) static u8 stopped(void)         /* RUN/STOP */
{
    u8 up;
    P8(0xDC00) = 0x7F;
    up = P8(0xDC01) & 0x80;
    P8(0xDC00) = 0xFF;
    return (u8)!up;
}

/* Afspilleren er faerdig: intet tryk maa ogsaa ramme menuen (og RUN/STOP ville afbryde KERNAL's
   indlaesning af kortet). Styrken saettes kun een gang af programmet (irq.s: irq_install). */
__attribute__((noinline, section(".text.high.goodbye"))) static void goodbye(void)
{
    u8 i;
    for (i = 0; i < 24; ++i) P8(0xD400 + i) = 0;
    P8(0xD418) = 15;
    while (pressed() || stopped()) ;
}

static u8 palette_command(u8 op, const u8 *rgb, u8 *reply)
{
    u8 i;
    command[0] = 4;
    command[1] = op;
    if (rgb)
        for (i = 0; i < 48; ++i) command[2 + i] = rgb[i];
    return uci_command(command, rgb ? 50 : 2, reply, reply ? 49 : 0);
}

UNUSED static void clear(u16 at, u16 len)
{
    P8(0xDF0A) = 0x40;          /* REU-adressen staar stille paa en nul-byte */
    dma(at, INTRO_REU + 6, len, 0x91);
    P8(0xDF0A) = 0;
}

#endif

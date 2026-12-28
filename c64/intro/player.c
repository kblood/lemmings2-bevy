/* Introens afspiller: koerer paa $9000, henter billeder og lyd fra REU'en og viser dem.
   Uden afbrydelser: poll() kaldes hele tiden og holder takten paa rasterlinjen, skifter mellem
   hires og multicolour paa de raekker, billedet vil, og spiller lyden. Billederne kopieres med
   REU-DMA ind i den skjulte skaerm (stykker a hoejst 160 byte), saa 1 MHz er nok. */
#include "intro.h"
#include "../uci.h"

typedef unsigned char u8;
typedef unsigned short u16;
typedef unsigned long u32;
#define P8(a) (*(volatile u8 *)(a))

#define TICK_LINE 251           /* en ramme regnes fra foerste linje under billedet */

static u32 pictures, sounds;    /* naeste byte i de to stroemme (REU) */
static u16 lines, last_pos;     /* rasterlinjer pr. ramme (PAL/NTSC) */
static u16 ticks, ntsc_skip;    /* rammer i PAL-takt, 1/50 s */
static u8 skip, armed, ntsc;
static u16 split_at[26];
static u8 split_mode[26], splits, split_next, first_mode;
static u8 head[8], col[4], run[3], audio[64], palette[48], machine[50], command[50];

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

static void read(const void *to, u32 *from, u16 len)
{
    dma((u16)to, *from, len, 0x91);
    *from += len;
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

static void sound_frame(void)
{
    u8 i, n;
    read(audio, &sounds, 1);
    n = audio[0];
    if (!n) return;
    if (n > 32) n = 32;
    read(audio, &sounds, (u16)(n * 2));
    for (i = 0; i < n * 2; i += 2) P8(0xD400 + audio[i]) = audio[i + 1];
}

static void tick(void)
{
    u8 down;
    P8(0xD016) = first_mode;
    split_next = 0;
    if (ntsc && ++ntsc_skip == 6) {     /* 60 Hz: hver sjette ramme taeller ikke */
        ntsc_skip = 0;
        return;
    }
    ++ticks;
    sound_frame();
    down = pressed();
    /* en knap, der var trykket, da introen startede, skal slippes foerst */
    if (!down) armed = 1;
    else if (armed) skip = 1;
}

/* Venter paa rasterlinjen `line` (58-242) og skifter i dens hoejre kant: maskinkode, saa
   tidspunktet kun svinger faa cykler. */
__attribute__((noinline)) static void switch_at(u8 line, u8 mode)
{
    __asm__ volatile("1: cmp $d012\n\tbne 1b\n\tldx #9\n2: dex\n\tbne 2b\n\tsty $d016"
                     :: "a"(line), "y"(mode) : "x", "c", "v");
}

static void poll(void)
{
    u16 p = position();
    if (p < last_pos) {
        tick();
        p = position();
    }
    last_pos = p;
    if (split_next < splits && p + 16 >= split_at[split_next]) {
        u16 at = split_at[split_next];
        u8 mode = split_mode[split_next];
        if (p < at)
            switch_at((u8)(at + TICK_LINE - lines), mode);
        else
            P8(0xD016) = mode;  /* for sent: hellere nu end slet ikke */
        ++split_next;
    }
}

/* Farve-RAM: sted, laengde (0 = uaendret), byte. Een DMA, saa den naas, foer billedet tegnes. */
static void colours(void)
{
    u16 len;
    read(col, &pictures, 4);
    len = (u16)(col[2] | col[3] << 8);
    if (len) {
        dma((u16)(col[0] | col[1] << 8), pictures, len, 0x91);
        pictures += len;
    }
}

/* Stykkerne til den skjulte skaerm: adresse, laengde, byte; 0,0,0 slutter. */
static void apply(void)
{
    for (;;) {
        poll();
        read(run, &pictures, 3);
        if (!run[1]) return;
        dma((u16)(run[0] | run[1] << 8), pictures, run[2], 0x91);
        pictures += run[2];
    }
}

/* hires/multicolour pr. tegnraekke -> skiftepunkter. Masken laeses byte for byte: det skal
   vaere faerdigt laenge foer foerste raekke, og 32-bit skift tager en halv skaerm paa 6502. */
static void plan_splits(const u8 *mask)
{
    u8 row, mode, previous, bits = mask[0];
    u16 at = (u16)(50 + lines - TICK_LINE);     /* linjen foer foerste tegnraekke */
    splits = 0;
    previous = first_mode = bits & 1 ? 0xC8 : 0xD8;
    for (row = 1; row < 25; ++row) {
        if (!(row & 7)) bits = mask[row >> 3];
        else bits >>= 1;
        at += 8;
        mode = bits & 1 ? 0xC8 : 0xD8;
        if (mode != previous) {
            split_at[splits] = at;
            split_mode[splits] = mode;
            ++splits;
            previous = mode;
        }
    }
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

static void clear(u16 at, u16 len)
{
    P8(0xDF0A) = 0x40;          /* REU-adressen staar stille paa en nul-byte */
    dma(at, INTRO_REU + 6, len, 0x91);
    P8(0xDF0A) = 0;
}

__attribute__((section(".text.entry"), used)) void intro_player(const char *pak)
{
    u8 flags, saved[6], port, ddr_a, ddr_b, own = 0, buffer = 0, dur, i;
    u16 target = 0, now;
    u32 offset[3][2];           /* lyd, faste farver, egne: sted og laengde i intro.bin */
    static u8 dir[32];
    extern u8 __bss_start[], __bss_end[];
    u8 *z;

    __asm__ volatile("php\n\tsei");
    for (z = __bss_start; z != __bss_end; ++z) *z = 0;
    ntsc = !P8(0x02A6);
    lines = ntsc ? 263 : 312;
    port = P8(0x01);
    P8(0x01) = 0x35;            /* RAM overalt undtagen I/O */
    saved[0] = P8(0xD011);
    saved[1] = P8(0xD016);
    saved[2] = P8(0xD018);
    saved[3] = P8(0xD015);
    saved[4] = P8(0xD020);
    saved[5] = P8(0xDD00);
    ddr_a = P8(0xDC02);         /* spillets mus lader kun kolonne 6 og 7 drive */
    ddr_b = P8(0xDC03);
    P8(0xDC02) = 0xFF;
    P8(0xDC03) = 0x00;
    P8(0xD011) = 0x0B;
    P8(0xD015) = 0;
    P8(0xD020) = 0;
    P8(0xD021) = 0;
    P8(0xD418) = 0;
    P8(0xDF0A) = 0;

    dma((u16)dir, INTRO_REU, sizeof dir, 0x91);
    for (i = 0; i < 3; ++i) {
        const u8 *d = dir + 8 + i * 8;
        offset[i][0] = d[0] | (u32)d[1] << 8 | (u32)d[2] << 16;
        offset[i][1] = d[4] | (u32)d[5] << 8 | (u32)d[6] << 16;
    }
    /* egne farver kun, naar maskinen kan skifte palet, og pakken er ved haanden */
    if (pak && uci_present() && offset[2][1] && !palette_command(0x51, 0, machine)) own = 1;
    if (pak && uci_present() && !uci_open(pak)) {
        u8 set = own ? 2 : 1;
        uci_seek(INTRO_PAK + offset[0][0]);
        uci_load_reu(INTRO_REU + offset[0][0], offset[0][1]);
        /* billedsaettet laegges altid paa de faste farvers plads */
        uci_seek(INTRO_PAK + offset[set][0]);
        uci_load_reu(INTRO_REU + offset[1][0], offset[set][1]);
        uci_close();
    }
    sounds = INTRO_REU + offset[0][0];
    pictures = INTRO_REU + offset[1][0];

    clear(0xA000, 8000);
    clear(0xE000, 8000);
    clear(0x8C00, 1000);
    clear(0xC000, 1000);
    clear(0xD800, 1000);
    P8(0xDD00) = (u8)((saved[5] & 0xFC) | 1);   /* bank 2: $8000 */
    P8(0xD018) = 0x38;
    first_mode = 0xD8;
    P8(0xD016) = first_mode;
    P8(0xD011) = 0x3B;
    last_pos = position();

    while (!skip) {
        read(head, &pictures, 1);
        dur = head[0];
        if (!dur) break;
        read(head + 1, &pictures, 6);
        flags = head[6];
        if (flags) read(palette, &pictures, 48);
        apply();                /* ind i den skjulte skaerm */
        target += dur;
        while (ticks < target && !skip) poll();
        /* vend billedet i starten af en ramme */
        now = ticks;
        while (ticks == now && !skip) poll();
        buffer ^= 1;
        P8(0xDD00) = (u8)((saved[5] & 0xFC) | (buffer ? 0 : 1));
        P8(0xD018) = buffer ? 0x08 : 0x38;
        P8(0xD021) = head[1];
        plan_splits(head + 2);
        split_next = 0;
        P8(0xD016) = first_mode;
        colours();
        if (flags && own) palette_command(0x52, palette, 0);
    }

    for (i = 0; i < 25; ++i) P8(0xD400 + i) = 0;
    P8(0xD011) = 0x0B;
    if (own) palette_command(0x52, machine, 0);
    while (pressed()) ;         /* trykket maa ikke ogsaa ramme menuen */
    P8(0xDC02) = ddr_a;
    P8(0xDC03) = ddr_b;
    P8(0xDD00) = saved[5];
    P8(0xD018) = saved[2];
    P8(0xD016) = saved[1];
    P8(0xD015) = saved[3];
    P8(0xD020) = saved[4];
    P8(0x01) = port;
    __asm__ volatile("plp");
    (void)saved[0];
}

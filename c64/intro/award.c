/* Talisman-scenen efter "Award me!" og beskeden efter den sidste stamme; data og format staar i
   src/award.rs. Ligger paa $9000 som introens afspiller og koerer med afbrydelserne slaaet fra:
   alt tages paa rasterlinjen. Billederne bygges i den skjulte skaerm; de stykker, der er vundet,
   toner frem eet for eet, og stammens eget flyver ind som multicolour-sprites. */
#include "faelles.h"

#define SET (INTRO_REU + SCENE_SET)
#define PROGRESS 0x5F0006ul     /* front.h: FRONT_SAVE, forbi "L2SV" og to flag (front.c) */
#define LEVELS 10
#define TRIBES 12
#define PIECES 12
#define MESSAGE 12              /* argumentet, naar det er beskeden */
#define FADE 4                  /* toningens trin; originalen har 16 a to rammer */
#define FADE_TICKS 8
#define PAUSE 52                /* mellem to stykker */
#define PATH 81                 /* skridt, det sidste stykke flyver, a to rammer */
/* mellem spritene og fremgangen; gemt sammen med dem (SAVED_LOW) */
#define HERE __attribute__((section(".tables")))

static u8 ntsc, ntsc_skip, buffer, state[PIECES], medal[TRIBES];
static u8 armed, hold, hit, leave;
static u16 last_pos, ticks;
static u32 sound;               /* naeste byte af lyden; 0 = ingen */
HERE static u8 set[256];             /* saettets hoved */
HERE static u8 progress[2 * TRIBES * LEVELS];
/* det stykke, der er i gang */
static u8 cells;
HERE static u16 cell[80];
HERE static u32 table[80];
HERE static u8 colour[80];
/* og det, der flyver */
#define HIGH(name) __attribute__((noinline, section(".text.high." name)))
static u8 count, place[13 * 3];

static u32 u24(const u8 *p)
{
    return p[0] | (u16)p[1] << 8 | (u32)p[2] << 16;
}

static void silence(void)
{
    u8 i;
    for (i = 0; i < 25; ++i) P8(0xD400 + i) = 0;
}

static void tick(void)
{
    HERE static u8 w[65];
    u8 down, i;
    if (ntsc && ++ntsc_skip == 6) {     /* 60 Hz: hver sjette ramme taeller ikke */
        ntsc_skip = 0;
        return;
    }
    ++ticks;
    if (sound) {
        dma((u16)w, sound, 65, 0x91);
        if (w[0] > 32) sound = 0;
        else {
            sound += 1 + 2 * w[0];
            for (i = 1; i <= 2 * w[0]; i += 2) P8(0xD400 + w[i]) = w[i + 1];
        }
    }
    down = pressed();
    if (!down) armed = 1, hold = 0;
    else if (armed) armed = 0, hit = 1;
    else if (hold < 100 && ++hold == 50) leave = 1;
    P8(0xDC00) = 0x7F;          /* RUN/STOP */
    if (!(P8(0xDC01) & 0x80)) leave = 1;
    P8(0xDC00) = 0xFF;
}

/* 1, naar en ny ramme lige er begyndt under billedet. */
static u8 poll(void)
{
    u16 p = position(), before = last_pos;
    last_pos = p;
    if (p >= before) return 0;
    tick();
    return 1;
}

static void wait(u8 n)
{
    u16 until = ticks + n;
    while ((short)(until - ticks) > 0 && !hit && !leave) poll();
}

/* Et metals lyd; afstandene staar foerst i lydenes stykke. */
static void play(u8 m)
{
    u32 at = SET + u24(set + 54);
    u8 d[2];
    silence();
    if (hit) return;
    dma((u16)d, at + (m - 1) * 2, 2, 0x91);
    sound = at + (d[0] | (u16)d[1] << 8);
}

/* Den skjulte skaerm frem, i starten af en ramme; saa farve-RAM'en, foer billedet begynder. */
static void flip(void)
{
    u8 i;
    while (!poll()) ;
    buffer ^= 1;
    P8(0xDD00) ^= 1;
    P8(0xD018) = buffer ? 0x08 : 0x38;
    for (i = 0; i < cells; ++i) P8(0xD800 + cell[i]) = colour[i];
}

static const u8 *piece(u8 j) { return set + 64 + j * 16; }

/* Finder stykkets celler; hvad der staar i dem, afhaenger af de andre stykker i dem. */
static void prepare(u8 j)
{
    const u8 *p = piece(j);
    u32 at = SET + u24(p + 2);
    u8 i, d[8];
    cells = 0;
    for (i = 0; i < p[1]; ++i, at += 8) {
        u8 mix = 0;
        poll();
        dma((u16)d, at, 8, 0x91);
        if (d[5]) mix = state[d[6]];
        if (d[5] > 1) mix |= (u8)(state[d[7]] << 2);
        cell[i] = d[0] | (u16)d[1] << 8;
        table[i] = SET + u24(d + 2) + (u16)mix * 160;
    }
    cells = p[1];
}

/* Cellerne, som de ser ud i tilstanden s, i den skjulte skaerm. */
static void draw(u8 s)
{
    u16 bitmap = buffer ? 0xA000 : 0xE000, screen = buffer ? 0x8C00 : 0xC000;
    u8 i;
    for (i = 0; i < cells; ++i) {
        u32 at = table[i] + s * 10;
        poll();
        dma(bitmap + cell[i] * 8, at, 8, 0x91);
        dma(screen + cell[i], at + 8, 1, 0x91);
        dma((u16)&colour[i], at + 9, 1, 0x91);
    }
}

static void appear(u8 j, u8 m)
{
    u8 f;
    prepare(j);
    play(m);
    for (f = 0; f < FADE && !hit && !leave; ++f) {
        u16 start = ticks;
        draw((u8)(4 + (m - 1) * FADE + f));
        flip();
        wait((u8)(FADE_TICKS - (u8)(ticks - start)));
    }
    draw(m);
    flip();
    draw(m);                    /* begge skaerme skal have det */
    state[j] = m;
    wait(PAUSE);
}

/* Viser en ramme: de foerste otte under billedet, resten naar deres forgaenger er tegnet. */
static void sprites(void)
{
    u8 k, h = 0, b = 1, on = 0, high = 0;
    const u8 *p = place;
    for (k = 0; k < count; ++k, p += 3) {
        if (k > 7 && p[0] && p[-24]) {
            u8 line = (u8)(p[-24] + 21);
            /* rammen begynder i linje 251. Bit 8 laeses foerst: skifter linjen fra 311 til 0
               midt i det hele, venter vi bare een gang til */
            while (P8(0xD011) & 0x80 || P8(0xD012) < line || P8(0xD012) > 250) ;
        }
        on &= (u8)~b;
        if (p[0]) {
            P8(0xD001 + h) = p[0];
            P8(0xD000 + h) = p[1];
            P8(0x8FF8 + k % 8) = k;
            high = p[2] ? high | b : high & (u8)~b;
            P8(0xD010) = high;
            on |= b;
        }
        if (p[0] || k < 8) P8(0xD015) = on;
        h = (h + 2) & 15;
        b <<= 1;
        if (!b) b = 1;
    }
}

static void fly(u8 j, u8 m)
{
    const u8 *p = piece(j);
    u32 at = SET + u24(p + 5) + (u16)((u8)(m - 1) << 2) * 256, path = SET + u24(p + 8);
    u8 i, d, head[4];
    dma((u16)head, at, 4, 0x91);
    count = head[0];
    dma(TEXT_LOW, at + 64, 832, 0x91);
    if (buffer) {               /* spritene ligger i bank 2; begge skaerme er ens */
        cells = 0;
        flip();
    }
    prepare(j);
    draw(m);                    /* saa ligger det klar i den anden skaerm, naar det er fremme */
    P8(0xD01C) = 0xFF;
    P8(0xD017) = P8(0xD01B) = P8(0xD01D) = 0;
    P8(0xD025) = head[1];
    P8(0xD026) = head[3];
    for (i = 0; i < 8; ++i) P8(0xD027 + i) = head[2];
    for (d = 0; d < PATH && !hit && !leave; ++d) {
        u16 start = ticks;
        dma((u16)place, path, (u16)count * 3, 0x91);
        path += count * 3;
        do {
            while (!poll()) ;
            sprites();
        } while ((u16)(ticks - start) < 2);
    }
    play(m);
    flip();
    P8(0xD015) = 0;
}

HIGH("show") static void show(u8 at, u8 mode)
{
    u32 from = SET + u24(set + at);
    dma(0xA000, from, 8000, 0x91);
    dma(0xE000, from, 8000, 0x91);
    dma(0x8C00, from + 8000, 1000, 0x91);
    dma(0xC000, from + 8000, 1000, 0x91);
    dma(0xD800, from + 9000, 1000, 0x91);
    P8(0xD016) = mode;
    while (!poll()) ;
    P8(0xD011) = 0x3B;
}

/* Metallerne, som originalen ($170ac): alle ti baner klaret, og saa det daarligste af de ti.
   Giver 0, eller hvis alle tolv er klaret, 1, og 2 med guld og mindst 30 reddet overalt. */
HIGH("results") static u8 results(void)
{
    u8 t, i, all = 2;
    const u8 *p = progress;
    dma((u16)progress, PROGRESS, sizeof progress, 0x91);
    for (t = 0; t < TRIBES; ++t) {
        u8 least = 3;
        for (i = 0; i < LEVELS; ++i, ++p) {
            u8 m = p[TRIBES * LEVELS];
            if (!*p || !m) least = 0;
            if (m < least) least = m;
            if (*p < 30 && all) all = 1;
        }
        medal[t] = least;
        if (!least) all = 0;
        if (least < 3 && all) all = 1;
    }
    return all;
}

__attribute__((section(".text.entry"), used)) u8 award(u8 what)
{
    u8 saved[6], port, ddr_a, ddr_b, own = 0, i, all = 0;
    extern u8 __bss_start[], __bss_end[];
    u8 *z;

    __asm__ volatile("php\n\tsei");
    for (z = __bss_start; z != __bss_end; ++z) *z = 0;
    ntsc = !P8(0x02A6);
    lines = ntsc ? 263 : 312;
    port = P8(0x01);
    P8(0x01) = 0x35;
    saved[0] = P8(0xD011);
    saved[1] = P8(0xD016);
    saved[2] = P8(0xD018);
    saved[3] = P8(0xD015);
    saved[4] = P8(0xD020);
    saved[5] = P8(0xDD00);
    ddr_a = P8(0xDC02);
    ddr_b = P8(0xDC03);
    P8(0xDC02) = 0xFF;
    P8(0xDC03) = 0x00;
    P8(0xD011) = 0x0B;
    P8(0xD015) = 0;
    P8(0xD020) = 0;
    P8(0xD021) = 0;
    P8(0xDF0A) = 0;
    silence();
    dma(INTRO_FLAG_FROM, INTRO_FLAG, 1, 0x90);
    dma(TEXT_LOW, SAVED, SAVED_LOW, 0x90);
    dma((u16)set, SET, sizeof set, 0x91);
    if (what & 0x80 && uci_present() && !palette_command(0x51, 0, machine)) {
        own = 1;
        palette_command(0x52, set, 0);
    }
    what &= 0x7F;
    hold = 100;                 /* en knap, der er nede fra foer, taeller ikke */
    P8(0xDD00) = (u8)((saved[5] & 0xFC) | 1);   /* bank 2: $8000 */
    P8(0xD018) = 0x38;
    last_pos = position();

    if (what == MESSAGE) show(51, 0xC8);
    else {
        all = results();
        show(48, 0xD8);
        wait(PAUSE / 2);
        for (i = 0; i < PIECES && !leave; ++i) {
            u8 t = piece(i)[0];
            if (medal[t] && t != what) appear(i, medal[t]);
        }
        for (i = 0; i < PIECES && !leave; ++i)
            if (piece(i)[0] == what && medal[what]) fly(i, medal[what]);
    }
    hit = 0;
    while (!hit && !leave) poll();

    silence();
    P8(0xD011) = 0x0B;
    P8(0xD015) = 0;
    dma(TEXT_LOW, SAVED, SAVED_LOW, 0x91);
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
    return all;
}

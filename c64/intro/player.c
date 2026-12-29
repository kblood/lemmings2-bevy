/* Introens afspiller: koerer paa $9000, henter billeder og lyd fra REU'en og viser dem.
   poll() kaldes hele tiden, holder takten paa rasterlinjen og spiller lyden. Skiftet mellem hires
   og multicolour paa de raekker, billedet vil, sker i en rasterafbrydelse, saa kopieringen ikke
   kan komme for sent til det. Billederne kopieres med REU-DMA ind i den skjulte skaerm (stykker a
   hoejst 160 byte: saa laenge kan en afbrydelse hoejst blive forsinket), saa 1 MHz er nok.

   Slutningen (hovedets byte 32 = 8) er samme slags film med slutmelodien i stedet for lydstroemmen,
   sider, der venter paa et tryk, og tekst i sprites (hires) oven paa hoejre halvdel. */
#include "faelles.h"

#define SPLIT_TOP 30            /* rasterlinje: oeverste punkt i skiftetabellen, over billedet */
#define SPLIT_EARLY 4           /* linjer: afbrydelsen kommer foer skiftet; en DMA kan forsinke den */

static u32 pictures, sounds;    /* naeste byte i de to stroemme (REU) */
static u16 last_pos;
static u16 ticks, ntsc_skip;    /* rammer i PAL-takt, 1/50 s */
static u8 skip, armed, ntsc;
/* Skiftene i to sider a 32: rasterlinjen, afbrydelsen kommer paa (0 = slut), og $D016. Punkt 0 er
   altid oeverst i billedet; dér tages den nyeste side (split_page) i brug. */
__attribute__((used)) u8 split_at[64], split_mode[64], split_page, split_live, split_next;
extern void split_irq(void);

/* Afbrydelsen: venter de sidste linjer og skifter i linjens hoejre kant (maskinkode, saa
   tidspunktet kun svinger faa cykler). */
__asm__(".section .text.split_irq,\"ax\",@progbits\n"
        ".global split_irq\n"
        "split_irq:\n"
        "  pha\n  txa\n  pha\n  tya\n  pha\n"
        "  lda #1\n  sta $d019\n"
        "  lda split_next\n  bne 1f\n"
        "  lda split_page\n  sta split_live\n"
        "1: lda split_next\n  clc\n  adc split_live\n  tax\n"
        "  ldy split_mode,x\n"
        "  lda split_at,x\n  clc\n  adc #4\n"      /* SPLIT_EARLY */
        "2: cmp $d012\n  beq 3f\n  bcs 2b\n"
        "3: ldx #10\n"
        "4: dex\n  bne 4b\n"
        "  sty $d016\n"
        "  inc split_next\n"
        "  lda split_next\n  clc\n  adc split_live\n  tax\n"
        "  lda split_at,x\n  bne 5f\n"
        "  sta split_next\n  lda #30\n"             /* SPLIT_TOP */
        "5: sta $d012\n"
        "  pla\n  tay\n  pla\n  tax\n  pla\n"
        "  rti\n");

/* ---------- tekst i sprites ---------- */
/* Syv sprites ved siden af hinanden daekker hoejre halvdel. Tekstens linjer er 12 punkter hver, saa
   en sprite (21 linjer) rummer to, og tre linjer er fri til at flytte spritene ned til de naeste. */
#define TEXT_HIGH 0xD000u       /* og til bank 3, under I/O */
__attribute__((used)) u8 bands[64];     /* pr. baand: Y og syv sprites (numre fra $40) */
__attribute__((used)) u8 text_next, text_end, text_ready, text_label;
extern void text_irq(void);
static u8 text_on;

__asm__(".section .text.high.text_irq,\"ax\",@progbits\n"
        ".global text_irq\n"
        "text_irq:\n"
        "  pha\n  txa\n  pha\n  tya\n  pha\n"
        "  lda #1\n  sta $d019\n"
        "  ldx text_next\n  bpl 8f\n  jmp 5f\n8:\n  bne 1f\n"
        "  lda #$d8\n  sta $d016\n"
        "1: ldy bands,x\n"
        "  sty $d001\n  sty $d003\n  sty $d005\n  sty $d007\n  sty $d009\n  sty $d00b\n  sty $d00d\n"
        /* spritenes numre maa foerst skiftes, naar baandet over er tegnet faerdigt */
        "  lda text_ready\n"
        "2: cmp $d012\n  bcs 2b\n"
        ".irp n,0,1,2,3,4,5,6\n"
        "  lda bands+1+\\n,x\n  sta $c3f8+\\n\n  and #$3f\n  sta $8ff8+\\n\n"
        ".endr\n"
        "  tya\n  clc\n  adc #20\n  sta text_ready\n"
        "  txa\n  adc #8\n  tax\n"             /* menten er 0 */
        "  tya\n  adc #16\n  tay\n"            /* fem linjer foer: en DMA kan forsinke os */
        "  cpx text_end\n  bcc 6f\n"
        "  ldx text_label\n  beq 4f\n"
        "  ldy #230\n  bne 6f\n"
        /* knappens tekst nederst staar i bitmappen: de to sidste raekker er hires */
        "5: lda #233\n"
        "3: cmp $d012\n  bcs 3b\n"
        /* i linje 234's hoejre halvdel eller i 235: dér er alt ens i begge tilstande (slut.rs: seam) */
        "  ldy #7\n"
        "7: dey\n  bne 7b\n"
        "  lda #$c8\n  sta $d016\n"
        "  ldx #0\n"
        "4: stx text_ready\n  ldy #30\n"
        "6: stx text_next\n  sty $d012\n"
        "  pla\n  tay\n  pla\n  tax\n  pla\n"
        "  rti\n");
static u8 head[8], col[4];
__attribute__((used)) u8 run[3];
__attribute__((used)) static u8 audio[64];
static u32 sounds_end;          /* introen kan vare laengere end lyden */
static u8 film;                 /* slutningen: sider, tekst og melodi */
static u8 hit, hold;            /* et nyt tryk; hvor laenge knappen er holdt */
static u16 tune_wait, tune_at, tune_back;    /* tune_at: billeder til enden */
__attribute__((used)) static u32 tune_pos;
/* slutmelodien (main.c): "L2TU", billeder, det billede, den fortsaetter fra, og registrene fra +16 */
#define TUNE 0xA0000ul
#define F_PALETTE 1
#define F_WAIT 2                /* billedet staar, til der trykkes */
#define F_TEXT 4                /* ny tekst i spritene */
#define F_SAME 8                /* intet nyt billede */
#define F_TEXTOFF 16

static void read(const void *to, u32 *from, u16 len)
{
    dma((u16)to, *from, len, 0x91);
    *from += len;
}

/* Et billede af melodien, som irq.s spiller den: fem byte pr. stemme. */
__attribute__((noinline, section(".text.high.tune"))) static void tune_frame(void)
{
    if (tune_wait) {
        --tune_wait;
        return;
    }
    if (!tune_at) {             /* foerste gang fra begyndelsen, saa fra billedet i hovedet */
        dma((u16)audio, TUNE, 8, 0x91);
        if (audio[2] != 'T') return;
        tune_pos = (u16)(tune_back + 1);        /* TUNE + 16 + 16 gange billedet */
        __asm__ volatile("  ldx #4\n1: asl tune_pos\n  rol tune_pos+1\n  rol tune_pos+2\n"
                         "  dex\n  bne 1b\n" : : : "a", "x", "memory");
        ((u8 *)&tune_pos)[2] |= (u8)(TUNE >> 16);
        tune_at = P16(audio + 4) - tune_back;
        tune_back = P16(audio + 6);
    }
    --tune_at;
    read(audio, &tune_pos, 16);
    __asm__ volatile(           /* der er kun faa byte til overs */
        "  ldx #0\n  ldy #0\n  clc\n"
        "1: lda audio,x\n  sta $d400,y\n"
        "  lda audio+1,x\n  sta $d401,y\n"
        "  lda audio+2,x\n  sta $d403,y\n"
        "  lda audio+4,x\n  and #$f0\n  sta $d405,y\n"
        "  lda audio+4,x\n  ora #$f0\n  sta $d406,y\n"
        "  lda audio+3,x\n  sta $d404,y\n"
        "  tya\n  adc #7\n  tay\n  txa\n  adc #5\n  tax\n"
        "  cpx #15\n  bcc 1b\n" : : : "a", "x", "y", "memory");
}

static void sound_frame(void)
{
    u8 i, n;
    if (film) {
        tune_frame();
        return;
    }
    if (sounds >= sounds_end) return;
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
    if (ntsc && ++ntsc_skip == 6) {     /* 60 Hz: hver sjette ramme taeller ikke */
        ntsc_skip = 0;
        return;
    }
    ++ticks;
    sound_frame();
    down = pressed();
    /* en knap, der var trykket, da introen startede, skal slippes foerst */
    if (!down) armed = 1, hold = 0;
    else if (armed) {
        armed = 0;
        hit = 1;
        if (!film) skip = 1;
    }
    /* slutningen har mange sider: RUN/STOP, eller et sekund paa knappen, forlader den */
    else if (film && hold < 100 && ++hold == 50) skip = 1;
    if (film && stopped()) skip = 1;
}

static void poll(void)
{
    u16 p = position();
    if (p < last_pos) {
        tick();
        p = position();
    }
    last_pos = p;
}

/* Til starten af en ramme (linje TICK_LINE). */
__attribute__((noinline)) static void next_frame(void)
{
    u8 now = (u8)ticks;
    while ((u8)ticks == now && !skip) poll();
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

/* Som apply(), men hoejst 16 stykker og uden at regne paa REU-adressen: den taeller REU'en selv op
   (~80 cykler pr. stykke mod ~700). Giver 1, naar listen er slut. */
__attribute__((noinline)) static u8 copy_runs(void)
{
    u8 done;
    __asm__ volatile(
        "  ldx #16\n"
        "1: lda #<run\n  sta $df02\n  lda #>run\n  sta $df03\n"
        "  lda #3\n  sta $df07\n  lda #0\n  sta $df08\n"
        "  lda #$91\n  sta $df01\n"
        "  lda run+1\n  beq 2f\n"
        "  sta $df03\n  lda run\n  sta $df02\n  lda run+2\n  sta $df07\n"
        "  lda #0\n  sta $df08\n  lda #$91\n  sta $df01\n"
        "  dex\n  bne 1b\n"
        "  lda #0\n  beq 3f\n"
        "2: lda #1\n"
        "3:\n" : "=a"(done) : : "x", "memory");
    return done;
}

/* Stykkerne til den skjulte skaerm: adresse, laengde, byte; 0,0,0 slutter. */
static void apply(void)
{
    /* REU'ens taeller gaar ikke over en graense paa 512 KB (se dma()): dér tages den langsomme vej */
    if ((pictures & 0x7FFFFul) < 0x7C000ul) {
        u16 from = (u16)pictures;
        u8 done;
        do {
            u8 low, high, bank;
            poll();             /* lyden bruger ogsaa REU'en: saet adressen bagefter */
            P8(0xDF04) = (u8)pictures;
            P8(0xDF05) = (u8)(pictures >> 8);
            P8(0xDF06) = (u8)(pictures >> 16);
            done = copy_runs();
            low = P8(0xDF04);
            high = P8(0xDF05);
            bank = (u8)(pictures >> 16);
            if (high < (u8)(from >> 8)) ++bank;     /* et billede er under 64 KB */
            from = (u16)(low | high << 8);
            pictures = (u32)bank << 16 | from;
        } while (!done);
        return;
    }
    for (;;) {
        poll();
        read(run, &pictures, 3);
        if (!run[1]) return;
        dma((u16)(run[0] | run[1] << 8), pictures, run[2], 0x91);
        pictures += run[2];
    }
}

/* hires/multicolour pr. tegnraekke -> skiftetabellen paa den ledige side. */
static void plan_splits(const u8 *mask)
{
    u8 row, mode, previous, bits = mask[0];
    u8 n = split_page ^ 32;
    u8 line = 50 - SPLIT_EARLY; /* skiftet sker paa linjen foer tegnraekken (raekke 0: linje 50) */
    split_at[n] = SPLIT_TOP;
    split_mode[n] = previous = bits & 1 ? 0xC8 : 0xD8;
    for (row = 1; row < 25; ++row) {
        if (!(row & 7)) bits = mask[row >> 3];
        else bits >>= 1;
        line += 8;
        mode = bits & 1 ? 0xC8 : 0xD8;
        if (mode != previous) {
            ++n;
            split_at[n] = line;
            split_mode[n] = mode;
            previous = mode;
        }
    }
    split_at[n + 1] = 0;
}

/* DMA til RAM under I/O: overfoerslen begynder ved en skrivning til $FF00 (den er bitmap B's).
   En side ad gangen, saa baandenes afbrydelse kan komme til; REU'en taeller selv adresserne op. */
__attribute__((noinline, section(".text.high.under"))) static void under(u16 c64, u32 reu, u8 pages, u8 cmd)
{
    transfer_reu(c64, reu, 256, cmd);
    for (;;) {
        __asm__ volatile("php\n\tsei");
        P8(0x01) = 0x34;
        P8(0xFF00) = P8(0xFF00);
        P8(0x01) = 0x35;
        __asm__ volatile("plp");
        if (!--pages) break;
        P8(0xDF07) = 0;
        P8(0xDF08) = 1;
        P8(0xDF01) = cmd;
    }
}

/* Tekstblokken: farve, antal baand, antal sprites; baandene; spritene. Hentes under billedet. */
__attribute__((noinline, section(".text.high.text"))) static void text(u8 both)
{
    static const u8 x[7] = { 0xB8, 0xD0, 0xE8, 0x00, 0x18, 0x30, 0x48 };
    u16 len;
    u8 i;
    read(col, &pictures, 3);
    text_end = (u8)(col[1] * 8);
    len = (u16)col[2] * 64;
    read(bands, &pictures, text_end);
    for (i = 0; i < 7; ++i) {
        P8(0xD000 + i * 2) = x[i];
        P8(0xD027 + i) = col[0];
    }
    P8(0xD010) = 0x78;
    P8(0xD017) = P8(0xD01B) = P8(0xD01C) = P8(0xD01D) = 0;
    /* spritene i den raekkefoelge, de vises: de foerste baand naar det, selv om det varer 70 linjer */
    under(TEXT_HIGH, pictures, (u8)((col[2] + 3) >> 2), 0x81);
    if (both) dma(TEXT_LOW, pictures, len, 0x91);
    pictures += len;
}

/* Skifter mellem de to afbrydelser; kaldes under billedet. */
__attribute__((noinline)) static void text_mode(u8 on)
{
    __asm__ volatile("php\n\tsei");
    P8(0xD015) = on ? 0x7F : 0;
    text_on = on;
    text_next = text_ready = 0;
    split_next = 0;
    P16(0xFFFE) = on ? (u16)text_irq : (u16)split_irq;
    P8(0xD012) = SPLIT_TOP;
    P8(0xD019) = 0xFF;
    __asm__ volatile("plp");
}

__attribute__((section(".text.entry"), used)) u8 intro_player(u8 with_own)
{
    u8 flags = 0, saved[6], port, ddr_a, ddr_b, own = 0, buffer = 0, dur, i;
    u8 irq_mask;
    u16 target = 0, irq;
    u32 offset[3][2];           /* lyd, faste farver, egne: sted og laengde i intro.bin */
    static u8 dir[48];
    u32 jump = 0;               /* hertil gaar et tryk, mens filmen koerer */
    u8 jump_buffer = 0;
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
    /* egne farver: indlaeseren har lagt det saet paa de faste farvers plads */
    if (with_own & 0x81 && uci_present() && !palette_command(0x51, 0, machine)) own = 1;
    sounds = INTRO_REU + offset[0][0];
    sounds_end = sounds + offset[0][1];
    pictures = INTRO_REU + offset[1][0];
    film = dir[32];
    if (film) {
        dma(INTRO_FLAG_FROM, INTRO_FLAG, 1, 0x90);
        hold = 100;             /* en knap, der er nede fra foer, taeller ikke */
        const u8 *d = dir + 36 + (with_own & 0x81 ? 4 : 0);
        jump = pictures + (d[0] | (u32)d[1] << 8 | (u32)d[2] << 16);
        jump_buffer = d[3];
        tune_wait = (u16)(dir[33] | (u16)dir[34] << 8);
        P8(0xD418) = 15;
        /* spritenes plads tilhoerer menuerne og musikken */
        dma(TEXT_LOW, SAVED, SAVED_LOW, 0x90);
        under(TEXT_HIGH, SAVED + SAVED_LOW, 16, 0x80);
    }

    clear(0xA000, 8000);
    clear(0xE000, 8000);
    clear(0x8C00, 1000);
    clear(0xC000, 1000);
    clear(0xD800, 1000);
    P8(0xDD00) = (u8)((saved[5] & 0xFC) | 1);   /* bank 2: $8000 */
    P8(0xD018) = 0x38;
    P8(0xD016) = 0xD8;
    P8(0xD011) = 0x3B;
    /* rasterafbrydelsen til skiftene; programmets egen (irq.s) laegges tilbage bagefter */
    split_at[0] = split_at[32] = SPLIT_TOP;
    split_mode[0] = split_mode[32] = 0xD8;
    irq = P16(0xFFFE);
    irq_mask = P8(0xD01A);
    P16(0xFFFE) = (u16)split_irq;
    P8(0xD012) = SPLIT_TOP;
    P8(0xD019) = 0xFF;
    P8(0xD01A) = 1;
    __asm__ volatile("cli");
    last_pos = position();

    while (!skip) {
        if (hit && jump && pictures < jump) {   /* frem til foerste side */
            if (buffer != jump_buffer) {
                /* siden skal ind i den skaerm, der vises: sort imens */
                next_frame();
                P8(0xD011) = 0x2B;
            }
            pictures = jump;
            buffer = jump_buffer;
            tune_wait = 0;
            target = ticks;
        }
        hit = 0;
        read(head, &pictures, 1);
        dur = head[0];
        if (!dur) break;
        read(head + 1, &pictures, 6);
        flags = head[6];
        plan_splits(head + 2);  /* foer vi venter: det tager tid */
        if (flags & F_PALETTE) read(palette, &pictures, 48);
        if (!(flags & F_SAME)) {
            apply();                        /* ind i den skjulte skaerm */
            if (flags & F_TEXT) text(1);    /* den foerste side: mange sprites, saa i god tid */
        }
        target += dur;
        while ((short)(target - ticks) > 0 && !skip && !hit) poll();
        if (flags & F_TEXT) {
            /* fra linje 218 er alle baand sat op, og text() naar foerst spritene efter det sidste: paa
               NTSC er der ellers ikke tid til en hel side, foer den vises */
            while (position() < lines - 33) poll();
            if (flags & F_SAME) text(0);
            if (!text_on) text_mode(1);
        }
        /* vend billedet i starten af en ramme */
        next_frame();
        text_label = head[5] ? 0x80 : 0;    /* raekke 24 er hires */
        if (!(flags & F_SAME)) {
            buffer ^= 1;
            P8(0xDD00) = (u8)((saved[5] & 0xFC) | (buffer ? 0 : 1));
            P8(0xD018) = buffer ? 0x08 : 0x38;
            P8(0xD021) = head[1];
            P8(0xD011) = 0x3B;
            split_page ^= 32;   /* tages i brug oeverst i billedet */
            colours();
        }
        if (flags & F_TEXTOFF) text_mode(0);
        if (flags & F_PALETTE && own) palette_command(0x52, palette, 0);
        if (flags & F_WAIT) {
            hit = 0;
            while (!hit && !skip) poll();
            hit = 0;
            target = ticks;
        }
    }

    P8(0xD418) = 0;
    P8(0xD011) = 0x0B;
    __asm__ volatile("sei");
    P8(0xD01A) = 0;
    P16(0xFFFE) = irq;
    P8(0xD012) = 120;           /* irq.s: irq_install */
    P8(0xD019) = 0xFF;
    P8(0xD01A) = irq_mask;
    if (film) {
        P8(0xD015) = 0;
        dma(TEXT_LOW, SAVED, SAVED_LOW, 0x91);
        under(TEXT_HIGH, SAVED + SAVED_LOW, 16, 0x81);
    }
    if (own) palette_command(0x52, machine, 0);
    goodbye();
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
    return 0;
}

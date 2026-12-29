/* Proeve af tegningen (test/tegn.py; "sh build.sh tegn" tager filen med ind i
   main.c). Spiller en liste af tildelinger med et billede pr. trin, uden at se paa
   uret, saa trin og billede altid svarer til hinanden, og skriver til REU'en:
   $5B0000 ind: u16 trin, u16 tildelinger, u16 gem hvert N'te billede,
           u16 kameraet flytter sig hvert N'te trin; ud: "OK" paa +8;
           tildelinger {u16 trin, u8 lemming, u8 evne} fra +16;
   $B00000 tidspunkter: 16 a 4 byte pr. trin (CIA2: billeder og cyklusser);
   $C00000 billederne a 8 KB: bitmap 6400, skaerm 800, farver 800. */
static u8 tegn_at[16][4];
static u16 tegn_head[8];
static struct { u16 pass; u8 lemming, skill; } tegn_give;

/* timer B (billeder) og A (cyklusser), som de staar; begge taeller ned */
void tegn_mark(u8 n)
{
    u8 *t = tegn_at[n];
    __asm__ volatile("sei");
    do {
        t[0] = P8(0xDD06);
        t[1] = P8(0xDD07);
        do {
            t[3] = P8(0xDD05);
            t[2] = P8(0xDD04);
        } while (t[3] != P8(0xDD05));
    } while (t[0] != P8(0xDD06));
    __asm__ volatile("cli");
}

/* et skridt mod den foerste figur, der er paa banen */
static void tegn_camera(void)
{
    const u8 *l = lems;
    u8 i;
    int dx, dy;
    for (i = 0; i < core_state[8]; ++i, l += 16) {
        if (l[13]) continue;
        view_origin(LIVE);
        dx = *(const int *)l - view_ox - 160;
        dy = *(const int *)(l + 2) - view_oy - 80;
        view_scroll(dx > 40 ? 1 : dx < -40 ? -1 : 0, dy > 24 ? 1 : dy < -24 ? -1 : 0);
        return;
    }
}

/* ser view_hover en figur, netop naar der er en i pc'ens felt, som ikke er skjult? 0 = ja */
static u8 tegn_pick(u16 x, u8 y)
{
    int lx, ly;
    u8 i, some = 0;
    const u8 *l = lems;
    view_origin(LIVE);
    lx = view_ox + (int)x;
    ly = view_oy + y;
    for (i = 0; i < core_state[8]; ++i, l += 16) {
        int dx = lx - *(const int *)l, dy = ly - *(const int *)(l + 2);
        if (l[13] || dx < -5 || dx > 4 || dy < -11 || dy > 0) continue;
        if (tribe) {
            u8 stat = 0;
            reu(FETCH, &stat, 0x5400cul + (u16)i * 16, 1);
            if (stat & 4) continue;
        } else if (l[6] == 0x18 && l[8] >= 0x10) continue;
        some = 1;
    }
    return (u8)(some != (view_hover(x, y, LIVE) != 0));
}

static void tegn_run(void)
{
    u16 pass, next = 0;
    u32 picture = 0xc00000ul;
    u8 port;
    level = 0;
    {
        u8 b[2];
        reu(FETCH, b, 0x7f053ul, 2);
        level = b[1];
    }
    state = S_PLAY;
    P8(0xD015) = 0;
    if (!start_level()) for (;;) P8(0xD020)++;
    reu(FETCH, tegn_head, 0x5b0000ul, sizeof tegn_head);
    view_first();
    curx = 160;
    cury = 80;
    for (pass = 0; pass < tegn_head[0]; ++pass) {
        while (next < tegn_head[1]) {
            reu(FETCH, &tegn_give, 0x5b0010ul + (u32)next * 4, 4);
            if (tegn_give.pass != pass) break;
            core_give(tegn_give.lemming, tegn_give.skill);
            ++next;
        }
        if (tribe) pointer();
        tegn_mark(8);
        core_pass(m1out);
        tegn_mark(9);
        ++fx_clock;
        if (tegn_head[3] && !(pass % tegn_head[3])) tegn_camera();
        tegn_mark(0);
        view_render();
        tegn_mark(6);
        view_hover(curx, cury, LIVE);
        tegn_mark(7);
        tegn_at[10][0] = core_active;
        for (port = 0; port < 3; ++port)        /* et sted ved en figur ad gangen */
            if (tegn_pick((u16)((lems[(pass + port) % 40 * 16] + port * 3) & 0xff), (u8)(lems[(pass + port) % 40 * 16 + 2] - 5) % 160))
                tegn_at[10][1] = 1;
        reu(STASH, tegn_at, 0xb00000ul + (u32)pass * 64, sizeof tegn_at);
        if (pass % tegn_head[2]) continue;
        {
            u16 f = frame_count();          /* skiftet er sket */
            while ((u16)(frame_count() - f) < 2) ;
        }
        {
            u8 b = (u8)((P8(0xDD00) & 3) == 0);
            __asm__ volatile("sei");
            port = P8(1);
            P8(1) = 0x35;
            reu_set(STASH, (const void *)bitmap_at[b], picture, 6400);
            reu_transfer();                 /* slaar ikke afbrydelser til (php/plp) */
            reu_set(STASH, (const void *)screen_at[b], picture + 6400, 800);
            reu_transfer();
            reu_set(STASH, (const void *)COLOUR, picture + 7200, 800);
            reu_transfer();
            P8(1) = port;
            __asm__ volatile("cli");
        }
        picture += 0x2000;
    }
    reu(STASH, "OK", 0x5b0008ul, 2);
    for (;;) ;                  /* her slutter VICE (run.sh) */
}

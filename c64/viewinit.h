/* Det, der kun skal bruges, naar en bane begynder: bob.s' tabeller og sigtekornets
   to billeder. Koeres af fx.c (som ligger i REU'en); i proeveudgaven uden den af
   view.c. */
extern u8 bob_shr[4][256], bob_shl[4][256], bob_keep[256], bob_rowlo[160], bob_rowhi[160];

/* ogsaa i view.c */
static const u16 shapes_at[2] = { 0x8800u, 0xC400u };

static void cursor_shapes(void)
{
    /* et kryds og en ramme; midten er punkt (11, 10) */
    static u8 shape[2][64];
    u8 i, j, k;
    for (i = 0; i < 64; ++i) shape[0][i] = shape[1][i] = 0;
#define DOT(n, x, y) (shape[n][(y) * 3 + (x) / 8] |= (u8)(0x80 >> ((x) & 7)))
    for (i = 3; i <= 9; ++i)
        for (j = 0; j < 2; ++j) {
            DOT(0, (u8)(11 + j), (u8)(10 - i));
            DOT(0, (u8)(11 + j), (u8)(10 + i));
            DOT(0, (u8)(11 - i), (u8)(10 + j));
            DOT(0, (u8)(12 + i), (u8)(10 + j));
        }
    for (i = 0; i < 4; ++i) {
        DOT(1, (u8)(4 + i), 2);
        DOT(1, (u8)(18 - i), 2);
        DOT(1, (u8)(4 + i), 18);
        DOT(1, (u8)(18 - i), 18);
        DOT(1, 4, (u8)(2 + i));
        DOT(1, 18, (u8)(2 + i));
        DOT(1, 4, (u8)(18 - i));
        DOT(1, 18, (u8)(18 - i));
    }
    DOT(1, 11, 10);
#undef DOT
    for (i = 0; i < 2; ++i)
        for (j = 0; j < 2; ++j) for (k = 0; k < 64; ++k) P8(shapes_at[i] + j * 64 + k) = shape[j][k];
}

static void tables(void)
{
    u16 b;
    u8 s, port;
    __asm__ volatile("sei");    /* tabellerne ligger i RAM under I/O */
    port = P8(0x01);
    P8(0x01) = 0x34;
    for (b = 0; b < 256; ++b) {
        u8 keep = 0, v = (u8)b;
        if (!(v & 0xc0)) keep |= 0xc0;
        if (!(v & 0x30)) keep |= 0x30;
        if (!(v & 0x0c)) keep |= 0x0c;
        if (!(v & 0x03)) keep |= 0x03;
        bob_keep[b] = keep;
        for (s = 0; s < 4; ++s) {
            bob_shr[s][b] = (u8)(v >> (s * 2));
            bob_shl[s][b] = s ? (u8)(v << (8 - s * 2)) : 0;
        }
    }
    for (s = 0; s < 160; ++s) {
        u16 at = (u16)(s >> 3) * 320 + (s & 7);
        bob_rowlo[s] = (u8)at;
        bob_rowhi[s] = (u8)(at >> 8);
    }
    P8(0x01) = port;
    __asm__ volatile("cli");
}


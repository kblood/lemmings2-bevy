/* Lille 6510 med REU og CIA2's timere: koerer en af proevernes .prg'er (ingen
 * KERNAL, ingen afbrydelser, ingen skaerm) mange gange hurtigere end VICE og
 * taeller cyklusser pr. adresse. Kun til profilering (test/profil.py); VICE er
 * stadig dommeren. Cyklusserne er 6502'ens med sidekryds og en pr. DMA-byte, men
 * uden skaermens tyverier (ca. 5 %).
 *
 *   emu PRG REU [profil [fra til]]   REU'en skrives tilbage; stopper ved for(;;)
 *
 * profil: tre tabeller a 65536 u64: cyklusser pr. adresse, kald pr. adresse og
 * cyklusser i hvert kald med alt, det kalder;
 * fra/til: kun trin (kald af core_pass, adressen i $EMU_PASS) i det interval.
 * $EMU_XREC = "xrec xrec_in tribe_ticks ticks_end" (hex): stop, hvis en figurs trin
 * roerer xrec, uden at den er hentet, eller skriver i den, naar den ikke gemmes. */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static uint8_t m[65536], io[4096], *reu;
static size_t reu_size;
static uint64_t cyc, cost[65536], calls[65536], deep[65536], since[256], start_a;
static uint16_t frame[256];
static uint8_t A, X, Y, S = 0xff, P = 0x24, r[11];
static uint16_t PC;

static unsigned xrec, xrec_in, ticks, ticks_end;
static int in_ticks;
static void guard(uint16_t a, int write)
{
    if (in_ticks && (uint16_t)(a - xrec) < 16 && (!m[xrec_in] || (write && m[xrec_in] != 1))) {
        fprintf(stderr, "xrec+%d %s fra %04x, men xrec_in er %d\n", a - xrec, write ? "skrives" : "laeses", PC, m[xrec_in]);
        exit(5);
    }
}

static int io_on(void) { return (m[1] & 4) && (m[1] & 3); }

static void dma(uint8_t cmd)
{
    uint16_t c = r[2] | r[3] << 8;
    uint32_t a = r[4] | r[5] << 8 | r[6] << 16;
    uint32_t n = r[7] | r[8] << 8;
    if (!n) n = 65536;
    cyc += n;
    for (uint32_t i = 0; i < n; i++) {
        size_t at = a % reu_size;
        uint8_t t = m[c];
        if ((cmd & 3) != 1) { uint8_t old = reu[at]; reu[at] = t; if ((cmd & 3) == 2) m[c] = old; }
        else m[c] = reu[at];
        if (!(r[10] & 0x80)) c++;
        if (!(r[10] & 0x40)) a++;
    }
    /* uden autoload staar registrene, hvor overfoerslen endte */
    if (!(cmd & 0x20)) {
        r[2] = c; r[3] = c >> 8; r[4] = a; r[5] = a >> 8; r[6] = a >> 16; r[7] = 1; r[8] = 0;
    }
}

static uint8_t rd(uint16_t a)
{
    if ((a & 0xf000) == 0xd000 && io_on()) {
        if (a >= 0xdf00 && a < 0xdf0b) return r[a & 15] | (a == 0xdf06 ? 0xf8 : 0);
        if ((a & 0xff00) == 0xdd00) {
            uint32_t t = ~(uint32_t)(cyc - start_a);
            switch (a & 15) {
            case 4: return t;
            case 5: return t >> 8;
            case 6: return t >> 16;
            case 7: return t >> 24;
            }
        }
        return io[a & 0xfff];
    }
    guard(a, 0);
    return m[a];
}

static uint8_t held;
static void wr(uint16_t a, uint8_t v)
{
    if ((a & 0xf000) == 0xd000 && io_on()) {
        if (a >= 0xdf00 && a < 0xdf0b) {
            r[a & 15] = v;
            if (a == 0xdf01) { if ((v & 0x90) == 0x90) dma(v); else if (v & 0x80) held = v; }
        }
        if (a == 0xdd0e) start_a = cyc;
        io[a & 0xfff] = v;
        return;
    }
    guard(a, 1);
    m[a] = v;
    if (a == 0xff00 && held) { dma(held); held = 0; }
}

#define NZ(v) (P = (P & 0x7d) | ((v) & 0x80) | ((v) ? 0 : 2))
static void cmp(uint8_t a, uint8_t b) { P = (P & ~1) | (a >= b); NZ((uint8_t)(a - b)); }
static void adc(uint8_t v)
{
    unsigned t = A + v + (P & 1);
    P = (P & ~0x41) | (t > 255) | ((~(A ^ v) & (A ^ t) & 0x80) ? 0x40 : 0);
    A = t;
    NZ(A);
}
static const uint8_t base[256] = {
7,6,0,0,0,3,5,0,3,2,2,0,0,4,6,0, 2,5,0,0,0,4,6,0,2,4,0,0,0,4,7,0,
6,6,0,0,3,3,5,0,4,2,2,0,4,4,6,0, 2,5,0,0,0,4,6,0,2,4,0,0,0,4,7,0,
6,6,0,0,0,3,5,0,3,2,2,0,3,4,6,0, 2,5,0,0,0,4,6,0,2,4,0,0,0,4,7,0,
6,6,0,0,0,3,5,0,4,2,2,0,5,4,6,0, 2,5,0,0,0,4,6,0,2,4,0,0,0,4,7,0,
0,6,0,0,3,3,3,0,2,0,2,0,4,4,4,0, 2,6,0,0,4,4,4,0,2,5,2,0,0,5,0,0,
2,6,2,0,3,3,3,0,2,2,2,0,4,4,4,0, 2,5,0,0,4,4,4,0,2,4,2,0,4,4,4,0,
2,6,0,0,3,3,5,0,2,2,2,0,4,4,6,0, 2,5,0,0,0,4,6,0,2,4,0,0,0,4,7,0,
2,6,0,0,3,3,5,0,2,2,2,0,4,4,6,0, 2,5,0,0,0,4,6,0,2,4,0,0,0,4,7,0};

static uint16_t w(uint16_t a) { return rd(a) | rd(a + 1) << 8; }
static uint16_t zw(uint8_t a) { return m[a] | m[(uint8_t)(a + 1)] << 8; }

int main(int n, char **v)
{
    FILE *f = fopen(v[1], "rb");
    uint8_t h[2];
    if (!f || fread(h, 1, 2, f) != 2) return 2;
    size_t got = fread(m + (h[0] | h[1] << 8), 1, 65536 - (h[0] | h[1] << 8), f);
    (void)got;
    fclose(f);
    f = fopen(v[2], "rb");
    if (!f) return 2;
    fseek(f, 0, SEEK_END);
    reu_size = ftell(f);
    rewind(f);
    reu = malloc(reu_size);
    if (fread(reu, 1, reu_size, f) != reu_size) return 2;
    fclose(f);
    m[0] = 0x2f; m[1] = 0x37;
    m[0xffd2] = 0x60;                    /* CHROUT: skift af tegnsaet ved start */
    PC = atoi((char *)m + 0x806);        /* SYS i BASIC-linjen */
    unsigned pass = 0, core_pass = getenv("EMU_PASS") ? strtoul(getenv("EMU_PASS"), 0, 16) : 0;
    unsigned from = n > 4 ? atoi(v[4]) : 0, to = n > 5 ? atoi(v[5]) : ~0u;
    uint64_t limit = getenv("EMU_LIMIT") ? strtoull(getenv("EMU_LIMIT"), 0, 10) : 20000000000ull;
    uint64_t trace_from = getenv("EMU_TRACE") ? strtoull(getenv("EMU_TRACE"), 0, 10) : ~0ull;
    int on = !core_pass;
    if (getenv("EMU_XREC") && sscanf(getenv("EMU_XREC"), "%x %x %x %x", &xrec, &xrec_in, &ticks, &ticks_end) != 4) return 2;
    while (cyc < limit) {
        uint16_t pc = PC, a = 0, t;
        uint8_t op = rd(PC++), d, zp = 0;
        uint64_t before = cyc;
        if (pc == core_pass && core_pass) { on = pass >= from && pass <= to; pass++; }
        if (pc == ticks && ticks) in_ticks = 1;
        else if (pc == ticks_end) in_ticks = 0;
        if (cyc >= trace_from) fprintf(stderr, "%04x %02x A%02x X%02x Y%02x S%02x P%02x\n", pc, op, A, X, Y, S, P);
        cyc += base[op];
        if (!base[op]) { fprintf(stderr, "ukendt opkode %02x paa %04x\n", op, pc); return 3; }
        int mode = op & 0x1f, cross = 0;
        /* adressen */
        if (op == 0x20 || op == 0x4c || op == 0x6c || (op & 0x1f) == 0x10 || op == 0 || op == 0x40 || op == 0x60 || (op & 0x0d) == 0x08) ;
        else switch (mode) {
        case 0x01: a = zw(rd(PC++) + X); break;
        case 0x11: t = zw(rd(PC++)); a = t + Y; cross = (t ^ a) >> 8; break;
        case 0x00: case 0x02: case 0x09: a = PC++; break;
        case 0x04: case 0x05: case 0x06: a = rd(PC++); zp = 1; break;
        case 0x14: case 0x15: a = (uint8_t)(rd(PC++) + X); zp = 1; break;
        case 0x16: a = (uint8_t)(rd(PC++) + (((op & 0xc0) == 0x80) ? Y : X)); zp = 1; break;
        case 0x0c: case 0x0d: case 0x0e: a = w(PC); PC += 2; break;
        case 0x19: t = w(PC); PC += 2; a = t + Y; cross = (t ^ a) >> 8; break;
        case 0x1c: case 0x1d: t = w(PC); PC += 2; a = t + X; cross = (t ^ a) >> 8; break;
        case 0x1e: t = w(PC); PC += 2; a = t + (op == 0xbe ? Y : X); cross = op == 0xbe && (t ^ a) >> 8; break;
        }
        (void)zp;
        if (cross && (op & 0xe0) != 0x80) cyc++;
#define PUSH(b) (m[0x100 + S--] = (b))
#define POP() (m[0x100 + ++S])
        switch (op) {
        case 0x00: fprintf(stderr, "BRK paa %04x\n", pc); return 3;
        case 0x10: case 0x30: case 0x50: case 0x70: case 0x90: case 0xb0: case 0xd0: case 0xf0: {
            static const uint8_t bit[4] = {0x80, 0x40, 1, 2};
            int8_t rel = rd(PC++);
            if (!!(P & bit[op >> 6]) == !!(op & 0x20)) {
                t = PC + rel;
                cyc += 1 + ((t ^ PC) >> 8 != 0);
                PC = t;
            }
            break;
        }
        case 0x20: t = w(PC); PC++; PUSH(PC >> 8); PUSH(PC); PC = t; frame[S] = t; since[S] = cyc; if (on) calls[t]++; break;
        case 0x4c: PC = w(PC); if (PC == pc) goto done; break;
        case 0x6c: t = w(PC); PC = rd(t) | rd((t & 0xff00) | (uint8_t)(t + 1)) << 8; if (on) calls[PC]++; break;
        case 0x60:
            if (frame[S] && on) deep[frame[S]] += cyc - since[S];
            frame[S] = 0;
            PC = POP(); PC |= POP() << 8; PC++; break;
        case 0x40: P = POP(); PC = POP(); PC |= POP() << 8; break;
        case 0x08: PUSH(P | 0x30); break;
        case 0x28: P = (POP() & 0xef) | 0x20; break;
        case 0x48: PUSH(A); break;
        case 0x68: A = POP(); NZ(A); break;
        case 0x18: P &= ~1; break;
        case 0x38: P |= 1; break;
        case 0x58: P &= ~4; break;
        case 0x78: P |= 4; break;
        case 0xb8: P &= ~0x40; break;
        case 0xd8: P &= ~8; break;
        case 0xf8: fprintf(stderr, "SED\n"); return 3;
        case 0xea: break;
        case 0xaa: X = A; NZ(X); break;
        case 0x8a: A = X; NZ(A); break;
        case 0xa8: Y = A; NZ(Y); break;
        case 0x98: A = Y; NZ(A); break;
        case 0xba: X = S; NZ(X); break;
        case 0x9a: S = X; break;
        case 0xe8: X++; NZ(X); break;
        case 0xca: X--; NZ(X); break;
        case 0xc8: Y++; NZ(Y); break;
        case 0x88: Y--; NZ(Y); break;
        case 0x0a: P = (P & ~1) | A >> 7; A <<= 1; NZ(A); break;
        case 0x4a: P = (P & ~1) | (A & 1); A >>= 1; NZ(A); break;
        case 0x2a: d = P & 1; P = (P & ~1) | A >> 7; A = A << 1 | d; NZ(A); break;
        case 0x6a: d = P & 1; P = (P & ~1) | (A & 1); A = A >> 1 | d << 7; NZ(A); break;
        case 0xa0: case 0xa4: case 0xac: case 0xb4: case 0xbc: Y = rd(a); NZ(Y); break;
        case 0xa2: case 0xa6: case 0xae: case 0xb6: case 0xbe: X = rd(a); NZ(X); break;
        case 0x84: case 0x8c: case 0x94: wr(a, Y); break;
        case 0x86: case 0x8e: case 0x96: wr(a, X); break;
        case 0xc0: case 0xc4: case 0xcc: cmp(Y, rd(a)); break;
        case 0xe0: case 0xe4: case 0xec: cmp(X, rd(a)); break;
        case 0x24: case 0x2c: d = rd(a); P = (P & 0x3d) | (d & 0xc0) | ((d & A) ? 0 : 2); break;
        default:
            if ((op & 3) == 1) {
                switch (op >> 5) {
                case 0: A |= rd(a); NZ(A); break;
                case 1: A &= rd(a); NZ(A); break;
                case 2: A ^= rd(a); NZ(A); break;
                case 3: adc(rd(a)); break;
                case 4: wr(a, A); break;
                case 5: A = rd(a); NZ(A); break;
                case 6: cmp(A, rd(a)); break;
                case 7: adc(~rd(a)); break;
                }
            } else {
                d = rd(a);
                uint8_t c = P & 1;
                switch (op >> 5) {
                case 0: P = (P & ~1) | d >> 7; d <<= 1; break;
                case 1: P = (P & ~1) | d >> 7; d = d << 1 | c; break;
                case 2: P = (P & ~1) | (d & 1); d >>= 1; break;
                case 3: P = (P & ~1) | (d & 1); d = d >> 1 | c << 7; break;
                case 6: d--; break;
                case 7: d++; break;
                }
                /* som 6502'en: skriver to gange (reu_cmd rettes ikke saadan) */
                wr(a, d);
                NZ(d);
            }
        }
        if (on) cost[pc] += cyc - before;
    }
    fprintf(stderr, "naaede ikke enden\n");
    return 4;
done:
    f = fopen(v[2], "wb");
    fwrite(reu, 1, reu_size, f);
    fclose(f);
    if (n > 3) {
        f = fopen(v[3], "wb");
        fwrite(cost, 8, 65536, f);
        fwrite(calls, 8, 65536, f);
        fwrite(deep, 8, 65536, f);
        fclose(f);
    }
    return 0;
}

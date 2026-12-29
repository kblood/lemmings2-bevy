#include "uci.h"

#define UCI_CTRL (*(volatile unsigned char *)0xDF1C) /* skriv: styring, laes: status */
#define UCI_CMD  (*(volatile unsigned char *)0xDF1D) /* skriv: kommando, laes: ID */
#define UCI_DATA (*(volatile unsigned char *)0xDF1E)
#define UCI_STAT (*(volatile unsigned char *)0xDF1F)

#define PUSH 0x01
#define ACCEPT 0x02
#define ABORT 0x04
#define CLR_ERR 0x08
#define STATE 0x30
#define BUSY 0x10
#define MORE 0x30
#define TIMEOUT 255
#define DOS 0x01 /* Ultimate-DOS target */

unsigned char uci_present(void) { return UCI_CMD == 0xC9; }

/* venter til (status & mask) != value; 0 ved timeout (ca. et minut ved 1 MHz) */
static unsigned char wait_not(unsigned char mask, unsigned char value)
{
    unsigned long n = 3000000ul;
    while ((UCI_CTRL & mask) == value)
        if (!--n) return 0;
    return 1;
}

static unsigned char wait_idle(void)
{
    unsigned long n = 200000ul;
    while (UCI_CTRL & (STATE | 0x01))
        if (!--n) return 0;
    return 1;
}

static unsigned char first_status; /* statussens foerste byte, raat */

static unsigned char transfer(const unsigned char *head, unsigned char hlen, const char *name,
                              unsigned char *reply, unsigned char max)
{
    unsigned char s0 = 0, s1 = 0, ns = 0, got = 0, state, c;
    if (max) reply[0] = 0;
    if (!wait_idle()) {
        UCI_CTRL = ABORT;
        if (!wait_idle()) return TIMEOUT;
    }
    UCI_CTRL = CLR_ERR;
    while (hlen--) UCI_CMD = *head++;
    if (name)
        while (*name) UCI_CMD = (unsigned char)*name++;
    UCI_CTRL = PUSH;
    for (;;) {
        if (!wait_not(STATE, BUSY)) { UCI_CTRL = ABORT; return TIMEOUT; }
        state = UCI_CTRL & STATE;
        while (UCI_CTRL & 0x80) {
            c = UCI_DATA;
            if (max && got < max - 1) { reply[got++] = c; reply[got] = 0; }
        }
        while (UCI_CTRL & 0x40) {
            c = UCI_STAT;
            if (ns == 0) s0 = c;
            else if (ns == 1) s1 = c;
            if (ns < 2) ns++;
        }
        if (!state) break;
        UCI_CTRL = ACCEPT;
        if (!wait_not(ACCEPT, ACCEPT)) return TIMEOUT;
        if (state != MORE) break;
    }
    first_status = ns ? s0 : 0xFE;
    if (ns < 2) return 0; /* ingen statustekst */
    return (unsigned char)((s0 - '0') * 10 + (s1 - '0'));
}

unsigned char uci_command(const unsigned char *cmd, unsigned char len,
                          unsigned char *reply, unsigned char max)
{
    return transfer(cmd, len, 0, reply, max);
}

unsigned char uci_raw(const unsigned char *cmd, unsigned char len, const char *name)
{
    if (transfer(cmd, len, name, 0, 0) == TIMEOUT) return TIMEOUT;
    return first_status;
}

unsigned char uci_open(const char *path)
{
    static const unsigned char head[3] = { DOS, 0x02, 0x01 };
    return transfer(head, 3, path, 0, 0);
}

static void put32(unsigned char *p, unsigned long v)
{
    p[0] = (unsigned char)v;
    p[1] = (unsigned char)(v >> 8);
    p[2] = (unsigned char)(v >> 16);
    p[3] = (unsigned char)(v >> 24);
}

unsigned char uci_seek(unsigned long pos)
{
    unsigned char cmd[6] = { DOS, 0x06 };
    put32(cmd + 2, pos);
    return transfer(cmd, 6, 0, 0, 0);
}

/* $21 LOAD_REU og $22 SAVE_REU */
static unsigned char reu_file(unsigned char op, unsigned long reu_addr, unsigned long len)
{
    unsigned char cmd[10] = { DOS };
    cmd[1] = op;
    put32(cmd + 2, reu_addr);
    put32(cmd + 6, len);
    return transfer(cmd, 10, 0, 0, 0);
}

unsigned char uci_load_reu(unsigned long reu_addr, unsigned long len)
{
    return reu_file(0x21, reu_addr, len);
}

unsigned char uci_save_reu(unsigned long reu_addr, unsigned long len)
{
    return reu_file(0x22, reu_addr, len);
}

unsigned char uci_create(const char *path)
{
    /* skriv | opret altid. Med "opret ny" ($04) oveni fejler den paa en fil,
       der findes. */
    static const unsigned char head[3] = { DOS, 0x02, 0x0A };
    return transfer(head, 3, path, 0, 0);
}

void uci_close(void)
{
    static const unsigned char cmd[2] = { DOS, 0x03 };
    transfer(cmd, 2, 0, 0, 0);
}

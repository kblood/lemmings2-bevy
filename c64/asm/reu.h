/* C-tilgang til reu.s. Skriv parametrene og kald reu_transfer(); kommando
 * 0x90 = STASH (C64->REU), 0x91 = FETCH (REU->C64). reu_c64, reu_addr og reu_len
 * er REU'ens egne registre (se reu.s): I/O skal vaere koblet ind. */
#ifndef L2REU_H
#define L2REU_H
extern unsigned char reu_cmd;
extern volatile unsigned short reu_c64;
extern volatile unsigned char reu_addr[3];
extern volatile unsigned short reu_len;
void reu_transfer(void);
void reu_transfer_ram(void);    /* C64-adressen er RAM under I/O ($D000-$DFFF) */
#endif

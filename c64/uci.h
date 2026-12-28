/* Ultimate Command Interface: henter filer fra SD/USB direkte ind i REU'en.
   Protokol: 1541u-documentation, "Core UCI Architecture" og "Ultimate DOS Target". */
#ifndef L2UCI_H
#define L2UCI_H

/* 1 hvis Command Interface er slaaet til (ID-registeret laeser $C9). */
unsigned char uci_present(void);
/* Sender en kommando. Returnerer statuskoden ("00,OK" = 0), 255 ved timeout.
   Svardata laegges i reply (hoejst max byte, nul-afsluttet). */
unsigned char uci_command(const unsigned char *cmd, unsigned char len,
                          unsigned char *reply, unsigned char max);
unsigned char uci_open(const char *path); /* kun laesning */
unsigned char uci_seek(unsigned long pos);
unsigned char uci_load_reu(unsigned long reu_addr, unsigned long len);
/* Opretter filen (eller overskriver den) og aabner den til skrivning. */
unsigned char uci_create(const char *path);
unsigned char uci_save_reu(unsigned long reu_addr, unsigned long len);
void uci_close(void);

#endif

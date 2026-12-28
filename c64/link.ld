/* Hukommelsen:  $0801-$87FF program, data og stak (vokser ned)
                 $8800 sigtekornet/haanden, $8C00 skaerm A, $A000 bitmap A (bank 2)
                 $9000 bob.s' tabeller, $9B00 fremgangen, $9E00 kopibuffer (VIC'en ser tegnsaettet dér)
                 $C500-$C7FF stammekortets buffere (front.c)
                 $C000 skaerm B, $C400 sigtekornet/haanden, $E000 bitmap B (bank 3)
                 $C800 musikkens ring (irq.s), $CC00 lemmingbilledernes tabel (view.c) */
__basic_zp_start = 0x0002;
__basic_zp_end = 0x0090;

MEMORY {
    ram (rw) : ORIGIN = 0x0801, LENGTH = 0x8800 - 0x0801
    high (rw) : ORIGIN = 0x9000, LENGTH = 0xB00
}

/* Lemmingtegningens tabeller (asm/bob.s, 2,7 KB) ligger i fri RAM, saa programmet faar
   plads; tables() i view.c fylder dem ved hver banestart. */
SECTIONS {
    .highbss (NOLOAD) : { *bob.o(.bss.bob) } > high
}
ASSERT(SIZEOF(.highbss) > 0, "bob-tabellerne skal ligge i $9000-$9AFF");

INCLUDE commodore.ld

INPUT(unmap-basic.o)

__stack = 0x8800;
/* Astra-runde 55 §2: stakgrænsen eksplicit fastlagt; assertion fanger
   senere layout-arbejde der skyder stakken op over grænsen. */
ASSERT(__stack <= 0x8800, "stakken skal holde sig under skaerm A ($8800)");

OUTPUT_FORMAT {
    SHORT(ORIGIN(ram))
    TRIM(ram)
}

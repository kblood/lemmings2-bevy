/* Hukommelsen:  $0801-$7FFF program, data og stak (vokser ned)
                 $8800 sigtekornet, $8C00 skaerm A, $A000 bitmap A (bank 2)
                 $C000 skaerm B, $C400 sigtekornet, $E000 bitmap B (bank 3) */
__basic_zp_start = 0x0002;
__basic_zp_end = 0x0090;

MEMORY {
    ram (rw) : ORIGIN = 0x0801, LENGTH = 0x7FFF - 0x0801
}

INCLUDE commodore.ld

INPUT(unmap-basic.o)

__stack = 0x7FFF;
/* Astra-runde 55 §2: stakgrænsen eksplicit fastlagt; assertion fanger
   senere layout-arbejde der skyder stakken op over grænsen. */
ASSERT(__stack <= 0x7FFF, "stakken skal holde sig under skaerm A ($8800)");

OUTPUT_FORMAT {
    SHORT(ORIGIN(ram))
    TRIM(ram)
}

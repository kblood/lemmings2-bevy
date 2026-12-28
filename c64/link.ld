/* Hukommelsen:  $0801-$87FF program, data og stak (vokser ned)
                 $8800 sigtekornet, $8C00 skaerm A
                 $9000-$9FFF stammens overlay (1. del), $A000 bitmap A (bank 2)
                 $C000 skaerm B, $C400 sigtekornet, $C480-$CFFF overlayets 2. del,
                 $E000 bitmap B (bank 3)
   Overlayene deler adresser og ligger ikke i prg'en: ovl.sh skriver deres
   del af linker-scriptet (build/ovl/ovl.ld, gives foer dette), og ovl.py
   tager dem ud af .elf-filen. */
__basic_zp_start = 0x0002;
__basic_zp_end = 0x0090;

MEMORY {
    ram (rw) : ORIGIN = 0x0801, LENGTH = 0x87FF - 0x0801
}

INCLUDE commodore.ld

INPUT(unmap-basic.o)

__stack = 0x87FF;
/* Astra-runde 55 §2: stakgrænsen eksplicit fastlagt; assertion fanger
   senere layout-arbejde der skyder stakken op over grænsen. */
ASSERT(__stack <= 0x87FF, "stakken skal holde sig under sigtekornet ($8800)");

OUTPUT_FORMAT {
    SHORT(ORIGIN(ram))
    TRIM(ram)
}

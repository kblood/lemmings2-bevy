/* Hukommelsen:  $0801-$8BBF program, data og stak (vokser ned)
                 $8BC0 sigtekornets sprite, $8C00 skærm B, $9000-$9FFF fri, $A000 bitmap B
                 $C000 de forskudte figurer, $CBC0 sprite, $CC00 skærm A, $E000 bitmap A  */
__basic_zp_start = 0x0002;
__basic_zp_end = 0x0090;

MEMORY {
    ram (rw) : ORIGIN = 0x0801, LENGTH = 0x8BC0 - 0x0801
}

INCLUDE commodore.ld

INPUT(unmap-basic.o)

__stack = 0x7BFF;
/* Astra-runde 55 §2: stakgrænsen eksplicit fastlagt; assertion fanger
   senere layout-arbejde der skyder stakken op over grænsen. */
ASSERT(__stack <= 0x7BFF, "stack top exceeds 0x7BFF");

OUTPUT_FORMAT {
    SHORT(ORIGIN(ram))
    TRIM(ram)
}

/* Sidst i hvert overlay (ovl.sh): listerne slutter. */
.section ".ovl.states", "a", @progbits
    .byte 0xff
.section ".ovl.init", "a", @progbits
    .word 0
.section ".ovl.tick", "a", @progbits
    .word 0
.section ".ovl.input", "a", @progbits
    .word 0

/* Foerst i hvert overlay (ovl.sh): hovedet, som kernen laeser paa $9000, og
 * starten paa de fire lister, som stammens filer laegger poster i. */
.section ".ovl.head", "a", @progbits
    .word ovl_states, ovl_init, ovl_tick, ovl_objects
.section ".ovl.states", "a", @progbits
ovl_states:      /* .byte tilstand; .word trin, indgang (0 = behold) */
.section ".ovl.init", "a", @progbits
ovl_init:        /* .word rutine: ved banestart */
.section ".ovl.tick", "a", @progbits
ovl_tick:        /* .word rutine: efter lemmingerne i hvert trin, foer stempler */
.section ".ovl.objects", "a", @progbits
ovl_objects:     /* forbeholdt faelder og objekter (se STAMMER.md) */

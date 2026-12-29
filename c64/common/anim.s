/* Objekterne paa skaermen: koden er asm/anim.s, som ligger i programmet, for alle
 * baner bruger den. Her er kun kaldene ved banestart og i hvert trin. */
.section ".ovl.init", "a", @progbits
    .word anim_init
.section ".ovl.tick", "a", @progbits
    .word anim_tick

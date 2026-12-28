/* Hukommelsen under spillet (planen staar i STAMMER.md, afsnittet "RAM"):
     $033C-$03FB  kernens celletabel          (.bss.tape)
     $0400-$07FF  billedtabel, kernens raekker (.bss.screen0; KERNAL-skaermen bruges ikke)
     $0801-KERN-1 program, data, bss og stak (vokser ned fra KERN)
     KERN-$87FF   kernen under spillet, menuerne udenfor (.kern / .frontov)
     $8000-$87FF  under spillet: stammens overlay, 3. del
     $8800-$887F  sigtekornet/haanden
     $8880-$8BFF  fremgangen og kernetabeller  (.bss.gap)
     $8C00-$8FFF  skaerm A
     $9000-$9FFF  stammens overlay, 1. del
     $A000-$BF3F  bitmap A
     $C000-$C47F  skaerm B og sigtekornet
     $C480-$CFFF  stammens overlay, 2. del
     $D000-$DFFF  RAM under I/O: bob.s' tabeller og musikkens ring (.bss.bobtab, .bss.mring)
     $E000-$FF3F  bitmap B
   Uden for spillet deles overlayets plads med menuerne ($C500-$C7FF, front.c) og
   banekopien ($9E00, main.c); overlayet hentes foerst bagefter, ved banestart.
   Overlayene ligger ikke i prg'en: ovl.sh skriver deres del af linker-scriptet
   (build/ovl/ovl.ld, gives foer dette), og ovl.py tager dem ud af .elf-filen. */
/* Kernen (asm/core, walk, terrain, tribe, bob) og menuerne (front.c) koerer
   aldrig samtidig. De deler omraadet fra KERN til $8800; swap.s gemmer begge i
   REU'en ved start og skifter mellem dem. prg'en har kernen paa plads og
   menuerne lige efter (kopieres vaek, foer bss nulstilles). */
KERN = 0x5C00;

__basic_zp_start = 0x0002;
__basic_zp_end = 0x0090;

MEMORY {
    /* ram skal staa foerst: commodore.ld's .basic_header har ingen region og faar den
       foerste, der passer */
    ram     (rw) : ORIGIN = 0x0801, LENGTH = KERN - 0x0801
    tape    (rw) : ORIGIN = 0x033C, LENGTH = 0x00C0
    screen0 (rw) : ORIGIN = 0x0400, LENGTH = 0x0400
    kern    (rw) : ORIGIN = KERN, LENGTH = 0x8800 - KERN
    image   (r)  : ORIGIN = KERN, LENGTH = 0x5000   /* det, prg'en har fra KERN */
    gap     (rw) : ORIGIN = 0x8880, LENGTH = 0x0380
    underio (rw) : ORIGIN = 0xD000, LENGTH = 0x1000
}

/* Store tabeller uden for programmet. De nulstilles ikke ved start: hver af dem
   fyldes, foer den laeses. Under I/O kan kun laeses og skrives med $01 = $34. */
SECTIONS {
    .tape (NOLOAD) : { *(.bss.tape) } > tape
    .screen0 (NOLOAD) : { *(.bss.screen0) } > screen0
    .gap (NOLOAD) : { *(.bss.gap) } > gap
    .underio (NOLOAD) : { *(.bss.bobtab) *(.bss.mring) } > underio
}

/* Foer commodore.ld, saa disse filer ikke havner i .text og .rodata. front_total
   koeres ved banestart, mens kernen ligger der: build.sh kalder dens sektion
   LOWCODE, saa den bliver i programmet. */
SECTIONS {
    OVERLAY KERN : NOCROSSREFS AT(KERN) {
        .kern { *(.text.kern .rodata.res_states .rodata.tribe) }
        .frontov { *front.o(.text .text.* .rodata .rodata.*) }
    } > kern
}
__kern_size = SIZEOF(.kern);
__front_load = LOADADDR(.frontov);
__front_size = SIZEOF(.frontov);

INCLUDE commodore.ld

INPUT(unmap-basic.o)

__stack = KERN;
/* Astra-runde 55 §2: stakgrænsen eksplicit fastlagt; assertion fanger
   senere layout-arbejde der skyder stakken op over grænsen. */
ASSERT(ADDR(.basic_header) == 0x0801, "prg'en skal begynde med BASIC-linjen paa $0801");
ASSERT(__stack <= KERN, "stakken skal holde sig under kernen og menuerne");
ASSERT(ADDR(.noinit) + SIZEOF(.noinit) <= __stack - 0x100, "der skal vaere mindst 256 byte til stakken");

/* Regionerne ovenfor fejler selv, naar de bliver fulde. Overlayenes assertions
   staar i ovl.ld (ovl.sh), for testprogrammerne linker uden overlays. */

OUTPUT_FORMAT {
    SHORT(ORIGIN(ram))
    FULL(ram)
    TRIM(image)
}

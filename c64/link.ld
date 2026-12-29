/* Hukommelsen under spillet (planen staar i STAMMER.md, afsnittet "RAM"):
     $033C-$03FB  kernens celletabel          (.bss.tape)
     $0400-$07FF  billedtabel, kernens raekker (.bss.screen0; KERNAL-skaermen bruges ikke)
     $0801-KERN-1 program, data, bss og stak (vokser ned fra KERN)
     KERN-$87FF   kernen under spillet, menuerne udenfor (.kern / .frontov)
     $7C00-$87FF  under spillet: banens overlay, 3. del
     $8800-$887F  sigtekornet/haanden
     $8880-$8BFF  fremgangen og kernetabeller  (.bss.gap)
     $8C00-$8FFF  skaerm A
     $9000-$9FFF  banens overlay, 1. del
     $A000-$BF3F  bitmap A
     $C000-$C47F  skaerm B og sigtekornet
     $C480-$CFFF  banens overlay, 2. del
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
KERN = 0x5800;

__basic_zp_start = 0x0002;
__basic_zp_end = 0x0090;

MEMORY {
    /* ram skal staa foerst: commodore.ld's .basic_header har ingen region og faar den
       foerste, der passer */
    ram     (rw) : ORIGIN = 0x0801, LENGTH = KERN - 0x0801
    tape    (rw) : ORIGIN = 0x033C, LENGTH = 0x00C0
    screen0 (rw) : ORIGIN = 0x0400, LENGTH = 0x0400
    kern    (rw) : ORIGIN = KERN, LENGTH = 0x8800 - KERN
    load1   (rx) : ORIGIN = 0x9000, LENGTH = 0x1000   /* indlaeseren */
    load2   (rx) : ORIGIN = 0xC800, LENGTH = 0x0800
    image   (r)  : ORIGIN = KERN, LENGTH = 0x7800   /* det, prg'en har fra KERN */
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
/* Effekterne (fx.c) deler ogsaa adresser med kernen, men maa kalde bob_draw, som
   ligger sidst i den og derfor ikke maa overskrives: egen OVERLAY uden NOCROSSREFS. */
SECTIONS {
    OVERLAY KERN : AT(LOADADDR(.frontov) + SIZEOF(.frontov)) {
        /* effekterne (fx.c): det, der huskes, foerst, saa det kan gemmes for sig */
        .fxov {
            KEEP(*fx.o(.fxstate))
            __fx_state_end = .;
            *fx.o(.text .text.* .rodata .rodata.* .data .data.* .bss .bss.* .noinit .noinit.*)
            BYTE(0)
        }
    } > kern
}
ASSERT(__fx_state_end == ADDR(.fxov) || ADDR(.fxov) + SIZEOF(.fxov) <= bob_draw || !DEFINED(bob_draw), "effekterne (fx.c) naar ind i bob_draw");
/* Indlaeseren koerer kun uden for banetrinene; swap.s gemmer den i REU'en ved
   start og henter den, foer den bruges. I prg'en ligger 1. del lige under KERN, hvor
   bss og stakken er bagefter, og 2. del efter effekterne. */
SECTIONS {
    .loadov 0x9000 : AT(KERN - SIZEOF(.loadov)) {
        *load.o(.text .text.load* .text.data_init .text.find .text.pak* .text.borrow .text.give_back
                .text.fetch .text.hex .text.front_need .text.dma .text.slow .rodata .rodata.*)
    } > load1
    .highov 0xC800 : AT(LOADADDR(.fxov) + SIZEOF(.fxov)) {
        *load.o(.text.*) *unpack.o(.text.*) *kio.o(.text.*)
    } > load2
}
/* uden for image falder stykkerne tavst ud af prg'en */
ASSERT(LOADADDR(.highov) + SIZEOF(.highov) <= 0xD000, "prg'en naar op i I/O");
ASSERT(LOADADDR(.loadov) >= ADDR(.data) + SIZEOF(.data), "prg'en er fuld: indlaeserens 1. del naar ned i programmets data");
__load_load = LOADADDR(.loadov);
__load_size = SIZEOF(.loadov);
__high_load = LOADADDR(.highov);
__high_size = SIZEOF(.highov);
ASSERT(SIZEOF(.loadov) <= 0x1000, "indlaeserens 1. del er for stor");
ASSERT(SIZEOF(.highov) <= 0x800, "indlaeserens 2. del er for stor");

__kern_size = SIZEOF(.kern);
__front_load = LOADADDR(.frontov);
__front_size = SIZEOF(.frontov);
__fx_load = LOADADDR(.fxov);
__fx_size = SIZEOF(.fxov);
__fx_state = __fx_state_end - ADDR(.fxov) + 1;

INCLUDE commodore.ld

INPUT(unmap-basic.o)

__stack = KERN;
/* Astra-runde 55 §2: stakgrænsen eksplicit fastlagt; assertion fanger
   senere layout-arbejde der skyder stakken op over grænsen. */
ASSERT(ADDR(.basic_header) == 0x0801, "prg'en skal begynde med BASIC-linjen paa $0801");
ASSERT(__stack <= KERN, "stakken skal holde sig under kernen og menuerne");
/* script-udgaven (proevevaerktoej, joystick fra en tabel) har sin egen, lavere graense (build.sh) */
ASSERT(ADDR(.noinit) + SIZEOF(.noinit) <= __stack - (DEFINED(__stack_min) ? __stack_min : 0x100), "der skal vaere mindst 256 byte til stakken");

/* Regionerne ovenfor fejler selv, naar de bliver fulde. Overlayenes assertions
   staar i ovl.ld (ovl.sh), for testprogrammerne linker uden overlays. */

OUTPUT_FORMAT {
    SHORT(ORIGIN(ram))
    FULL(ram)
    TRIM(image)
}

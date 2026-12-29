/* Hukommelsen under spillet (planen staar i STAMMER.md, afsnittet "RAM"):
     $033C-$03FB  kernens celletabel          (.bss.tape)
     $0400-$07FF  kernens raekker og rutiner   (.bss.screen0; kortets buffere i menuerne)
     $0801-KERN-1 program, data, bss og stak (vokser ned fra KERN)
     KERN-$87FF   kernen under spillet, menuerne udenfor (.kern / .frontov)
     $7800-$87FF  under spillet: banens overlay, 3. del
     $8800-$887F  sigtekornet/haanden
     $8880-$8BFF  fremgangen og kernetabeller  (.bss.gap)
     $8C00-$8FFF  skaerm A
     $9000-$9FFF  banens overlay, 1. del
     $A000-$BF3F  bitmap A; startstykket ved program- og banestart (.startov)
     $C000-$C47F  skaerm B og sigtekornet
     $C480-$CFFF  banens overlay, 2. del
     $D000-$DFFF  RAM under I/O: bob.s' tabeller og musikkens ring (.bss.bobtab, .bss.mring)
     $E000-$FF3F  bitmap B
   Uden for spillet ligger indlaeseren (load.c, uci.c) i overlayets 1. og 2. del;
   overlayet hentes foerst bagefter, ved banestart. Er et omraade fuldt, saa se
   STAMMER.md, "RAM": meget kan ligge i et stykke, der kun er der, naar det bruges.
   Overlayene ligger ikke i prg'en: ovl.sh skriver deres del af linker-scriptet
   (build/ovl/ovl.ld, gives foer dette), og ovl.py tager dem ud af .elf-filen. */
/* Kernen (asm/core, walk, terrain, tribe, flight) og menuerne (front.c) koerer
   aldrig samtidig. De deler omraadet fra KERN til $8800; swap.S gemmer begge i
   REU'en ved start og skifter mellem dem. De
   ligger pakket efter programmet i prg'en (prg.py) og pakkes ud i REU'en, foer bss nulstilles. */
KERN = 0x5000;
OVL3 = 0x7800;                  /* som i ovl.py og asm/tribe.inc */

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
    load2   (rx) : ORIGIN = 0xC480, LENGTH = 0x0B80
    start   (rw) : ORIGIN = 0xA000, LENGTH = 0x1900   /* startstykket: bitmap A over panelet */
    msg     (rw) : ORIGIN = 0xE000, LENGTH = 0x1000   /* beskeden, naar noget er galt: bitmap B */
    image   (r)  : ORIGIN = KERN, LENGTH = 0xD000 - KERN   /* proeverne har kernen her i prg'en */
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
        /* menuerne med deres variable; swap_kernel gemmer dem, saa de overlever spillet */
        .frontov {
            *front.o(.text .text.* .rodata .rodata.*) *menu.o(.text .text.* .rodata .rodata.*)
            *front.o(.data .data.* .bss .bss.* .noinit .noinit.*)
            *menu.o(.data .data.* .bss .bss.* .noinit .noinit.*)
        }
        /* effekterne (fx.c), mens de tegnes: det, der huskes, foerst, saa det kan gemmes
           for sig. bob_draw, som de kalder, ligger derfor i programmet */
        .fxov {
            KEEP(*fx.o(.fxstate))
            __fx_state_end = .;
            *fx.o(.text .text.* .rodata .rodata.* .data .data.* .bss .bss.* .noinit .noinit.*)
            BYTE(0)
        }
    } > kern
}
ASSERT(SIZEOF(.kern) <= OVL3 - KERN && SIZEOF(.fxov) <= OVL3 - KERN, "kernen eller effekterne (fx.c) naar ind i overlayets 3. del");

/* Startstykket: programstart og banestart (start.c, intro/load.c og de dele af kernen
   og irq.s, der kun koerer da). Det ligger i bitmap A, over panelet, mens skaermen er
   sort. Proeverne har ingen swap.S: der ligger det paa plads i prg'en. */
SECTIONS {
    .startov 0xA000 : AT(DEFINED(swap_front) ? 0x20000 : 0xA000) {
        *(.text.start.* .rodata.start.*)
        *start.o(.text .text.* .rodata .rodata.* .data .data.* .bss .bss.* .noinit .noinit.*)
        *start_intro.o(.text .text.* .rodata .rodata.* .data .data.* .bss .bss.* .noinit .noinit.*)
    } > start
}
/* Indlaeseren koerer kun uden for banetrinene; swap.S gemmer den i REU'en ved
   start og henter den, foer den bruges. */
SECTIONS {
    .loadov 0x9000 : AT(0x30000) {
        *load.o(.text .text.load* .text.pak* .text.borrow .text.give_back
                .text.fetch .text.hex .text.pressed .text.read_save .text.write_save .text.dma .text.slow .rodata .rodata.* .noinit .noinit.*)
    } > load1
    .highov 0xC480 : AT(0x40000) {
        *load.o(.text.*) *unpack.o(.text.*) *kio.o(.text.*) *uci.o(.text .text.* .rodata .rodata.* .noinit .noinit.*)
    } > load2
    /* besked.c med sine variable; koeres med $01 = $35 */
    .msgov 0xE000 : AT(0x50000) {
        *besked.o(.text .text.* .rodata .rodata.* .data .data.* .bss .bss.* .noinit .noinit.*)
    } > msg
}
__start_size = SIZEOF(.startov);
__load_size = SIZEOF(.loadov);
__msg_size = SIZEOF(.msgov);
__high_at = ADDR(.highov);
__high_size = SIZEOF(.highov);

/* stykkernes pladser i REU-bank $5E (swap.S, prg.py) */
REU_KERN = 0x0000;
REU_START = 0x3000;             /* efter kernen: hoejst 8 KB */
REU_FX = 0x5000;                /* hoejst 10 KB */
REU_FRONT = 0x8000;
REU_LOAD = 0xC000;
REU_HIGH = 0xD000;
REU_MSG = 0xE000;               /* hoejst 8 KB */

__kern_size = SIZEOF(.kern);
__front_size = SIZEOF(.frontov);
__fx_size = SIZEOF(.fxov);
__fx_state = __fx_state_end - ADDR(.fxov) + 1;

INCLUDE commodore.ld

/* efter commodore.ld: ellers regnes .basic_header og .text herfra */
SECTIONS {
    /* koerer een gang, foer bss nulstilles: ligger efter .data, og derefter kommer de pakkede
       stykker. bss og stakken er samme sted bagefter. */
    .once (ADDR(.data) + SIZEOF(.data)) : AT(ADDR(.data) + SIZEOF(.data)) { KEEP(*(BOOT)) }
}

__packed = ADDR(.once) + SIZEOF(.once);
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

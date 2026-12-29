/* Hukommelsen under spillet (planen staar i STAMMER.md, afsnittet "RAM"):
     $033C-$03FB  kernens celletabel          (.bss.tape)
     $0400-$07FF  kernens raekker og rutiner   (.bss.screen0; kortets buffere i menuerne)
     $0801-KERN-1 program, data, bss og stak (vokser ned fra bob_run = KERN - 256)
     KERN-$87FF   kernen under spillet, menuerne udenfor (.kern / .frontov)
     $7800-$87FF  under spillet: banens overlay, 3. del
     $8800-$887F  sigtekornet/haanden
     $8880-$8BFF  fremgangen og kernetabeller  (.bss.gap)
     $8C00-$8FFF  skaerm A
     $9000-$9FFF  banens overlay, 1. del
     $A000-$BF3F  bitmap A; startstykket ved program- og banestart (.startov)
     $BF40-$BFBF  rammens sprites, bank 2 (view.h: frame_shape)
     $BFC0-$BFFF  bob.s' billede               (.bss.bobuf)
     $C000-$C47F  skaerm B og sigtekornet
     $C480-$CFFF  banens overlay, 2. del
     $D000-$DF7F  RAM under I/O: musikkens ring (.bss.mring)
     $DF80-$DFFF  rammens sprites, bank 3
     $E000-$FF3F  bitmap B
     $FF40-$FFF9  anim.s' variable, mens der tegnes (.bss.highbuf; $01 = $35)
   Uden for spillet ligger indlaeseren (load.c, uci.c) i overlayets 1. og 2. del;
   overlayet hentes foerst bagefter, ved banestart. Er et omraade fuldt, saa se
   STAMMER.md, "RAM": meget kan ligge i et stykke, der kun er der, naar det bruges.
   Overlayene ligger ikke i prg'en: ovl.sh skriver deres del af linker-scriptet
   (build/ovl/ovl.ld, gives foer dette), og ovl.py tager dem ud af .elf-filen. */
/* Kernen (asm/core, walk, terrain, tribe, flight) og menuerne (front.c) koerer
   aldrig samtidig. De deler omraadet fra KERN til $8800; swap.S gemmer begge i
   REU'en ved start og skifter mellem dem. prg'en har kernen paa plads og
   menuerne lige efter (kopieres vaek, foer bss nulstilles). */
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
    image   (r)  : ORIGIN = KERN, LENGTH = 0xD000 - KERN   /* det, prg'en har fra KERN */
    gap     (rw) : ORIGIN = 0x8880, LENGTH = 0x0380
    underio (rw) : ORIGIN = 0xD000, LENGTH = 0x0F80
    afterA  (rw) : ORIGIN = 0xBFC0, LENGTH = 0x0040
    afterB  (rw) : ORIGIN = 0xFF40, LENGTH = 0x00BA
}

/* Store tabeller uden for programmet. De nulstilles ikke ved start: hver af dem
   fyldes, foer den laeses. Under I/O kan kun laeses og skrives med $01 = $34, og fra
   $E000 kan kun laeses med $01 = $34 eller $35. */
SECTIONS {
    .tape (NOLOAD) : { *(.bss.tape) } > tape
    .screen0 (NOLOAD) : { *(.bss.screen0) } > screen0
    .gap (NOLOAD) : { *(.bss.gap) } > gap
    .underio (NOLOAD) : { *(.bss.mring) } > underio
    .afterA (NOLOAD) : { *(.bss.bobuf) } > afterA
    .afterB (NOLOAD) : { *(.bss.highbuf) } > afterB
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
            __front_vars = .;       /* herfra skriver menuerne (test/lang.py) */
            *front.o(.data .data.* .bss .bss.* .noinit .noinit.*)
            *menu.o(.data .data.* .bss .bss.* .noinit .noinit.*)
        }
    } > kern
}
/* Effekterne (fx.c) ender, hvor kernens plads ender, med variablerne sidst. Det, der ligger
   efter kernen, bliver i RAM hele banen (swap_kernel): altid variablerne, og saa meget kode,
   som kernen lader vaere plads til. Resten hentes ind over kernen, mens de tegner; de sjaeldne
   funktioner, som ligger foerst, kun naar de skal bruges (swap.S: fx_draw, fx_more).
   Variablerne er ikke i prg'en og nulstilles ikke: fx_fresh saetter dem ved banestart. */
SECTIONS {
    .fxvars (OVL3 - SIZEOF(.fxvars)) (NOLOAD) : {
        *fx.o(.bss.fx_buf)      /* huskes ikke fra billede til billede: kernen maa naa hertil */
        __fx_vars = .;
        *fx.o(.bss .bss.* .noinit .noinit.*)
    } > kern
    .fxov (ADDR(.fxvars) - SIZEOF(.fxov)) : AT(LOADADDR(.frontov) + SIZEOF(.frontov)) {
        *fx.o(.text.rare)
        __fx_hot = .;
        *fx.o(.text .text.* .rodata .rodata.* .data .data.*)
    } > kern
}
NOCROSSREFS(.kern .fxov)
NOCROSSREFS(.kern .fxvars)
__fx_at = ADDR(.fxov);
__fx_end = ADDR(.fxvars);
__kern_end = KERN + SIZEOF(.kern);
__fx_keep = MIN(MAX(__kern_end, __fx_hot), __fx_end);
__fx_keep_size = __fx_end - __fx_keep;
__fx_hot_size = __fx_keep - __fx_hot;
__unhot_size = MAX(__kern_end, __fx_hot) - __fx_hot;
__fx_rare_size = __fx_hot - __fx_at;
REU_FX = 0x5000;                /* i bank $5E (swap.S) */
REU_FX_HOT = REU_FX + __fx_hot - __fx_at;
REU_FX_KEEP = REU_FX + __fx_keep - __fx_at;
REU_UNHOT = __fx_hot - KERN;    /* kernen ligger fra 0 */
REU_UNRARE = __fx_at - KERN;
ASSERT(SIZEOF(.kern) <= OVL3 - KERN && SIZEOF(.fxov) + SIZEOF(.fxvars) <= OVL3 - KERN, "kernen eller effekterne (fx.c) naar ind i overlayets 3. del");
ASSERT(__kern_end <= __fx_vars, "kernen rammer effekternes variable (fx.c), som skal huskes: saenk KERN");

/* Startstykket: programstart og banestart (start.c, intro/load.c og de dele af kernen
   og irq.s, der kun koerer da). Det ligger i bitmap A, over panelet, mens skaermen er
   sort. Proeverne har ingen swap.S: der ligger det paa plads i prg'en. */
SECTIONS {
    .startov 0xA000 : AT(DEFINED(swap_front) ? __hole + SIZEOF(.once) : 0xA000) {
        *(.text.start.* .rodata.start.*)
        *start.o(.text .text.* .rodata .rodata.* .data .data.* .bss .bss.* .noinit .noinit.*)
        *start_intro.o(.text .text.* .rodata .rodata.* .data .data.* .bss .bss.* .noinit .noinit.*)
    } > start
}
/* Indlaeseren koerer kun uden for banetrinene; swap.S gemmer den i REU'en ved
   start og henter den, foer den bruges. */
SECTIONS {
    .loadov 0x9000 : AT(__load_low ? LOADADDR(.startov) + SIZEOF(.startov) : LOADADDR(.highov) + SIZEOF(.highov)) {
        *load.o(.text .text.load* .text.data_init .text.find .text.pak* .text.borrow .text.give_back
                .text.fetch .text.hex .text.front_need .text.dma .text.slow .rodata .rodata.*)
    } > load1
    .highov 0xC480 : AT(LOADADDR(.fxov) + SIZEOF(.fxov)) {
        *load.o(.text.*) *unpack.o(.text.*) *kio.o(.text.*) *uci.o(.text .text.* .rodata .rodata.*)
    } > load2
}
/* Hullet: bss og stakken er tomme ved start. Dér ligger, i prg'en, koden, der koerer
   een gang, foer bss nulstilles (swap.S: once), startstykket, og indlaeserens 1. del,
   hvis der er plads; ellers ligger den efter menuerne og effekterne. */
__load_low = KERN - SIZEOF(.once) - SIZEOF(.startov) - SIZEOF(.loadov) >= ADDR(.data) + SIZEOF(.data);
__hole = KERN - SIZEOF(.once) - SIZEOF(.startov) - (__load_low ? SIZEOF(.loadov) : 0);
ASSERT(!DEFINED(swap_front) || __hole >= ADDR(.data) + SIZEOF(.data), "prg'en er fuld: startstykket kan ikke vaere, hvor bss og stakken er bagefter");
/* uden for image falder stykkerne tavst ud af prg'en */
ASSERT(LOADADDR(.highov) + SIZEOF(.highov) + (__load_low ? 0 : SIZEOF(.loadov)) <= 0xD000, "prg'en er fuld: den naar op i I/O");
__start_load = LOADADDR(.startov);
__start_size = SIZEOF(.startov);
__load_load = LOADADDR(.loadov);
__load_size = SIZEOF(.loadov);
__high_at = ADDR(.highov);
__high_load = LOADADDR(.highov);
__high_size = SIZEOF(.highov);

__kern_size = SIZEOF(.kern);
__front_load = LOADADDR(.frontov);
__front_size = SIZEOF(.frontov);
__fx_load = LOADADDR(.fxov);
__fx_size = SIZEOF(.fxov);

INCLUDE commodore.ld

/* efter commodore.ld: ellers regnes .basic_header og .text herfra */
SECTIONS {
    .once __hole : AT(__hole) { KEEP(*(BOOT)) }
}

INPUT(unmap-basic.o)

/* koden, der tegner figurer (asm/bob.s: bob_init laver den): 247 byte paa en hel side */
bob_run = KERN - 0x100;
__stack = bob_run;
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

# Lagring på C64 Ultimate: mulighederne

Slået op i dokumentationen 27/12 2026. Load til REU gennem Command Interface er prøvet samme dag på vores
C64 Ultimate (firmware 1.2.1) og virker.

## Datamængde (målt)

100 eksporterede banebilleder (`c64/build/reu0..99.reu`, hvert 512 KB med huller):

| | Størrelse |
|---|---|
| Brugte 1 KB-blokke i alt | 12,5 MB |
| Pr. bane, forskelligt fra bane til bane | ca. 150 KB |
| Hele billeder RLE-pakket (gen-rle.py) | 6,6 MB |
| Hele billeder, zlib / LZMA (målestok på pc) | 2,4 / 1,7 MB |

Den tidligere disk-loader er fjernet 27/12: den hentede kun 85 KB pr. bane, og ved banestart ødelagde
den banedata i REU'en (alle 10 baner tabte i den automatiske gennemspilning).

## Muligheder

| Mulighed | Plads | For | Imod |
|---|---|---|---|
| REU-fil på SD/USB, hentet af spillet (Command Interface) | 16 MB REU | Hurtig, uden om seriel bus, ingen disk | Kun Ultimate; ikke i VICE; ikke prøvet |
| REU-fil lagt ind fra menuen (REU Preload) | 16 MB REU | Ingen load-kode | Manuelt; hvornår den anvendes er ikke dokumenteret |
| Filer på FAT via Software IEC | hele kortet (mange GB) | Almindelig LOAD; har også DMA-load via Command Interface | Kun Ultimate; fart ikke oplyst |
| D64 (170 KB) / D71 (340 KB) / D81 (800 KB) | lille | Virker på rigtig C64 og i VICE | Ca. 400 byte/s; rummer ikke 100 baner |
| DNP (CMD native, op til 16 MB) | stor | Stor mappe-struktur | Ultimate emulerer kun 1541/1571/1581 som drev. DNP kan læses som filsystem; om Software IEC kan bruge den, står ikke |
| Cartridge `.crt` | op til 4 MB (fra 1.2.0; EasyFlash 1 MB) | Selvstartende; pakkede baner kan formentlig være der | Uafprøvet hvilke typer der når 4 MB; kræver udpakker på 6502; type 85 afvist på 1.2.1 |

## Sådan virker det nu

`l2levels.pak` (77 MB) er de 120 banebilleder a 512 KB i forlængelse af hinanden, derefter titel- og
slutmelodien (256 KB), menuernes skærmbilleder (`front.bin`, 3,5 MB), introen (`0x4040000`) og
stammernes melodier (`0x4840000`). Ved hver banestart åbner spillet
filen, springer til bane * 512 KB og lader Ultimate hente banen direkte ind i REU'en (`uci.c`). Ingen pakning
og ingen kopiering. Uden Command Interface (fx i VICE) bruges det, der allerede ligger i REU'en.

1. `cargo run -p l2-sim --example c64-reu -- 120`, så `cargo run --release -p l2-sim --example c64-gfx`
   (begge kræver L2_DATA), skærmbillederne med
   `cargo run --release -p l2-app --no-default-features --example c64-front` (`--png <mappe>` gemmer
   prøvebilleder), musikken med `cargo run --release -- reu` i `c64/musik/`, og til sidst
   `python3 c64/pack.py`. `c64-reu` skriver filerne forfra, så kør altid `c64-gfx` efter den
   (`test/plan.sh` kalder `c64-reu`).
2. `sh c64/build.sh`, og **derefter** `python3 c64/pack.py`: bygningen skriver stammernes overlay ind i
   banebillederne ([STAMMER.md](STAMMER.md)).
3. Læg tre filer i `lemmings2/` eller `C64/lemmings2/` på SD-kort eller USB-stik:
   `build/l2levels.pak`, `build/l2c64.prg` omdøbt til `lemmings2.prg`, og `lemmings2.cfg`.
4. Start `lemmings2.prg` fra Ultimatens filoversigt. Firmwaren sætter selv indstillingerne i
   `lemmings2.cfg`, fordi navnet er det samme (C64 Ultimate 1.2.0 og nyere): REU til med 16 MB,
   "Command Interface" til og "Turbo Control" på "C64U Turbo Registers". Prøvet 28/12 på 1.2.1 med
   Command Interface og turbo slået fra i forvejen.

Prøver på maskinen: `C64U_HOST=<adresse> python3 c64/test/ucitest.py` (load til REU) og
`... c64/test/u64-play.py <mappe>` (starter spillet, vælger en bane og gemmer skærmbilleder).

Ikke gjort: cartridge-udgave, måling af loadtiden.

## Kilder

- https://1541u-documentation.readthedocs.io/en/latest/uci/ultimate_dos_target.html
- https://1541u-documentation.readthedocs.io/en/latest/uci/control_target.html
- https://1541u-documentation.readthedocs.io/en/latest/uci/software_iec_target.html
- https://1541u-documentation.readthedocs.io/en/latest/howto/mm_drive.html
- https://1541u-documentation.readthedocs.io/en/latest/howto/cartridges.html
- https://1541u-documentation.readthedocs.io/en/latest/quick_guide.html
- https://downloads.commodore-international.com/documentation/changelog-1.2.1.txt

Det samme i bredere form til andre spil: `bevy-retro/docs/C64-STORAGE.md`.

## Fælles indlæser til C64U og VICE (målt 29/12 2026, ikke bygget)

Målt på C64 Ultimate (firmware 1.2.1, 1 MHz) med filer i `/Temp/` på Software IEC (drev 11):

| Vej | Målt |
|---|---|
| Command Interface, target `$05`: `LOAD_SU` (`$10`) + `LOAD_EX` (`$11`), DMA til C64-RAM | 12 × 32 KB = 384 KB på 0,6 s, data korrekte |
| KERNAL `LOAD` fra drev 11 (almindelig seriebus) | 8 KB på 12,2 s (ca. 670 byte/s), data korrekte |

En bane er ca. 370 KB, så almindelig `LOAD` tager ca. 9 minutter på C64U. Forslaget er de samme filer i
en mappe begge steder: C64U henter dem med `LOAD_EX`, VICE med `LOAD` fra drev 8 (mappe på pc'en),
og indlæseren lægger hvert stykke i REU'en. Ikke prøvet: skift til en anden mappe end `/Temp/`,
tiden i VICE og REU-kopieringen. Et `LOAD`-forsøg lige efter DMA-vejen i samme program gik i stå
efter 689 byte; årsagen er ikke fundet.

## Menuerne

Hovedmenuen, stammekortet, banens forhåndsvisning og resultatet er pc'ens skærmbilleder
(`crates/l2-app`), regnet om til C64-bitmap (`examples/c64-front.rs`). `front.c` viser dem. Tal,
medalje, pil og tekststrimler er lapper oven på skærmen; på kortet lægger C64'en selv talismanens
stykker og stammens navn på, så de passer til fremgangen.

| skærm | visning | hvorfor |
|---|---|---|
| hovedmenu, kort | multicolour (160 × 200, baggrund + 3 farver pr. celle) | næsten ingen cellefirkanter |
| forhåndsvisning, resultat | hires (320 × 200, 2 farver pr. celle) | den lille tekst kan læses |

**Farverne** vælges efter kulør i én tabel for alle skærme (`colour()`), ikke som nærmeste farve
pr. celle: ellers bliver mørkegrønne bogstaver brune og røde lyserøde. Nuancer, C64'en mangler,
blandes som skakbræt (kun i multicolour). På forhåndsvisningen og resultatet er stenbaggrunden to
farver (sort og lilla) og sort i celler med tekst eller figurer, og evneikonerne står på sort.

**Andre visningsmetoder** blev simuleret på hovedmenu, kort og forhåndsvisning. Med fejlminimerende
valg pr. celle ligger multicolour højst 4 % over den mindste fejl, de 16 farver tillader:

| metode | gevinst i forhold til multicolour | pris |
|---|---|---|
| FLI (farver pr. 1-2 linjer) | 0-4 % | 24 punkter går tabt til venstre, hele billedtiden bruges, svær med markøren |
| REU-DMA ind i `$D021` | 0-4 % | cyklusnøjagtig start, markøren forskyder farverne |
| interlace (to skiftende billeder) | 10-30 % (flere nuancer) | flimrer med 25 Hz, to billeder at vedligeholde |

Sprite-lag og NUFLI er ikke simuleret: seks ledige sprites dækker højst 288 punkter pr. linje,
og NUFLI er FLI med sprites under og har FLI's krav.

Markøren (to sprites) styres med mus i port 1, joystick i port 2 eller cursortasterne; fire, RETURN
eller venstre museknap vælger. M, RUN/STOP, mellemrum eller højre museknap går til hovedmenuen. R på
resultatet tager banen forfra. Alle tolv stammer kan spilles. F eller panelets vifteknap vælger
viften, som så styres med markøren og fire. Banerne åbnes som på pc'en, og en bane starter med
dem, der blev reddet på banen før. De fire hjørner i hovedmenuen åbner alle baner.

Fremgangen (486 byte: løbende, og det, SAVE har gemt) skrives til `lemmings2.sav` ved siden af
`l2levels.pak` efter hver vundet bane og ved SAVE/LOAD. Uden Command Interface ligger den i REU'en;
`vice.sh` gemmer den i `build/lemmings2.sav`. **Skrivning og læsning af filen er ikke prøvet på en
C64 Ultimate** (VICE har ikke Command Interface).

| REU | indhold |
|---|---|
| `0x000000` | banen (se nedenfor) |
| `0x080000` | titel- og slutmelodien (`music.bin`) |
| `0x100000` | `front.bin` |
| `0x500000` | stammernes melodier 11 og 12 (`tunes.bin`, [MUSIK.md](MUSIK.md)) |
| `0x5E0000`, `0x5E8000` | kernens og menuernes programkode, som skiftes i RAM (`swap.S`, se [STAMMER.md](STAMMER.md)) |
| `0x5F0000` | fremgangen |
| `0x5F1000` | farveram til skærm A og B (1 KB hver) |
| `0x600000` | kun i VICE: de ti Classic-baner, som spillet kopierer til 0 ved banestart |
| `0xB00000`, `0xB80000` | stammernes melodier 1-5 og 6-10 |
| `0xC00000` | introen ([INTRO.md](INTRO.md)) |

REU'ens adresse tæller i VICE (og den oprindelige REU) kun inden for 512 KB under en overførsel;
`front.c` deler derfor overførsler ved grænserne.

Ikke med: øvebanerne, kortets bevægelse (stykkerne flyver ikke ind, og landskabet står stille),
animationen på resultatet og de danske bogstaver Æ, Ø og Å.

## Spilskærmen

Skærmen er multicolour-bitmap (`view.c`) og regnes om på pc'en (`crates/l2-sim/examples/c64-gfx.rs`):
banens billede med klap og udgang, pc'ens panel og lemmingernes billeder. Hvert billede henter C64'en
de 40 x 20 tegn, kameraet ser, ind i den skjulte skærm, tegner lemmingerne oven i (`asm/bob.s`) og
skifter. Der er derfor ingen grænse på otte; kernen har plads til 100 (en stamme er 60). Den eneste
hardwaresprite er sigtekornet.

Lemmingerne tegnes med cellens egne farver. Konverteringen giver ledige pladser i hver celle
lemmingfarverne og lægger banens farver, hvor de ligner mest; gravning, der tømmer en celle, sætter
lemmingfarverne tilbage (`asm/terrain.s`). I tætte celler kan en lemming derfor få banens farver.

| REU | indhold |
|---|---|
| `0x30000` | hoved: `L2GF`, mål, farver, evner, antal og scrollgrænser |
| `0x30400` | panelet (bitmap, skærm- og farveram) |
| `0x32000` | banens bitmap |
| `0x3a000`, `0x3b000` | banens skærm- og farveram |
| `0x5c000` | tabel over lemmingbilleder pr. tilstand |
| `0x5c400` | lemmingbillederne, 64 byte pr. billede |

### Styring

En 1351-mus i port 1 flytter også sigtekornet; venstre knap er fire, højre er pause. Mod kanten
scroller banen. Musen er prøvet i VICE, ikke på en rigtig maskine.

| joystick (port 2) | tastatur | gør |
|---|---|---|
| retning | cursortaster | flyt sigtekornet; mod skærmkanten scroller banen |
| fire på en lemming | RETURN | giv den valgte evne (rammen viser, hvem der rammes) |
| fire på panelet | 1-8 eller QWEASDZX | vælg evne |
| fire på pause / hurtig | mellemrum (pause) | |
| fire to gange på nuke | | giv op |
| | R / M | forfra / hovedmenu |

### Turbo

"Turbo Control" skal stå på "C64U Turbo Registers" (det gør `lemmings2.cfg`). Spillet sætter selv
hastigheden under spil (`$D031`) og går ned på 1 MHz under indlæsning. Takten holdes af CIA2 på
12,5 trin i sekundet. Målt på C64 Ultimate 1.2.1 med 100 lemminger: fuld fart. Uden turbo (VICE,
1 MHz) sakker uret bagud, når mange lemminger er ude.

### Spil i VICE

`sh c64/vice.sh [bane]` åbner forhåndsvisningen af en bane (1-120) i VICE (`x64sc`) med en REU på
16 MB (`image.py`). RETURN er fire, piletasterne og musen flytter. Uden Command Interface har menuen
kun Classic-banerne og den valgte, og der er ingen turbo, så spillet sakker bagud, når mange
lemminger er ude.

`startapp/` er det samme som et lille program med en knap pr. bane (`cargo build --release` i mappen;
til Windows `--target x86_64-pc-windows-gnu`). Ved siden af programmet lægges `l2c64.prg`,
`l2levels.pak` og eventuelt `vice/` (med `x64sc`) og `roms/`. `--start N` starter bane N uden vindue.
Banens nummer skrives i REU `$7F053` (`$B5`, nummer), så spillet åbner dens forhåndsvisning. Dette
program gemmer ikke fremgangen.

### Prøver med styring

`./build.sh script` bygger en udgave, der læser joysticket fra en tabel i REU'en, og
`test/play.py` kører den i VICE og gemmer et skærmbillede.

Hvad der ikke tegnes endnu, står i [STAMMER.md](STAMMER.md), "Mangler i spillet".
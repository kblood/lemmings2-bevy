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

Spillet henter selv alt med én indlæser (`load.c`), ens på C64 Ultimate og i VICE. `pack.py` laver
to udgaver af de samme data:

| udgave | indhold | bruges |
|---|---|---|
| `build/l2data/` | 1859 filer, 21 MB, pakket | VICE; C64 Ultimate uden pakken |
| `build/l2levels.pak` | én fil, 77 MB, upakket, faste pladser | C64 Ultimate |

| vej | hvornår | hvordan |
|---|---|---|
| pakken | Command Interface og `l2levels.pak` findes | DOS-målet: søg, og hent direkte ind i REU'en |
| mappen på USB/SD | Command Interface, ingen pakke | Software IEC-målet `$05`: `LOAD_SU` + `LOAD_EX`, pakkes ud til REU'en |
| mappen som drev 8 | intet Command Interface (VICE) | KERNAL (egen hurtigere løkke, `kio.s`), pakkes ud til REU'en |

Med Command Interface bruges KERNAL aldrig: på C64U er almindelig `LOAD` ca. 670 byte/s. Spillet
leder efter `l2levels.pak`, derefter `l2data/`, i `lemmings2/` og `C64/lemmings2/` på SD og USB og
til sidst i `/Temp/`. Uden filer bruges det, der allerede ligger i REU'en (prøverne, `image.py`).

**Hvorfor pakken er beholdt:** mappevejen virker på C64U, men er langsom, fordi hver fil skal åbnes,
og indholdet pakkes ud: introen starter efter 137 s mod 1,3 s med pakken, og en bane efter 5,5 s
mod 1,0 s. Mappen er derfor kun nødvejen på C64U.

### Det, der hentes

En *gruppe* er det, spillet henter på en gang. Filerne hedder `GG/GGGPPP` (mappe = gruppe / 8,
gruppe og del i hex):

| gruppe | indhold | REU |
|---|---|---|
| `000`-`077` | banerne (hullerne fylder næsten intet i pakket form) | `0x000000` |
| `100`, `10d` | titelmelodien; slutmelodien, først når den bruges | `0x080000`, `0x0A0000` |
| `101`-`10c` | stammernes melodier, med banen | `0x500000`, `0xB00000`, `0xB80000` |
| `200`+ | `front.bin` i 32 KB-stykker, efterhånden som skærmene vises | `0x100000` |
| `300`-`302` | introens hoved og lyd, faste farver, egne farver | `0xC00000` |

En fil har 2 byte loadadresse (spises af `LOAD`), 1 byte "sidste del", 3 byte REU-adresse og
pakkede stumper (formatet står i `pack.py`, udpakkeren i `unpack.s`). En fil fylder højst 12 KB og
går gennem en buffer på `$5800`–`$87FF` ([STAMMER.md](STAMMER.md), "RAM"). `pack.py --kontrol` pakker
alt ud igen og sammenligner.

Kanten blinker sort/grå under hentning. Introens hentning kan springes over med fire, RETURN eller
mellemrum.

### Fremgangen

`lemmings2.sav` (486 byte + loadadresse ved mappevejen) skrives efter hver vundet bane og ved
SAVE/LOAD: ved siden af pakken, eller i datamappen. Software IEC skriver med `@250:` og lægger selv
`.prg` på filnavnet på USB-stikket. Pakkens og mappens gemte filer har ikke samme navn og format.

Til pakken åbnes filen med `0x0A` (skriv + opret altid). `0x0E`, som stod her før, har også "opret
ny" og kan ikke skrive oven i en fil, der findes.

### Byg og læg på maskinen

1. `cargo run -p l2-sim --example c64-reu -- 120`, så `cargo run --release -p l2-sim --example c64-gfx`
   (begge kræver L2_DATA), skærmbillederne med
   `cargo run --release -p l2-app --no-default-features --example c64-front` (`--png <mappe>` gemmer
   prøvebilleder), musikken med `cargo run --release -- reu` i `c64/musik/`, og introen med
   `sh c64/intro/build.sh`. `c64-reu` skriver filerne forfra, så kør altid `c64-gfx` efter den
   (`test/plan.sh` kalder `c64-reu`).
2. `sh c64/build.sh`, og **derefter** `python3 c64/pack.py`: bygningen skriver stammernes overlay ind i
   banebillederne ([STAMMER.md](STAMMER.md)).
3. C64 Ultimate: læg `build/l2levels.pak`, `build/l2c64.prg` omdøbt til `lemmings2.prg`, og
   `lemmings2.cfg` i `lemmings2/` eller `C64/lemmings2/` på SD-kort eller USB-stik.
4. Start `lemmings2.prg` fra Ultimatens filoversigt. Firmwaren sætter selv indstillingerne i
   `lemmings2.cfg`, fordi navnet er det samme (C64 Ultimate 1.2.0 og nyere): REU til med 16 MB,
   "Command Interface" til og "Turbo Control" på "C64U Turbo Registers". Uden pakken skal
   "IEC Drive" (SoftIEC Drive Settings) formentlig være slået til; det er ikke prøvet slået fra.

Prøver på maskinen: `C64U_HOST=<adresse> python3 c64/test/ucitest.py` (load til REU) og
`... c64/test/u64-play.py <mappe>` (starter spillet, vælger en bane og gemmer skærmbilleder).

## Kilder

- https://1541u-documentation.readthedocs.io/en/latest/uci/ultimate_dos_target.html
- https://1541u-documentation.readthedocs.io/en/latest/uci/control_target.html
- https://1541u-documentation.readthedocs.io/en/latest/uci/software_iec_target.html
- https://1541u-documentation.readthedocs.io/en/latest/howto/mm_drive.html
- https://1541u-documentation.readthedocs.io/en/latest/howto/cartridges.html
- https://1541u-documentation.readthedocs.io/en/latest/quick_guide.html
- https://downloads.commodore-international.com/documentation/changelog-1.2.1.txt

Det samme i bredere form til andre spil: `bevy-retro/docs/C64-STORAGE.md`.

## Målt (29/12 2026)

VICE 3.9 med virtuelle drev, PAL 1 MHz (tid på den efterlignede maskine):

| hvad | tid |
|---|---|
| en bane (ca. 125 KB pakket) | 9,3-10,6 s |
| stammens melodi (første gang) | 4,2-4,5 s |
| titelmelodien ved start | 4,5 s |
| menuernes skærme, første gang | 0,3-1,3 s pr. stykke; kortet ca. 8 s i alt |
| introen, hentet af spillet | 115 s (heraf billederne 111 s) |
| introen, lagt i REU'en af startprogrammet | 0 s |

Grundmålinger: almindelig KERNAL `LOAD` gennem de virtuelle drev ca. 9,7 KB/s; spillets egen løkke
ca. 27 KB/s. `-kernal`, `-basic` og `-chargen` slår virtuelle drev fra ("device not present"): giv
ROM'erne med `-directory "<mappe>:$$"`, hvor de ligger i `<mappe>/C64/`.

C64 Ultimate (firmware 1.2.1), hele spillet, tid set fra pc'en gennem REST:

| hvad | pakken | mappen (Software IEC) |
|---|---|---|
| fra start til introen spiller | 1,3 s | 137 s |
| fra fire på forhåndsvisningen til banen vises | 1,0 s | 5,5 s |

Prøvet begge veje: intro, egne farver, kort, banestart, SAVE (også oven i en fil, der findes) og
hentning efter en nulstilling. Partitionen 250, som mappevejen opretter, bliver stående, til
maskinen slukkes.

Enkeltdele på C64 Ultimate (Software IEC):

| hvad | tid |
|---|---|
| åbning af en fil (`LOAD_SU`) i en lille mappe | ca. 0,14 s |
| 20 filer a 4 KB | 2,8 s |
| én fil i en mappe med 2000 filer | 1,3 s |
| `LOAD_REU` af en bane fra pakken (512 KB) alene | 0,06 s |
| 384 KB i 32 KB-filer (tidligere måling) | 0,6 s |
| almindelig KERNAL `LOAD` | ca. 670 byte/s |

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

Markøren (to sprites) styres med mus, joystick eller cursortasterne (se "Styring"); fire, RETURN
eller venstre museknap vælger. M, RUN/STOP, mellemrum eller højre museknap går til hovedmenuen. R på
resultatet tager banen forfra. Alle tolv stammer kan spilles. F eller panelets vifteknap vælger
viften, som så styres med markøren og fire. Banerne åbnes som på pc'en, og en bane starter med
dem, der blev reddet på banen før. De fire hjørner i hovedmenuen åbner alle baner.

Fremgangen (486 byte: løbende, og det, SAVE har gemt) skrives til `lemmings2.sav` (se "Fremgangen"
ovenfor). Uden datafiler ligger den kun i REU'en.

| REU | indhold |
|---|---|
| `0x000000` | banen (se nedenfor) |
| `0x080000` | titelmelodien (`music.bin`) |
| `0x100000` | `front.bin` |
| `0x0A0000` | slutmelodien |
| `0x500000` | stammernes melodier 11 og 12 (`tunes.bin`, [MUSIK.md](MUSIK.md)) |
| `0x540000`-`0x56FFFF` | objekternes striber, lavet ved banestart (`start.c`, `strips()`) |
| `0x5E0000`, `0x5E8000` | kernen og menuerne (med deres variable), som skiftes i RAM (`swap.S`, se [STAMMER.md](STAMMER.md), "RAM") |
| `0x5E3000`, `0x5E5000` | startstykket og effekterne |
| `0x5A0000` | figurernes steder på de seneste 16 billeder (2 KB hver, se "Styring") |
| `0x5D0000` | det, bufferen dækker, mens der hentes |
| `0x5EC000`, `0x5ED000` | indlæserens kode |
| `0x5F0000` | fremgangen |
| `0x5F1000` | farveram til skærm A og B (1 KB hver) |
| `0x600000`-`0x7FFFFF` | figurernes billeder som lister, lavet første gang de tegnes; de lange fortsætter fra `0x7C0000` (`asm/bob.s`) |
| `0x800000`-`0x9FFFFF` | de samme lister for figurer med en blivende evne (hår og dragt byttet) |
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
skifter. Der er derfor ingen grænse på otte; kernen har plads til 100 (en stamme er 60). Hardwaresprites
er sigtekornet (0) og rammen på panelet (2 og 3; deres billeder ligger på `$BF40` og `$DF80`).

Lemmingerne tegnes med cellens egne farver. Konverteringen giver ledige pladser i hver celle
lemmingfarverne og lægger banens farver, hvor de ligner mest; gravning, der tømmer en celle, sætter
lemmingfarverne tilbage (`asm/terrain.s`). I tætte celler kan en lemming derfor få banens farver.

| REU | indhold |
|---|---|
| `0x30000` | hoved: `L2GF`, mål, farver, evner, antal og scrollgrænser |
| `0x30090` | kameraets start (x, y i celler), rammens to farver |
| `0x300a0` | pc'ens rang pr. tilstand (144 byte, `$37dcc`) |
| `0x30140` | rammens sprites: 4 x 64 om en evne, 4 x 64 om en knap |
| `0x30400` | panelet (bitmap, skærm- og farveram) |
| `0x32000` | banens bitmap |
| `0x3a000`, `0x3b000` | banens skærm- og farveram |
| `0x5c000` | tabel over lemmingbilleder pr. tilstand |
| `0x5c400` | lemmingbillederne, 64 byte pr. billede |

### Styring

| joystick | mus | tastatur | gør |
|---|---|---|---|
| retning | flyt | cursortaster | flyt sigtekornet; mod skærmkanten scroller banen (som pc'en 200 punkter i sekundet) |
| fire på en lemming | venstre | RETURN | giv den valgte evne (rammen viser, hvem der rammes) |
| fire på panelet | venstre | 1-8, QWEASDZX eller F1-F8 | vælg evne |
| | | + / - | næste / forrige evne, der er flere af (pc: X / Z) |
| fire på pause / hurtig / vifte | venstre | mellemrum eller P / T / F | pause / hurtig / vifte |
| fire to gange på nuke | venstre | | atombomben: alle får lunte, én pr. trin |
| | højre | C | centrér banen om sigtekornet |
| | | L | lås lodret scroll (pc: S) |
| | | N | musik til og fra, også i menuerne (pc: M) |
| | | R eller pil-venstre | forfra (pc: Esc) |
| | | DEL | giv op med dem, der er reddet (pc: Backspace, F10) |
| | | M eller RUN/STOP | hovedmenu |

Højre knap centrerer som på pc'en; i menuerne er den tilbage. Som på pc'en (og i originalen) slutter
et evnevalg eller et klik på banen pausen og hurtig fart; scroll og centrering virker imens. Et klik
giver evnen med det samme, mellem to trin.

En 1351-mus og et joystick kan stå i hver sin port; hvilken, finder spillet selv. Er der ingen mus,
virker et joystick i begge porte. Tasterne virker også, mens joysticket eller en knap holdes, på nær
dem, der deler kolonne med den holdte retning.

**Afbrydelsen gør det hele** (`irq.s`, `input`), for hovedløkken kan være længe om en omgang ved 1 MHz:

- Hvert tryk lægges i en kø (16) som en handling med sigtekornets sted og nummeret på det billede,
  der blev vist. `view_render` gemmer figurernes steder og udsnittet for de seneste 16 billeder i REU
  `$5A0000` (2 KB hver), så `pick_find` finder figuren, der var under sigtekornet, da der blev
  klikket. Om den kan få evnen, afgøres af dens tilstand nu. Mens et tryk venter, er sigtekornet gult.
- Joystick, cursortaster og mus flytter spriten hvert billede, på linje 251, så den ikke flyttes,
  mens den tegnes. Billeder ved kanten tælles, og der scrolles så langt, som tiden svarer til (højst
  64 punkter ad gangen). Kan banen ikke scrolles længere, koster markøren ved kanten intet.
- Kernen ser vifte, sigte og kanoner på det sted, hvor der blev klikket.

**1351 og portlinjerne:** SID'en måler POT i perioder på 512 cyklusser, og bit 6-7 i `$DC00` vælger
porten, men bruges også til tasterne. POT læses derfor først i afbrydelsen, når linjerne har stået
stille siden den forrige (mindst ca. 15.000 cyklusser, også med turbo), og kun afbrydelsen rører
portene. Tallet regnes modulo 64 i halve skridt, og et udsving på 1 i den laveste bit er støj. En
bevægelse på over 31 skridt i ét billede (ca. 20 cm i sekundet) ser ud som en den anden vej; det er
musens egen grænse. `$FF` på begge akser er en tom port. Tastelinjerne trækkes lave én ad gangen med
åbne udgange og læses, til to læsninger er ens.

Målt med `test/styring.py` (VICE, 1 MHz, 56 lemminger ude, rigtige tryk fra xdotool), i billeder a 1/50 s:

| | før | nu |
|---|---|---|
| klik, hvor markøren straks flyttes væk, rammer figuren (bane 11 og 46) | 0 af 40 | alle af over 200, når den gik, da der blev klikket |
| to korte tryk på samme tast tæller som to (bane 11 og 46) | 2 af 40 | 40 af 40 |
| pil eller joystick holdt i ca. 1 sekund: sprite står stille højst | 26-29 billeder | 0 |
| største spring | 32 punkter | 5 |
| scroll ved kanten (bane 46) | 12 punkter/s | ca. 170 punkter/s |
| fra tast til pause (bane 11), snit (højst) | 15 (27) | 8 (20) |
| afbrydelsen, cyklusser | ca. 1410 | 1150; ca. 2250-2400, mens en tast holdes |

En pause begynder, når det igangværende trin er færdigt. Falder figuren netop i det trin, hvor klikket
behandles, afviser reglerne evnen, som på pc'en; med mange trin mellem klik og behandling ses det oftere her.
Prøvet i VICE med mus i begge porte og joystick i begge, ikke på en rigtig maskine.

### Turbo

"Turbo Control" skal stå på "C64U Turbo Registers" (det gør `lemmings2.cfg`). Spillet sætter selv
hastigheden under spil (`$D031`) og går ned på 1 MHz under indlæsning. Takten holdes af CIA2 på
12,5 trin i sekundet. Målt på C64 Ultimate 1.2.1 med 100 lemminger: fuld fart. Uden turbo (VICE,
1 MHz) sakker uret bagud, når mange lemminger er ude.

### Spil i VICE

`sh c64/vice.sh [intro|menu|bane]` starter spillet i VICE (`x64sc`) med `build/l2data` som drev 8 og
en REU på 16 MB. Alle 120 baner kan vælges på spillets kort. RETURN er fire, piletasterne og musen
flytter. Der er ingen turbo, så spillet sakker bagud, når mange lemminger er ude.

`startapp/` er det samme som et lille program med knapper til introen, hovedmenuen og hver bane
(`cargo build --release` i mappen; til Windows `--target x86_64-pc-windows-gnu`). Ved siden af
programmet lægges `l2c64.prg`, datamappen `l2data/`, `roms/C64/` (kernal, basic og chargen) og
eventuelt `vice/` (med `x64sc`). `--intro`, `--menu` og `--start N` starter uden vindue. Introen
pakker programmet ud i REU'en på forhånd og sætter REU `$7F055` = `$49`. En valgt bane skrives i
`$7F053` (`$B5`, nummer; 255 = hovedmenuen), og så springes introen over. Fremgangen gemmes i
`l2data/lemmings2.sav`. Windows-udgaven er kun bygget, ikke prøvet.

### Prøver med styring

`./build.sh script` bygger en udgave, der læser joysticket fra en tabel i REU'en, og
`test/play.py` kører den i VICE og gemmer et skærmbillede. `test/data.py` gør det samme hele vejen
fra drev 8, som spilleren får det, og udskriver, hvor længe hver hentning varer.

Hvad der ikke tegnes endnu, står i [STAMMER.md](STAMMER.md), "Mangler i spillet".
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
| `build/l2data/` | 2012 filer, 23 MB, pakket | VICE; C64 Ultimate uden pakken |
| `build/l2levels.pak` | én fil, ca. 98 MB, upakket, faste pladser; også banerne i deres egne farver ([GRAFIK.md](GRAFIK.md)) | C64 Ultimate |
| `build/mister/` | REU-billede på 16 MB med det hele, laves af `samlet/` | MiSTer ([PLATFORME.md](PLATFORME.md)) |

| vej | hvornår | hvordan |
|---|---|---|
| pakken | Command Interface og `l2levels.pak` findes | DOS-målet: søg, og hent direkte ind i REU'en |
| mappen på USB/SD | Command Interface, ingen pakke | Software IEC-målet `$05`: `LOAD_SU` + `LOAD_EX`, pakkes ud til REU'en |
| det samlede billede | intet Command Interface (eller ingen filer), og `L2PK` på REU `$600000` | intet at hente; `expand.s`, som ligger i billedet, pakker banen ud |
| mappen som drev 8 | ingen af delene (VICE) | KERNAL (egen hurtigere løkke, `kio.s`), pakkes ud til REU'en |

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
| `078`-`07b` | øvebanerne 120-123 | `0x000000` |
| `100`, `10d` | titelmelodien; slutmelodien, først når den bruges | `0x080000`, `0x0A0000` |
| `101`-`10c` | stammernes melodier, med banen | `0xA00000`-`0xBFFFFF` |
| `10e` | øvebanernes figurbilleder (`oeve.bin`), med den første øvebane | `0x0C0000` |
| `200`+ | `front.bin` i 32 KB-stykker, efterhånden som skærmene vises | `0x100000` |
| `300`-`302` | introens hoved og lyd, faste farver, egne farver | `0xC00000` |
| `308`-`30a`, `310`-`312` | slutningen og talismanen på samme måde, først når de skal vises | `0xC00000` |
| `400`-`47b` | banernes egne farver, kun i pakken ([GRAFIK.md](GRAFIK.md)) | i banen |

En fil har 2 byte loadadresse (spises af `LOAD`), 1 byte "sidste del", 3 byte REU-adresse og
pakkede stumper (formatet står i `pack.py`, udpakkeren i `unpack.s`). En fil fylder højst 12 KB og
går gennem en buffer på `$5800`–`$87FF` ([STAMMER.md](STAMMER.md), "RAM"). `pack.py --kontrol` pakker
alt ud igen og sammenligner. Hver fil slutter med 0 og `L2`: mangler det, er filen ikke hel (eller
fra en ældre udgave) og pakkes ikke ud. Hver bane har sit nummer i `0x7F056` (`$B6`, nummer), så en
gammel bane i REU'en ikke spilles i stedet for en, der ikke kunne hentes. Pakkens længde står i
`0x7F058` i pakkens første bane (4 byte), og dér ligger `L2OK`: en afbrudt kopi opdages ved start. Data og
program skal derfor laves samlet; efter denne ændring skal `pack.py` køres igen.

Kanten blinker sort/grå under hentning. Introens hentning kan springes over med fire, RETURN eller
mellemrum.

I pakken har alt fast plads. Det nyeste ligger sidst, så ældre pladser ikke flytter sig: figurbillederne
på `0x5100000` og øvebanerne på `0x5180000` (512 KB hver). Hullet før dem er plads til mere musik.

### Fremgangen

`lemmings2.sav` (486 byte + loadadresse ved mappevejen) skrives efter hver vundet bane og ved
SAVE/LOAD: ved siden af pakken, eller i datamappen. Software IEC skriver med `@250:` og lægger selv
`.prg` på filnavnet på USB-stikket. Pakkens og mappens gemte filer har ikke samme navn og format.

Filen læses igen, når den er skrevet, og kun en ens fil tæller som gemt (svarene fra Software IEC og
KERNAL siger ikke, om mediet var fuldt). Kan den ikke gemmes, viser spillet hvorfor, med drevets egen
besked, og man kan prøve igen eller spille videre. Samme fejl vises kun én gang; derefter giver
SAVE menuens korte besked, og der prøves igen efter næste vundne bane.

Til pakken åbnes filen med `0x0A` (skriv + opret altid). `0x0E`, som stod her før, har også "opret
ny" og kan ikke skrive oven i en fil, der findes.

Med det samlede billede ligger filen på disketten i drev 8 og skrives med KERNAL. `kio.s` slår
turboen (`$D030`, `$D031`) fra, mens drevet bruges.

### Når noget er galt

`besked.c` viser en side på engelsk og venter på en tast; så prøves der igen, uden at spillet skal
startes forfra. RUN/STOP opgiver, hvor det kan undværes (en bane, fremgangen).

| besked | hvornår |
|---|---|
| REU'en er for lille | størrelsen findes ved start (se nedenfor); både den fundne og den nødvendige vises |
| data ikke fundet | Command Interface er slukket, pakken er i ingen af mapperne, eller drevet mangler: hver sin tekst |
| en fil mangler / er beskadiget | med filens navn og drevets besked |
| pakken er beskadiget / væk | en afbrudt kopi, eller kortet er taget ud |
| en anden udgave | banens overlay passer ikke til programmet (`ovl_id`) |
| ikke gemt | fuldt, skrivebeskyttet eller intet medie |
| intet svar fra drevet | også når det går i stå midt i KERNAL's håndtryk: `kio.s` har et ur (CIA2, NMI), der giver op efter 15 sekunder (18 ved 50 Hz) uden en ny side |

**REU'ens størrelse** findes ved at skrive en byte i bank 128, 64, … 0 og se, hvor den også dukker
op; de byte lægges tilbage, så det, startprogrammet har lagt der, er urørt.

### Forfra uden at hente

`start.c` (`copy_level`) kopierer det af banens billede, et spil ændrer (ca. 125 KB), til `0x5C0000`,
før banen spilles første gang, og lægger det tilbage ved R. Fra R til billedet går der 0,6-0,8 s ved
1 MHz (en fuld hentning tager ca. 10 s i VICE). Skriver kernen nye steder i banens billede, skal de
med i `parts`; `test/robust.py genstart` finder dem.

### Byg og læg på maskinen

1. `cargo run -p l2-sim --example c64-reu -- 120`, så `cargo run --release -p l2-sim --example c64-gfx`
   (begge kræver L2_DATA), skærmbillederne med
   `cargo run --release -p l2-app --no-default-features --example c64-front` (`--png <mappe>` gemmer
   prøvebilleder), musikken med `cargo run --release -- reu` i `c64/musik/`, og introen,
   slutningen og talismanen med `sh c64/intro/build.sh`. `c64-reu` skriver filerne forfra, så kør altid `c64-gfx` efter den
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
| stammens melodi (første gang) | 6,7 s (sports, 170 s lang) |
| titelmelodien ved start | 4,8 s |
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
medalje, pil og tekststrimler er lapper oven på skærmen, nogle med flere billeder: lemmingerne på
forhåndsvisningen går (8 billeder), og lemmingen på skamlen på resultatsiden bevæger sig (21 billeder,
én gang, når siden åbnes). Mens der skiftes side, viser hånden tommelen op.

| skærm | visning | hvorfor |
|---|---|---|
| hovedmenu, kort | multicolour (160 × 200, baggrund + 3 farver pr. celle) | næsten ingen cellefirkanter |
| forhåndsvisning, resultat, øvesiderne | hires (320 × 200, 2 farver pr. celle) | den lille tekst kan læses |

**Farverne** vælges efter kulør i én tabel for alle skærme (`colour()`), ikke som nærmeste farve
pr. celle: ellers bliver mørkegrønne bogstaver brune og røde lyserøde. Nuancer, C64'en mangler,
blandes som skakbræt (kun i multicolour). På siderne i hires er stenbaggrunden udeladt (sort), og
evneikonerne står på sort.

**Skriften** på siderne er pc'ens, men i én farve uden omrids: med to farver pr. celle flød de tre
toner sammen, og små huller lukkede sig ("g" blev til "s"). g, p, q, y, b, n, B, D, E, F, M og 5 er tegnet om
(`glyph()`): halerne har fået plads under linjen. Beskederne er engelske og bruger
panelets skrift, med B og D tegnet om.

**Stammekortet** bevæger sig som på pc'en: stykkerne flyver ind til deres plads efter fremgangen, og
fem steder i landskabet skifter billede. Før valgte C64'en selv farver for hver celle, og det tog
omkring 5 s ved 1 MHz. Nu er valget truffet på pc'en: alle celler har sort baggrund og fast farveram,
og stykkerne deler ét farvepar. Landskabet ligger i REU'en også omregnet til det par ("under"), så et
stykke kun er en maske og nogle bits (`mapfront.s`). Et helt billede tager 0,16-0,2 s ved 1 MHz, og
kun så længe stykkerne flyver; derefter tegnes kun de felter, der ændrer sig. Tiden styrer, hvor langt
stykkerne er, så en langsom maskine viser færre billeder i stedet for at vare længere. Et tryk virker
hele tiden; så længe fire holdes nede, venter tegningen.

**Øvebanerne** (PRACTICE): otte af de 50 evner vælges, derefter en af fire stammer. Banens fil
indeholder ikonerne og navnene til alle 50, og `front_practice` skriver de otte valgte ind i banens
hoveder og panel, når den er hentet. Tiden står stille, og bagefter vises hovedmenuen; fremgangen
røres ikke.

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

Fremgangen (486 byte: løbende, og det, SAVE har gemt) skrives til `lemmings2.sav` (se "Fremgangen"
ovenfor). Uden datafiler ligger den kun i REU'en.

| REU | indhold |
|---|---|
| `0x000000` | banen (se nedenfor) |
| `0x080000` | titelmelodien (`music.bin`) |
| `0x098000` | lydeffekterne (64 × 512 byte, også i `music.bin`) |
| `0x100000` | `front.bin` |
| `0x0A0000` | slutmelodien |
| `0x0C0000` | øvebanernes figurbilleder (`oeve.bin`) |
| `0x5E0000`, `0x5E8000` | kernen og menuerne (med deres variable), som skiftes i RAM (`swap.S`, se [STAMMER.md](STAMMER.md), "RAM") |
| `0x5E3000`, `0x5E5000` | startstykket og effekterne |
| `0x5D0000` | det, bufferen dækker, mens der hentes (og det, scenernes sprites dækker) |
| `0x5EC000`, `0x5ED000` | indlæserens kode |
| `0x5EE000` | beskeden (`besked.c`) |
| `0x5C0000`-`0x5CAAFF` | kopi af det, et spil ændrer i banen: plan 4, jordens animation, poster, reb, dråber |
| `0x5CB000`, `0x5CC900`, `0x5CD100` | bitmap B og tekstskærmen under en besked; den læste fremgang |
| `0x5D3000`-`0x5DCBFF`, `0x5F2000`-`0x5FBFFF` | kopien, fortsat: objekterne, bitmap og farver |
| `0x5F0000` | fremgangen |
| `0xA00000`-`0xBFFFFF` | stammernes tolv melodier (`tunes.bin`, [MUSIK.md](MUSIK.md)): tre i hver 512 KB, på +0, +`0x2E000` og +`0x57000` |
| `0xC00000` | introen; senere slutningen eller talismanen ([INTRO.md](INTRO.md)) |

REU'ens adresse tæller i VICE (og den oprindelige REU) kun inden for 512 KB under en overførsel;
`c64-front.rs` lægger derfor intet hen over en grænse, og melodiernes pladser krydser ingen.
Der er plads fra slutningen af `front.bin` til `0x5AFFFF` (på `0x5B0000` ligger prøvernes
joysticktabel) og på `0x600000`-`0x9FFFFF`.

Med det samlede billede er desuden `0x600000` og resten af det ledige optaget af de pakkede baner;
`0x5B0000`-`0x600000` holdes fri (prøvernes joysticktabel og programmets egne pladser). Ledigt er dér
også enden af melodiernes pladser og `front.bin`s andet sæt, så spillet bruger altid de faste farver.

I `front.bin` ligger alt to gange (faste farver, egne paletter) efter et indeks; numrene står i
`c64-front.rs`. Kortets fire numre begynder på en hel side (256 byte).

Forskelle fra pc'en: siderne toner ikke ind og ud, og lemmingen på skamlen spiller fra sidens start
(pc'en tæller fra programmets start og viser derfor næsten altid kun det sidste billede).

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
| fire to gange hurtigt på nuke | | atombomben: alle får lunte, én pr. trin |
| | R | forfra; er nogen reddet, skal der to tryk til (`PRESS R AGAIN` i panelet) |
| | M eller RUN/STOP | slut banen nu: de reddede tæller, og resultatet vises |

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
eventuelt `vice/` (med `x64sc`, evt. i `bin/`). `--intro`, `--menu` og `--start N` (121-124 er
øvebanerne, når datamappen har dem) starter uden vindue; `--ntsc` kan stå efter. Introen
pakker programmet ud i REU'en på forhånd og sætter REU `$7F055` = `$49`. En valgt bane skrives i
`$7F053` (`$B5`, nummer; 255 = hovedmenuen; 120-123 er øvebanerne og begynder med valget af evner), og så
springes introen over. Fremgangen gemmes i
`l2data/lemmings2.sav`, og programmet holder en kopi i `%APPDATA%\lemmings2-c64` eller
`~/.local/share/lemmings2-c64`: den nyeste af de to bruges, så fremgangen overlever, at datamappen
skiftes ud. Et spil ad gangen (`l2data/l2c64.lock`). Prøvet under wine med Windows-udgaven
af SDL2VICE, i en mappe med mellemrum og danske bogstaver; ikke på en rigtig Windows.

### Prøver med styring

`./build.sh script` bygger en udgave, der læser joysticket fra en tabel i REU'en, og
`test/play.py` kører den i VICE og gemmer et skærmbillede. `test/data.py` gør det samme hele vejen
fra drev 8, som spilleren får det, og udskriver, hvor længe hver hentning varer.

`test/robust.py MAPPE [prøver] [baner]` fremkalder fejlene i skjulte VICE'er og gemmer
skærmbillederne: REU i alle størrelser, intet drev, manglende og halve filer, forkert udgave, drev,
der går i stå, fulde og skrivebeskyttede medier, genstart og banens slutning. VICE har intet Command
Interface: `sh build.sh uci` bygger spillet med et falsk (`test/uci-falsk.c`) til prøven `uci`. Hvad
firmwaren selv svarer ved fejl, er ikke prøvet på en rigtig maskine.

`test/oeve.py MAPPE` spiller øvebanerne gennem menuerne: valg af evner, bane, genstart og tilbage til
menuen, figurbilleder, der mangler, og en bane valgt af startprogrammet.

Hvad der ikke tegnes endnu, står i [STAMMER.md](STAMMER.md), "Mangler i spillet".
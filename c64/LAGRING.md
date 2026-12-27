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

`l2levels.pak` (60 MB) er de 120 banebilleder a 512 KB i forlængelse af hinanden. Ved hver banestart åbner spillet
filen, springer til bane * 512 KB og lader Ultimate hente banen direkte ind i REU'en (`uci.c`). Ingen pakning
og ingen kopiering. Uden Command Interface (fx i VICE) bruges det, der allerede ligger i REU'en.

1. `cargo run -p l2-sim --example c64-reu -- 120`, så `cargo run --release -p l2-sim --example c64-gfx`
   (begge kræver L2_DATA), derefter `python3 c64/pack.py`. `c64-reu` skriver filerne forfra, så kør
   altid `c64-gfx` efter den (`test/plan.sh` kalder `c64-reu`).
2. Læg `c64/build/l2levels.pak` i mappen `lemmings2/` eller `C64/lemmings2/` på SD-kort eller USB-stik
   (eller i `/Temp`).
3. Slå "Command Interface" til (menuen "C64 and Cartridge Settings"), sæt REU til mindst 512 KB.
4. Byg med `sh c64/build.sh` og start `c64/build/l2c64.prg`.

Prøver på maskinen: `C64U_HOST=<adresse> python3 c64/test/ucitest.py` (load til REU) og
`... c64/test/u64-play.py <mappe>` (starter spillet, vælger en bane og gemmer skærmbilleder).

Ikke gjort: gemte spil på SD/USB, cartridge-udgave, måling af loadtiden.

## Kilder

- https://1541u-documentation.readthedocs.io/en/latest/uci/ultimate_dos_target.html
- https://1541u-documentation.readthedocs.io/en/latest/uci/control_target.html
- https://1541u-documentation.readthedocs.io/en/latest/uci/software_iec_target.html
- https://1541u-documentation.readthedocs.io/en/latest/howto/mm_drive.html
- https://1541u-documentation.readthedocs.io/en/latest/howto/cartridges.html
- https://1541u-documentation.readthedocs.io/en/latest/quick_guide.html
- https://downloads.commodore-international.com/documentation/changelog-1.2.1.txt

Det samme i bredere form til andre spil: `bevy-retro/docs/C64-STORAGE.md`.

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

| joystick (port 2) | tastatur | gør |
|---|---|---|
| retning | cursortaster | flyt sigtekornet; mod skærmkanten scroller banen |
| fire på en lemming | RETURN | giv den valgte evne (rammen viser, hvem der rammes) |
| fire på panelet | 1-8 eller QWEASDZX | vælg evne |
| fire på pause / hurtig | mellemrum (pause) | |
| fire to gange på nuke | | giv op |
| | R / M | forfra / menu |

### Turbo

Sæt "Turbo Control" til "C64U Turbo Registers" (U64 Specific Settings). Spillet sætter selv
hastigheden under spil (`$D031`) og går ned på 1 MHz under indlæsning. Takten holdes af CIA2 på
12,5 trin i sekundet. Målt på C64 Ultimate 1.2.1 med 100 lemminger: fuld fart. Uden turbo (VICE,
1 MHz) sakker uret bagud, når mange lemminger er ude.

### Prøver med styring

`./build.sh script` bygger en udgave, der læser joysticket fra en tabel i REU'en, og
`test/play.py` kører den i VICE og gemmer et skærmbillede.

Mangler endnu: klap, udgang og andre figurer står stille; vifte og nuke-effekt findes ikke (nuke
giver bare op). Kun Classic-stammen kan spilles; de andre kan vælges og ses, men kernen mangler
deres evner og kender kun banebredden 82.

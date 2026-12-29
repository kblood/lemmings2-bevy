# Maskiner og udgaver

Status 28/12 2026. "Prøvet" betyder kørt af os; "dokumenteret" er leverandørens tekst.

## Ét program, to slags data

Der er ét `l2c64.prg`. Det ser selv, hvad maskinen kan:

- **Command Interface** (Ultimate): banerne hentes fra `l2levels.pak` på USB/SD, og fremgangen gemmes der.
- **Egen palet** (`$51` svarer): menu, kort og sider tegnes med billedsættet til egne farver, ellers
  med sættet til C64'ens faste 16.
- **Turbo**: spillet skriver til `$D031`. Maskiner uden registret mærker intet.
- **Uden Command Interface** (VICE): banerne hentes fra datamappen `l2data/` på drev 8.

Vi deler derfor ikke programmet i to. Forskellen er det, man henter: `.prg` + `.pak` + `.cfg` til
Ultimate, `.prg` + datamappen `l2data/` til VICE. Begge dele kræver 16 MB REU ([LAGRING.md](LAGRING.md)).

## Maskinerne

| Maskine | Data | Farver | Fart | Stand |
|---|---|---|---|---|
| C64 Ultimate | `.pak` fra USB | egen palet | turbo, op til 64 MHz | prøvet (1.2.1) |
| Ultimate 64 | `.pak` fra USB/SD | egen palet | turbo | ikke prøvet |
| Ultimate-II+ i en C64 | `.pak` fra USB | de faste 16 | 1 MHz | ikke prøvet |
| VICE | `l2data/` som drev 8 | de faste 16 | 1 MHz | prøvet; alle stammer kan vælges |
| MiSTer C64-kernen | REU-billede, valgt i menuen | de faste 16 | op til 4x | ikke prøvet |

MiSTer har ifølge [kernens README](https://github.com/MiSTer-devel/C64_MiSTer) REU på 16 MB,
indlæsning af `.reu`-filer og turbo op til 4x, enten "Smart mode" valgt i menuen eller C128-turbo,
som programmet selv kan styre. Vi skriver ikke det C128-register (`$D030`) endnu. Det er ikke
afklaret, hvordan vores REU-billede og fremgangen virker dér.

## Uden Command Interface: hvad der mangler

- Kun de 10 Classic-baner er med: banebillederne fylder 512 KB hver. Pakket fylder 100 baner målt
  6,6 MB ([LAGRING.md](LAGRING.md)), så alle 120 kan formentlig være i 16 MB, hvis spillet får en
  udpakker. Ikke prøvet.
- Ved 1 MHz sakker spillet bagud, når mange lemminger er ude: 15 % med 50 på Classic 1, op til halvdelen på tunge baner (STAMMER.md, "Hastighed").

## En almindelig C64

En C64 uden udvidelser, eller med en ægte REU, men uden noget der kan fylde den, kan ikke køre
spillet i dag. Vurderingerne her er skøn; ingen af vejene er prøvet.

| Vej | Hvad man får | Arbejde |
|---|---|---|
| Uden REU | Mindre eller enklere baner, grafik bygget af tegn, langt færre lemminger. Programmet fylder ca. 38 KB, og en banes billede med farver op til 40 KB | Meget stort: skærm og meget af motoren forfra |
| REU på 512 KB (1750) og diskette | Nogenlunde det nuværende spil, én bane ad gangen | Mellem: indlæser (helst hurtig), pakning, ny opdeling af hukommelsen. Menubillederne (3,5 MB) skal hentes skærm for skærm. Farten er stadig 1 MHz |
| Kassettefil (`.crt`) | Banerne i ROM, stadig med REU til skærmen | Udpakker; ikke undersøgt nærmere |

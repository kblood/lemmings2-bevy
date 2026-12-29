# Maskiner og udgaver

Status 29/12 2026. "Prøvet" betyder kørt af os på maskinen; "VICE" kørt i VICE sat op som
maskinen; "dokumenteret" er leverandørens tekst eller kildekode, som vi har læst.

## Ét program

Der er ét `l2c64.prg`. Alle maskiner skal have 16 MB REU. Programmet ser selv resten:

| Det ser efter | Hvordan | Så |
|---|---|---|
| Command Interface | `$DF1D` = `$C9` | data fra `l2levels.pak`, ellers fra mappen `l2data/`, på SD/USB; fremgangen samme sted |
| det samlede REU-billede | `L2PK` på REU `$600000` | alt ligger i REU'en; kun fremgangen går til drevet |
| ingen af delene | | data og fremgang fra `l2data/` på det drev, programmet kom fra (VICE) |
| egne farver | `$51` svarer | menu, kort og sider med egne farver, ellers de faste 16 |
| turbo | `$D031` og `$D030`, se nedenfor | fuld fart under spil, 1 MHz mod drev og Command Interface |

| Maskine | Filer | Fremgang | Farver | Fart | Stand |
|---|---|---|---|---|---|
| C64 Ultimate | `.prg` + `.pak` + `.cfg` | USB/SD | egne | op til 64 MHz | en tidligere udgave prøvet (1.2.1) |
| Ultimate 64, 64 Elite, Elite-II | samme | USB/SD | egne (nyere firmware) | op til 48/64 MHz | dokumenteret |
| Ultimate-II, II+, II+L i en C64 | samme | USB/SD | de faste 16 | 1 MHz | dokumenteret |
| MiSTer, C64-kernen | [mappen fra `samlet/`](#mister) | D64-diskette | de faste 16 | op til 4 MHz | VICE |
| VICE | `l2data/` som drev 8, eller som MiSTer | mappen / D64 | de faste 16 | 1 MHz | prøvet |
| C64 med anden 16 MB REU, der kan fyldes fra en fil | som MiSTer | rigtigt drev | de faste 16 | 1 MHz | ikke undersøgt |
| C64 med ægte REU (512 KB) eller uden | | | | | [kan ikke](#en-almindelig-c64) |

## MiSTer

Kernen har REU på 16 MB og kan lægge en `.reu`-fil ind fra menuen, men har ingen vej fra
programmet til SD-kortet ud over diskettebilleder (D64/G64/T64 som 1541, D81 som 1581). Alle
datafiler på D81 ville være 27 disketter, og med den almindelige KERNAL tager en bane minutter.
Derfor ligger **hele spillet i ét REU-billede**, og disketten bruges kun til fremgangen.

    L2_DATA=<mappen med spillet> sh c64/alt.sh mister     # alt forfra
    cd c64/samlet && cargo run --release                  # kun billedet, efter pack.py

Det sidste tager under et minut. Det skriver `c64/build/mister/`, en mappe, hvis indhold kopieres til roden af SD-kortet:

| Fil | |
|---|---|
| `games/C64/Lemmings2/lemmings2.reu` | 16 MB: hele spillet med intro, musik og alle baner |
| `games/C64/Lemmings2/lemmings2.prg` | programmet |
| `games/C64/Lemmings2/lemmings2.d64` | en tom diskette til fremgangen. Værktøjet rører ikke en, der findes; **skriv ikke din egen over med en ny, når du opdaterer** |
| `_Computer/Lemmings 2.mgl` | starter det hele fra MiSTers menu |

**Start med .mgl-filen:** vælg "Lemmings 2" under Computer. Filen lægger REU-billedet ind, sætter
disketten i drev 8 og kører programmet. Den beder også om de rigtige indstillinger (`<option>`), men
kun nyere udgaver af MiSTers hovedprogram forstår dem. Kommer beskeden "mangler datafilerne", så sæt dem
én gang i menuen (F12) og vælg "Save settings":

- Hardware → **REU: 16MB** (nødvendig; "REU wrap" er ligegyldig)
- **Turbo mode: C128** og **Turbo speed: 4x** (anbefales; spillet slår selv turboen fra og til).
  "Smart" virker formentlig også; dér styrer kernen farten selv.
- Hardware → Pot 1/2: Mouse, hvis der bruges mus (port 1). Joystick skal sidde i port 2
  ("Swap joysticks").

**I hånden:** sæt indstillingerne, "Load" `lemmings2.reu`, "Mount #8" `lemmings2.d64`, og "Load"
`lemmings2.prg` til sidst: den nulstiller C64'en, men REU'en beholder sit indhold. Efter en
nulstilling er det nok at hente `lemmings2.prg` igen.

Uden diskette kan spillet spilles, men fremgangen er væk, når kernen lukkes, og SAVE melder fejl. En
D81 kan bruges i stedet for D64.

**Hvad der er prøvet** (`test/samlet.py`: VICE med REU-billedet, ingen datamappe, ingen virtuelle drev,
fuld efterligning af 1541-II og 1581): menuer,
kort og intro vises; baner fra Classic, Polar og Sports hentes og spiller; SAVE skrives til disketten, også oven i en
fil, der findes, og læses igen efter en ny start (D64 og D81); uden diskettedrev spiller
det uden at gemme, og uden REU-billede kommer der en fejlbesked. Er drevet tomt eller disketten
skrivebeskyttet, melder SAVE fejl. Bliver C64'en nulstillet midt i en hentning, bruges et halvt
gemt fælles billede ikke næste gang (læst i koden, ikke prøvet). Værktøjet slutter desuden med at køre udpakkeren
selv på en lille efterlignet 6502 for alle baner og sammenligner med datamappen, byte for byte (`--tjek` alene).

**Ikke prøvet:** en rigtig MiSTer. Fra kernens kildekode ved vi: REU-filen skrives lige i REU'ens
hukommelse, en `.prg` nulstiller uden at røre den, og REU'en tæller som standard rundt inden for
512 KB (som VICE), hvad spillet altid har taget hensyn til. Rækkefølgen og pauserne i `.mgl`-filen,
farten med 4x og musen er uprøvede.

### Billedet

| REU | Indhold |
|---|---|
| som i [LAGRING.md](LAGRING.md) | titel- og slutmusik, stammernes musik, menuernes skærme, introen: udpakket på deres pladser |
| `$600000` | hoved, lister og udpakkeren `expand.s` (koden står i billedet, ikke i prg'en) |
| resten af det ledige | de 124 baner, pakket: 6,9 MB mod 15,1 MB i `l2data/` |
| en tom bank à 512 KB | stammens fælles billede, udpakket |

Banerne i en stamme har næsten alt fælles. Hver stamme har derfor ét fælles billede, og en bane er
forskellen fra det, pakket med et ZX0-lignende format (`samlet/src/pak.rs`).
Der er 0,5 MB ledigt, og én bank à 512 KB er givet til figurernes lister (nummeret står i `$6007FF`); bliver der for lidt, pakkes der hårdere (så tager det lidt
længere tid at pakke ud), og først da falder den tomme bank væk. En gruppe i `l2data/`, der deler plads med
en anden (slutningen på introens plads), lægges også pakket ned. Efter en nulstilling er introen derfor væk, til
billedet hentes igen, hvis slutningen har været vist. Nye baner og grupper kommer med af sig selv.

## Turbo

`turbo()` i `main.c` skriver to registre; `kio.s` sætter begge til 0, mens drevet bruges.

| Register | Hvor | Hvad spillet gør |
|---|---|---|
| `$D031` bit 0-3 | C64 Ultimate og Ultimate 64: "Turbo Control" på "... Turbo Registers" (sættes af `lemmings2.cfg`) | 15 under spil, 0 under hentning |
| `$D030` bit 0 | MiSTer: "Turbo mode: C128". Ultimate 64: "TurboEnable Bit" | 1 under spil, men kun hvis registret er der |

`$D030` er C128'ens register, og på en **rigtig C128** må det ikke slås til: ved 2 MHz viser VIC'en
intet billede. Spillet skriver derfor 0 og læser:

| Læst efter 0 | Maskine | |
|---|---|---|
| `$FF` | almindelig C64, VICE, andre indstillinger på Ultimate og MiSTer | findes ikke (målt i x64sc) |
| `$FC` | rigtig C128 i C64-tilstand | røres ikke (målt i x128) |
| `$FE` | MiSTer med C128-turbo (kildekoden) | slås til |

Hvad Ultimate 64 giver i de øverste bit med "TurboEnable Bit", står ikke i dokumentationen. Er det ikke
`$FE`, kører spillet dér ved 1 MHz; `lemmings2.cfg` vælger alligevel den anden indstilling.

## Ultimate 64 og Ultimate-II+

Sammenholdt med dokumentationen og firmwarens kildekode; ikke prøvet.

- **Command Interface** sidder samme sted (`$DF1C`-`$DF1F`, nyere firmware også `$DF1B`) og svarer
  `$C9` på dem alle. Det er slået fra som standard. Det dækker REU'ens sidste, ubrugte registre.
- **REU:** 16 MB kan vælges på dem alle; standarden er 2 MB og slået fra.
- **`lemmings2.cfg`** ved siden af programmet læses ved start af alle nyere udgaver (også II+) og sætter
  begge dele. Afsnit og linjer, maskinen ikke kender, springes over. "Turbo Control" har forskellige navne på C64
  Ultimate og Ultimate 64, så begge står i filen. Hjælper filen ikke, sættes de tre ting i menuen.
- **Turbo:** kun Ultimate 64 og C64 Ultimate. En Ultimate-II+ sidder i en rigtig C64 og kører 1 MHz.
- **Egne farver** (`$51`-`$54`) findes kun i Ultimate 64-familien; II+ svarer "unknown command", og spillet
  bruger de faste farver.
- **Uden pakken:** ligger det samlede REU-billede i REU'en ("REU Preload"), bruges det, også når Command
  Interface er til, men ingen filer findes. Fremgangen går så til drev 8.

## Uden Command Interface: hvad der mangler

Alle baner, musikken og introen er med, både fra `l2data/` og fra det samlede billede. Tilbage er:

- **Farten:** ved 1 MHz sakker spillet bagud, når mange lemminger er ude, mest på de tunge baner ([STAMMER.md](STAMMER.md), "Hastighed").
- **Ventetid** før en bane ved 1 MHz: ca. 10 s fra `l2data/` i VICE; fra det samlede billede
  10 s (Classic) til 18 s, første gang en stamme vælges, og derefter ca. det halve. Turbo gør begge dele kortere.
- **Egne farver** findes ikke uden for Ultimate 64-familien.

## En almindelig C64

En C64 uden udvidelser, eller med en ægte REU, men uden noget der kan fylde den, kan ikke køre
spillet i dag. Vurderingerne her er skøn; ingen af vejene er prøvet.

| Vej | Hvad man får | Arbejde |
|---|---|---|
| Uden REU | Mindre eller enklere baner, grafik bygget af tegn, langt færre lemminger. Programmet fylder ca. 38 KB, og en banes billede med farver op til 40 KB | Meget stort: skærm og meget af motoren forfra |
| REU på 512 KB (1750) og diskette | Nogenlunde det nuværende spil, én bane ad gangen | Mellem: hurtig indlæser og ny opdeling af hukommelsen. Pakningen findes: en bane er 40-60 KB plus stammens fælles 45-55 KB. Menubillederne (3,5 MB) skal hentes skærm for skærm. Farten er stadig 1 MHz |
| Kassettefil (`.crt`) | Banerne i ROM, stadig med REU til skærmen | Hele det pakkede spil er over de 4 MB, Ultimate angiver som størst; ikke undersøgt nærmere |

## Kilder

- MiSTer: https://github.com/MiSTer-devel/C64_MiSTer (`c64.sv`, `rtl/reu.v`, `rtl/fpga64_sid_iec.vhd`,
  `rtl/video_vicII_656x.vhd`), https://github.com/MiSTer-devel/Main_MiSTer (`mra_loader.cpp`: `.mgl`)
- Ultimate: https://1541u-documentation.readthedocs.io/en/latest/config/turbo_mode.html,
  https://1541u-documentation.readthedocs.io/en/latest/uci/control_target.html,
  https://github.com/GideonZ/1541ultimate (`c64.cc`, `u64_config.cc`, `configio.cc`)

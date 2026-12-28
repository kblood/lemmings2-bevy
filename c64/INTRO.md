# Introen

Status 28/12 2026. Introen fra spillet spiller på C64 før hovedmenuen. Alt laves ved byggetid ud
fra brugerens egen kopi (`L2_DATA`); hverken billeder, tekst, lyd eller koreografi ligger i repoet.
Prøvet i VICE (`x64sc`, uden vindue og lyd). **Ikke prøvet på en C64 Ultimate eller MiSTer.**

## Originalen

| del | hvad |
|---|---|
| `l2intro` | selvstændigt Amiga-program (20 KB, 68000), som indeholder koreografien, teksterne, lydsekvensen og tegnerutinerne |
| `Data/*` | dets billeder, figurer (`*bobs`), bevægelsestabeller (`*BCD`), skrift (`font`) og lydsamples (`set*`), alle RNC-pakkede |

- Skærm: lores 320 × 200, op til 5 bitplaner (32 farver af 4096), kobberliste til bitplanpegerne,
  blitter til figurerne, scroll med `BPLCON1` og toninger i farveregistrene. Ingen sprites og ingen
  linjetegning i det forløb, vi har kørt.
- Lyd: ingen musikfil. En lille sekvenser i programmet starter samples fra `set*`-filerne og sætter
  styrke og tonehøjde.
- Takt: PAL, programmet venter på billedet. Uden tryk varer det 9627 billeder (192,5 s) og slutter
  så selv. Filerne hentes i denne orden (billednummer): font 3, set1-9 9, titlebobs 67, natscenen
  232-847, stuen 1149-1354, skyen 1684-1894, landsbyen 4336-4448, talisman 4930-4995,
  `scene5BCD` 5649, `scene6BCD` 6565, `set8` 7639, `scene9BCD` 8376. Tidspunkterne er fra vores
  efterligning, som indlæser uden ventetid.

## PC-afkoderen (`c64/intro/`)

Programmet omskrives ikke: det **køres** i en lille efterligning (`src/amiga.rs`) med 68000 (craten
`m68k`), AmigaDOS- og Exec-kaldene, VBL- og lydafbrydelser, blitter og bitplaner. Hver ramme gemmes
skærmen, farverne og lydkaldene. `build.sh` lægger prøvebilleder i `c64/build/intro/`: `amiga*.png`
er originalen, `fast*.png` og `egen*.png` de to C64-udgaver på samme tidspunkter.

## Data til C64 (`intro.bin`)

- **Billeder:** hver 4. ramme (12,5 i sekundet), kun når noget har ændret sig. Multicolour, og hires i
  de tegnrækker, hvor det rammer bedre (dér står teksten). `$D016` skiftes undervejs ned ad skærmen.
- **To sæt:** de faste 16 farver (menuens farveregler) til alle maskiner, og et sæt med egne 16 farver
  pr. billede til maskiner, der svarer på palet-kommandoen (C64 Ultimate).
- **Ændringer:** kun de ændrede stykker af bitmap og skærm-RAM (mod den skjulte skærm) og ét
  sammenhængende stykke farve-RAM. Alt kopieres med REU-DMA, så 1 MHz er nok, og intet pakkes ud.
- **Lyd:** Paulas kanaler omsat til SID'ens tre stemmer pr. ramme (`src/sound.rs`): tonehøjde og
  styrke måles i det stykke af samplet, der spiller; uden tydelig tone bruges støj.

Formatet: et hoved på 256 byte (`L2IN`, afspillerens længde, sted og længde for lyd, faste farver og
egne farver), afspilleren og de tre strømme. Se `src/encode.rs` og `file()` i `src/main.rs`.

| | byte |
|---|---|
| billeder, faste farver | 2,65 MB (1591 billeder) |
| billeder, egne farver | 3,29 MB (1449 billeder) |
| lyd | 82 KB |
| `intro.bin` | 6,0 MB |

## Afspilleren

`player.c` er et selvstændigt stykke kode på `$9000` med Command Interface-koden på `$C800` og
variabler på `$CC00`. Områderne er stammernes overlay, som først hentes ved banestart. I PRG'en
ligger kun `load.c` og ét kald i `main.c`; PRG'en er lige så stor som før (38292 byte).

Fire (begge porte), venstre museknap, RETURN eller mellemrum springer over. En knap, der allerede
holdes ved start, skal slippes først. Uden `intro.bin` sker der ingenting.

| hvor | hvad |
|---|---|
| `l2levels.pak` `0x4040000` | `intro.bin`, 4 MB efter skærmbillederne (`pack.py`) |
| REU `$C00000` | hoved, afspiller, lyd og det valgte billedsæt |
| `$8C00`/`$A000`, `$C000`/`$E000` | skærm og bitmap, to buffere |

På Ultimate henter afspilleren selv lyd og billedsæt fra pakken. Pakken vokser fra 63 til 70 MB.

## Sådan bygges og prøves den

    L2_DATA=<mappen med spillet> sh c64/intro/build.sh    # afspiller + build/intro.bin
    sh c64/build.sh && python3 c64/pack.py
    sh c64/intro/test.sh                                  # skærmbilleder i build/intro/vice

I VICE uden test-scriptet: `python3 c64/image.py 0 ud.reu --intro`. Uden `--intro` (og i `vice.sh`)
opfører alt sig som før.

## Ikke afklaret eller ikke prøvet

- **C64 Ultimate:** hentning fra pakken, egne paletter, tiden det tager at hente 2,7-3,3 MB, og
  skiftet mellem hires og multicolour på rigtig hardware. Sættet med egne farver er kun set på pc'en.
- **Logoet i begyndelsen:** nogle skærmbilleder, mens det glider ind, har en vandret stribe eller
  farvede firkanter. De afkodede data ser rene ud dér. Om det kun er VICE's skærmbillede, der blander
  to billeder, eller et skift der kommer for sent, er ikke afgjort.
- **Imod originalen:** efterligningen er ikke cyklusnøjagtig (blitterens tid er skønnet), og vi har
  ikke sammenlignet med en rigtig Amiga eller en fuld emulator. Scener, hvor en rigtig Amiga ikke
  kan følge med, kan derfor have et lidt andet tempo. Diskettens ventetider er ikke med.
- **Lyden** er ikke hørt af nogen: den er kun regnet. Om SID-udgaven minder om originalen, skal
  afgøres med ørerne. Fire Amiga-kanaler bliver til tre stemmer.
- **Toninger** med de faste farver sker i spring.
- **NTSC:** kører, men billederne er beregnet til PAL-takt; hver sjette ramme tælles ikke.
- Anden handling ved tryk i originalen end at afslutte, og hvad der sker, når introen kaldes fra
  spillets hovedprogram, er ikke undersøgt.

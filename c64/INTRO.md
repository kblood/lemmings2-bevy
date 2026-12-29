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
  de tegnrækker med skrift, hvor det rammer bedre. `$D016` skiftes undervejs ned ad skærmen.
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
| billeder, faste farver | 2,82 MB (1598 billeder) |
| billeder, egne farver | 3,69 MB (1423 billeder) |
| lyd | 82 KB |
| `intro.bin` | 6,6 MB |

## Omregningen til C64 (`src/convert.rs`)

Fremgangsmåden er menuens (`c64-front.rs`): hvert kildepunkt vejes efter kanter og mørke omrids,
et bredt punkt prises på begge de punkter, det dækker, og alle sæt af tre farver prøves i hver
celle. Baggrunden vælges efter samme sum. Forrige billedes farver og tilstand beholdes, når de er
næsten lige så gode, så der flimrer mindre.

Med de faste farver løftes mørke farver lidt (gamma 0,9), og kun stærke farver får forstærket
kuløren og straffes for en anden kulørtone; ellers bliver hvide og grå flader blå og grønne.
Tallene er valgt ved at se på prøvebilleder (`L2_INTRO_BILLEDER=300,900` giver dem i fuld
størrelse). En tegnrække må kun blive hires, når mindst tre celler har skrift (lyse, skarpe
punkter); ellers gav rækkerne med to farver pr. celle striber og blokke.

Svagheder med de faste farver: C64 har ingen klar orange, så talismanen bliver brun og rosa med
gult; logoets røde bliver lyserødt (mørkerødt kan ikke ses på det blå); meget mørke scener taber
de fine toner.

## Afspilleren

`player.c` er et selvstændigt stykke kode på `$9000` med Command Interface-koden på `$C800` og
variabler på `$CC00`. Skiftene mellem hires og multicolour sker i en rasterafbrydelse, som kommer
4 linjer før skiftet og venter resten (en DMA kan forsinke den); programmets egen afbrydelse
lægges tilbage, når introen slutter. Stykkerne til skærmen kopieres af en maskinkodeløkke, som
lader REU'en selv tælle sin adresse op (~80 cykler pr. stykke mod ~700 i C, som fik billederne til
at sakke bagud for lyden). Områderne er stammernes overlay, som først hentes ved banestart. I PRG'en
ligger kun `load.c` og ét kald i `main.c`; PRG'en er lige så stor som før (38292 byte).

Fire (begge porte), venstre museknap, RETURN eller mellemrum springer over. En knap, der allerede
holdes ved start, skal slippes først. Uden `intro.bin` sker der ingenting.

| hvor | hvad |
|---|---|
| `l2levels.pak` `0x4040000` | `intro.bin`, 4 MB efter skærmbillederne (`pack.py`) |
| `l2data/60/300*`-`302*` | det samme, pakket: hoved og lyd, faste farver, egne farver |
| REU `$C00000` | hoved, afspiller, lyd og det valgte billedsæt |
| `$8C00`/`$A000`, `$C000`/`$E000` | skærm og bitmap, to buffere |

Spillets indlæser henter lyd og billedsæt, før afspilleren startes ([LAGRING.md](LAGRING.md)). I VICE
tager det knap to minutter, så startprogrammet og `vice.sh` lægger de faste farver i REU'en på
forhånd (REU `$7F055` = `$49`). Pakken vokser fra 63 til 70 MB.

## Sådan bygges og prøves den

    L2_DATA=<mappen med spillet> sh c64/intro/build.sh    # afspiller + build/intro.bin
    sh c64/build.sh && python3 c64/pack.py
    sh c64/intro/test.sh                                  # skærmbilleder i build/intro/vice

Alle rammer kan kontrolleres mod data (i `c64`, efter `L2_INTRO_DUMP=1 sh intro/build.sh`):

    python3 image.py 0 ud.reu --intro
    python3 intro/ramme.py ud.reu rammer 0 10000          # hver ramme fra VICE, gennem monitoren
    python3 intro/tjek.py rammer build/intro/fast.dump    # hvilke afviger, og hvor (kræver PIL)

I VICE: `sh c64/vice.sh` spiller introen og derefter hovedmenuen.

## Ikke afklaret eller ikke prøvet

- **C64 Ultimate:** hentning fra pakken (1,3 s) og egne farver virker (29/12), men kun de første
  billeder er set; hele forløbet og skiftet mellem hires og multicolour er ikke gennemgået på maskinen.
- **Imod originalen:** efterligningen er ikke cyklusnøjagtig (blitterens tid er skønnet), og vi har
  ikke sammenlignet med en rigtig Amiga eller en fuld emulator. Scener, hvor en rigtig Amiga ikke
  kan følge med, kan derfor have et lidt andet tempo. Diskettens ventetider er ikke med.
- **Lyden** er ikke hørt af nogen: den er kun regnet. Om SID-udgaven minder om originalen, skal
  afgøres med ørerne. Fire Amiga-kanaler bliver til tre stemmer.
- **Toninger** med de faste farver sker i spring.
- **NTSC:** kører, men billederne er beregnet til PAL-takt; hver sjette ramme tælles ikke.
- Anden handling ved tryk i originalen end at afslutte, og hvad der sker, når introen kaldes fra
  spillets hovedprogram, er ikke undersøgt.

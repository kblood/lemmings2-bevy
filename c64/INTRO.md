# Introen, talismanen og slutningen

Status 29/12 2026. Introen fra spillet spiller på C64 før hovedmenuen, talismanen vises efter
"Award me!", og når alle 120 baner er klaret, kommer slutningen eller originalens besked. Alt laves ved byggetid ud
fra brugerens egen kopi (`L2_DATA`); hverken billeder, tekst, lyd eller koreografi ligger i repoet.
Prøvet i VICE (`x64sc`, uden vindue og lyd). På en C64 Ultimate er kun de første 20 sekunder set, uden lyd; ikke prøvet på MiSTer.

## Introen i originalen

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
variabler på `$CE14`. Skiftene mellem hires og multicolour sker i en rasterafbrydelse, som kommer
4 linjer før skiftet og venter resten (en DMA kan forsinke den); programmets egen afbrydelse
lægges tilbage, når introen slutter. Stykkerne til skærmen kopieres af en maskinkodeløkke, som
lader REU'en selv tælle sin adresse op (~80 cykler pr. stykke mod ~700 i C, som fik billederne til
at sakke bagud for lyden). Områderne er stammernes overlay, som først hentes ved banestart. I PRG'en
ligger kun `load.c` (i startstykket, se STAMMER.md, "RAM") og ét kald i `main.c`.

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

## Talismanen ("Award me!")

### I originalen (`$dc2e`, `$16e0e`)

Knappen kommer på resultatsiden, når stammens ti baner alle har reddet nogen. Grunden er
`graphics/TalBack.dat`, de tolv stykker `graphics/talisman.dat`. Et stykke får det dårligste metal
blandt stammens ti baner (`$170ac`). De andre færdige stammers stykker toner frem fra sort et for et
(16 trin à 2 billeder, lyd `$36`-`$38` efter metallet, 52 billeders pause). Så flyver stammens eget
ind fra kanten: 81 skridt à 2 billeder ad en ret linje (`$17112`), og lyden for metallet kommer, når
det er på plads. Et klik fører til kortet.

Er alle tolv stammer færdige, tager kortet ikke mod klik, og efter 150 billeder afgøres resten
(`$1721c`): slutningen, hvis alle 120 baner har mindst 30 reddede og guld, ellers en side med sten og
en besked (`$1777c`).

### På C64

Billedet afhænger af, hvad der er vundet (4 tilstande i 12 stykker), så det samles på maskinen.
`src/award.rs` kører originalens scene, måler hvert stykkes punkter ud af skærmen, og laver for hver
tegncelle en færdig multicolour-celle for alt, der kan stå i den: ingen, bronze, sølv, guld og tre
toningstrin for hvert metal, gange tilstandene hos de højst to andre stykker, der deler cellen. Et
helt billede omsat på én gang giver de samme byte, og punkterne før omregningen er originalens
(begge dele kontrolleres ved bygningen).

`award.c` viser det: stykket tegnes i den skjulte skærm, skærmen skifter under billedet, og
farve-RAM'en følger med, før næste billede begynder. Det indfløjne er 6-13 multicolour-sprites med
tre farver pr. metal; med flere end otte bruges de øverste igen længere nede. Vejen er regnet ud på
forhånd med originalens tal, også hvilke sprites der er uden for billedet.

Et tryk undervejs går lige til den færdige talisman; det næste går videre. Beskeden er et stillbillede.

## Slutningen

### I originalen (`$1721c`)

`endseq.dat` er en IFF ANIM: 320 × 200 i HAM6, 100 ændringer (op 5) à ca. 5 billeder. Venstre halvdel
er filmen (ballonen letter fra øen), højre halvdel er tekst fra programmet. Vinduet åbner fra
midten (100 billeder, `DIWSTRT`/`DIWSTOP`), melodien `endtune` starter, når det er helt åbent, og
efter filmen følger 20 sider tekst, som hver venter på et klik. Så lukker vinduet, og musikken stopper.

### På C64

`src/slut.rs` starter selve spillet (`Lemmings2`) i efterligningen, skriver 120 vundne baner i dets
hukommelse, kalder "Award me!" og klikker sig igennem; alt, hvad skærmen viser fra `$1721c`, gemmes.
Efterligningen kan derfor nu også HAM6, vinduets øverste og nederste linje og spillets
disketterutine (`$118f0`, erstattet med filen fra mappen). Kopibeskyttelsens spørgsmål køres ikke:
der hoppes fra det punkt, hvor spillet er startet (`$8c`).

- **Filmen** spilles af introens afspiller, én gang i samme tempo (163 billeder), i multicolour med faste
  skakmønstre (`src/dither.rs`): en celle afhænger kun af sit eget indhold, så det, der står stille,
  flimrer ikke.
- **Teksten** er hires-sprites oven på højre halvdel: syv sprites ved siden af hinanden, højst otte
  bånd ned ad skærmen, skiftet i en rasterafbrydelse. Den er læst ud af originalens skærm, så skrift og plads
  er dens. "Click Left Button" ligger i bitmappen, i de to nederste rækker, som er hires. Mens
  vinduet åbner og lukker, er teksten del af det bevægede billede.
- **Musikken** er slutmelodien fra `music.bin` ([MUSIK.md](MUSIK.md)); den begynder forfra, når den er slut.

Et tryk under filmen går til første side, og på siderne til den næste. RUN/STOP, eller knappen holdt nede
et sekund, forlader slutningen (og talismanen). Bagefter vises stammekortet. Springet fra filmen giver op til
otte sorte rammer, når siden skal ind i den skærm, der vises.

### Formatet

`slut.bin` og `award.bin` har introens hoved og afspiller, men billederne ligger altid på `$10000`.
Byte 32 siger, hvad der ligger i REU'en: 0 introen, 8 slutningen, `$10` talismanen. Slutningens hoved
har også melodiens start (33) og stedet, et tryk springer til (36-39 faste farver, 40-43 egne).
Talismanens data er beskrevet øverst i `src/award.rs`.

| hvor | hvad |
|---|---|
| `l2levels.pak` `0x4A80000`, `0x4C00000` | slutningen og talismanen: 512 KB til hoved og afspiller, 512 KB til de faste farver, 512 KB til de egne |
| `l2data/61/308*`-`30a*`, `62/310*`-`312*` | det samme, pakket |
| REU `$C00000` | den scene, der spilles, på introens plads (højst 0,5 MB) |
| REU `$5D0000`-`$5D187F` | det, spritene dækker (`$8000`-`$887F`, `$D000`-`$DFFF`), mens scenen kører |

Scenerne hentes først, når de skal vises: fra drev 8 i VICE 14 s hver. `front.c` husker kun, hvilken der er på vej; afspilleren selv regner
metallerne ud af fremgangen i REU'en og svarer, om alt er klaret. Hovedet hentes sidst og slettes først, så en
afbrudt hentning aldrig tages for en scene. Mangler filerne, vises kortet (prøvet: `scene.py --uden award|slut`).

Afspillerne venter med at vende tilbage, til knapper og RUN/STOP er sluppet: ellers går menuen videre med det
samme tryk, og RUN/STOP afbryder KERNAL's hentning af kortet. De sætter også SID'ens styrke til 15 igen,
for programmet sætter den kun ved start (uden det var menuerne tavse efter introen).

### Afvigelser fra originalen, og hvad der er valgt

- Efter slutningen vises stammekortet; originalen går til hovedmenuen.
- Originalen venter 41 billeder efter hvert klik på siderne; det gør C64'en ikke. RUN/STOP, det
  lange tryk og springet i filmen er tilføjet. Musens pil vises ikke i scenerne.
- Stykkerne toner i fire trin à otte billeder i stedet for 16 à to. Lyden på kortet, 70 billeder før
  slutningen (`$39`), er ikke med.
- De tre lyde er originalens samples omsat til SID som introens (tonehøjde og styrke). Ingen har hørt dem.
- Metallernes faste farver er valgt i hånden (bronze brun/orange/lyserød, sølv gråt, guld brun/orange/gul),
  og beskedens sten er grå. De egne 16 farver deles
  af de tre metaller og beskeden, så bronze og guld ligger tæt på hinanden.
- Filmens gradvise HAM-farver bliver til skakmønstre; himlen er lidt mere rosa end originalen.

## Sådan bygges og prøves det

    L2_DATA=<mappen med spillet> sh c64/intro/build.sh    # afspillere, intro.bin, slut.bin, award.bin
    sh c64/build.sh && python3 c64/pack.py
    sh c64/intro/test.sh                                  # introen: skærmbilleder i build/intro/vice

(`intro/build.sh slut` bygger kun den ene.) Alle rammer kan kontrolleres mod data (i `c64`, efter
`L2_INTRO_DUMP=1 sh intro/build.sh`; kræver PIL):

    python3 image.py 0 ud.reu --intro
    python3 intro/ramme.py ud.reu rammer 0 10000          # hver ramme fra VICE, gennem monitoren
    python3 intro/tjek.py rammer build/intro/fast.dump    # hvilke afviger, og hvor
    python3 intro/scene.py ud --guld                      # resultatside, talisman, kort, slutning, kort
    python3 intro/scenetjek.py ud --guld
    python3 intro/tjek.py ud build/intro/slut-fast.dump 'slut-*'
    python3 intro/scene.py ud --stamme 5                  # blandede metaller og beskeden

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
- **NTSC:** hver sjette ramme tælles ikke. Målt i VICE: 20510 cykler pr. tick mod PAL's 19656, altså
  20,05 ms mod 19,95 ms (0,5 % langsommere). Alle rammer af introen er rigtige også dér. Talismanen taber
  ca. 25 rammer af 1330 på NTSC (20850 cykler pr. tick, 2 % langsommere), når celler sættes ind.
- **Slutningen og talismanen** er kun set med de faste farver i VICE; af det egne sæt er alle
  rammer rigtige i VICE (lagt på de faste farvers plads), men selve paletskiftet er ikke prøvet. De er ikke prøvet på en C64 Ultimate, og pakkens to pladser er kun kontrolleret som fil.
  I prøven kaldes `front_result` fra monitoren i stedet for at spille en stammes sidste bane færdig.
- Anden handling ved tryk i originalen end at afslutte, og hvad der sker, når introen kaldes fra
  spillets hovedprogram, er ikke undersøgt.

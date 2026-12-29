# Musik og lydeffekter på C64

Status 29/12 2026: alle 14 melodier er med i spillet: titlen (`Maintune`), slutmelodien (`endtune`)
og de tolv stammers, hver i fuld længde og med originalens gentagelse, og alle spillets lydeffekter. Filerne laves af
`c64/alt.sh` sammen med resten. Hvilke registre der skrives,
er prøvet i VICE, og effekterne er optaget og målt mod originalen. **Ingen har hørt melodierne eller effekterne i spillet**: målingerne
siger, at tone, styrke og længde passer, ikke at det lyder godt. Intet af det her er prøvet på en C64 Ultimate.

## I spillet

`cargo run --release -- reu` i `c64/musik/` skriver to filer, begge med 16 byte pr. billede:

| fil | indhold | i REU'en | i `l2levels.pak` |
|---|---|---|---|
| `build/music.bin` (256 KB) | titlen på 0, lydeffekterne på +$18000, slutmelodien på +$20000 | `$80000` | efter banerne |
| `build/tunes.bin` (2 MB) | de tolv stammer, tre i hver 512 KB: på +0 (188 KB), +$2E000 og +$57000 (168 KB hver) | `$A00000` | `0x4840000` |

En melodi er `L2TU`, u16 antal billeder, u16 billedet, den fortsætter fra efter det sidste, og
registrene fra +16. Ingen krydser en 512 KB-grænse. Pladserne står i `tune_slot` (`main.c`, også
brugt af `load.c`), `TUNES` (`pack.py`) og `SLOTS` (`musik/src/main.rs`). Titlen hentes ved start,
stammens nummer med banen og slutmelodien, når den skal bruges (i mappen `l2data/` er de egne
grupper, [LAGRING.md](LAGRING.md)). En bane spiller sin stammes nummer (banens nummer / 10, samme stil
som pc'en bruger). `irq.s` spiller ét billede pr. rasterafbrydelse fra en ring på 64 billeder, som
hovedløkken fylder fra REU'en. Tempoet holder derfor, også når spillet har travlt. Lydeffekterne
låner stemme 3. En banes melodi begynder i trin 45 som på pc'en, efter "let's go" og klappen.

**NTSC** har 60 billeder i sekundet, så hvert sjette springes over (musik og effekter); tempoet er da
det samme som på PAL. Tonerne er 3,8 % (0,65 halvtone) højere, fordi chippens ur er hurtigere; det er
ikke rettet.

**N** slår musikken fra og til (den står stille imens), **K** effekterne (L låser lodret scroll). Pc'en bruger M til musikken, men
M er menuen her, og pc'en har intet valg for effekterne. Virker også i menuerne: tasterne kommer som handlinger i trykkøen (`next_event` i `main.c`). `music_off` og
`snd_off` (irq.s) er til andre, der vil vise eller ændre valget.

### Slutmelodien

Originalen henter `endtune` ét sted, sammen med `endseq.dat` (programmet på `$1721c`): når alle 120
baner har mindst 30 reddede og guld. C64'en gør det samme: slutningens afspiller ([INTRO.md](INTRO.md))
spiller den fra REU'en, forfra når den er slut, og i PAL-tempo også på NTSC.

### Gentagelsen

Et modul gentager ikke altid alt: circus skifter tempo undervejs, så begyndelsen
spilles anderledes anden gang (229 s med, de sidste 132 s i ring), og beach, outdoor og shadow har en begyndelse på 5-6 s, der
ikke kommer igen. Værktøjet afspiller derfor modulet tre omgange, finder det første sted, hvorfra
alle kanaler gentager sig præcist, og tager alt til og med første gang, det er tilbage. Selve
springet lægges op til ti sekunder senere, dér hvor de tre stemmers lydstyrkekurver er ens de to
steder, så intet klikker eller bliver hængende.

| melodi | ny i sekunder | fortsætter fra | melodi | ny i sekunder | fortsætter fra |
|---|---|---|---|---|---|
| titlen | 117,4 | 0,3 | highland | 131,3 | 0,1 |
| slutmelodien | 76,3 | 0 | medieval | 134,7 | 0,2 |
| classic | 163,2 | 0 | outdoor | 165,4 | 6,4 |
| beach | 181,7 | 6,1 | polar | 124,4 | 0 |
| cavelem | 181,9 | 0,1 | shadow | 153,7 | 5,3 |
| circus | 229,1 | 97,0 | space | 129,3 | 0,4 |
| egyptian | 134,1 | 0 | sports | 169,6 | 0 |

### Prøve

    sh c64/build.sh script
    python3 c64/test/musik.py --bane 10 --sekunder 215 400:f 420:-     # titlen, derefter beach hele vejen rundt
    python3 c64/test/musik.py --bane 110 --mappe --sekunder 60 700:f 720:-     # det samme, hentet fra l2data

`test/musik.py` logger hver skrivning til SID'en (`-sounddev dump`, uden vindue og lyd) og følger
stemme 1 og 2 billede for billede i `music.bin` og `tunes.bin`, også gennem springet. Målt 29/12:
titlen og alle tolv stammers numre gik hele vejen rundt uden ét forkert billede, og springet kom
ét billede efter det forrige. Sports og circus er også spillet fra datamappen. Slutmelodien gik rundt på
titlens plads (`music.bin` med halvdelene byttet om; samme kode). I slutningen ser
`intro/scene.py --guld --rundt` efter, at billederne er dem i `music.bin`, også forfra.
Pakkens indhold er sammenlignet med de steder, `load.c` læser; den er ikke prøvet på maskinen.

## Lydeffekterne

Spillets egne samples (`l2-data` `sfx.rs`, 54 lyde) er omsat til én SID-stemme på 50 billeder i sekundet.

**Data.** `musik/src/effekter.rs` laver 64 pladser a 512 byte (nummer × 512) på +$18000 i `music.bin`,
altså REU `$98000`. Et billede er 4 byte: tone lo/hi, kontrol (bølgeform og gate; bit 1-3 er pulsens halve
bredde) og AD/SR som i musikken. Kontrol 0 slutter. For hver effekt laves 17 bud: optagelsens egen tone og styrke
pr. billede med trekant, savtak eller tre pulsbredder og støj, hvor tonen er utydelig (tre grænser), ren
støj, og `retro-c64-sound`s analyse. Det bud, der ligger tættest på originalen, vælges, med et tillæg for
billeder, hvor tonen er mere end tre halvtoner forkert.

**Hændelser.** `snd` (tribe.s; A = pc'ens nummer, bevarer X og Y) lægger nummeret i en kø på 8. Kernen og
overlayene kalder den, hvor `l2-sim` kalder `sound()`; `load_anim` klarer tilstandene (udgang, plask, fald,
brand, svimmel), og `snd_own` er evnens egen lyd ved tildeling (ellers 13). Panelet siger 5, menuerne `$34`,
snyd 12 og medaljerne `$36`-`$38` (`asm/snd.h`). En ny evne skal altså selv kalde `lda #nr; jsr snd`.

**Afspilleren** (irq.s). `snd_pump` i hovedløkken tager den nyeste i køen og henter 64 billeder til en ring
under I/O, og flere, mens den spiller. Afbrydelsen skriver ét billede ad gangen på stemme 3 og giver den tilbage
til musikken bagefter. Som på pc'en er der én effekt ad gangen, og en ny afbryder den gamle; dog tager
smålydene (panel, stål, evne givet, byggerens sidste klodser, menuklik) ikke de første 10 billeder (0,2 s) fra
en anden.

**Sådan prøves det:**

    LYDE=1 python3 c64/test/paritet.py 16 118 --mus     # samme numre i samme trin som pc'en
    sh c64/test/lyd.sh                                  # optager alle effekter i VICE og måler dem
    python3 c64/test/musik.py --bane 20 --sekunder 40   # hvilke effekter og melodier spillet spiller
    cd c64/musik && cargo run --release -- effekter [mappe]   # bud og mål; mappe: wav-filer at høre
    cargo run --release -- lyd                          # kun effekterne forfra i music.bin

Målt 29/12 i VICE (`test/lyd.sh`, reSID 8580, alle 54 effekter gennem spillets afspiller, mod originalens samples):

- Tonen: medianen højst 0,6 halvtone forkert i de billeder, hvor originalen har en tydelig tone. Undtaget er `$2a`
  (kontakten), der kun har fire sådanne billeder.
- Styrkens forløb: korrelation 0,70-1,00.
- Længden passer for 53. `$36` måles til 0,74 s mod 0,94 s: halen er under målingens grænse på 5 %.

Paritet på 31 baner (400-3040 trin): samme lyde i samme trin som pc'en. De sjældne er prøvet for sig: `$20`
(fælden på bane 17 og 19) med et script på bane 19, og `$33` og `$30` (bålet på bane 6, bane 109 og 110) med
indgangen flyttet hen over dem i både pc og C64 (en midlertidig ændring af prøven). Bålet på bane 6 og 7 manglede helt i kernen indtil da. I spillet selv
(bane 20, PAL og NTSC) kom menuklik, "let's go", klap og udgang med de rette registre, melodien begyndte efter dem,
og en effekt varede 0,45-0,47 s på NTSC mod 0,46 s på PAL.

## Udgangspunktet

Lemmings 2's melodier er OctaMED-moduler (MMD0): fire kanaler, der spiller samplede instrumenter.
`l2-data` læser dem (`mmd.rs`; hent med `load`, filerne er pakkede). Classic-melodien er 54 KB og
163 s lang.

## Løsningen: omsæt noderne, ikke lyden

Modulet ved, hvilke noder der spilles. Det bruges direkte i stedet for at analysere den færdige lyd:

1. For hvert instrument (`instr.rs`) findes grundtonen i samplet (selvkorrelation), og den af SID'ens
   bølgeformer, der ligner mest: trekant, savtak eller puls. Tonen efterprøves i spektret: et skarpt
   anslag trak cavelems hovedinstrument næsten en halvtone op. To slags er noget andet:
   - *Akkorder:* flere samples indeholder to eller tre toner (F-A-D). Selvkorrelationen finder kun
     deres fælles periode, en til tre oktaver for dybt. De spilles som arpeggio, en tone pr. billede.
     Under omkring 120 Hz (i samplets grundtempo) er det en stortromme og ikke en akkord.
   - *Slagtøj* uden en tydelig tone ses billede for billede: er det mest under 250 Hz, er det en
     trekant med den faldende tone (stortromme), ellers støj med samme tyngdepunkt som samplet.
2. Modulet afspilles et skridt pr. PAL-billede (50,12 i sekundet). Hver kanal giver tonehøjde og
   styrke (instrumentets styrke lige der gange nodens lydstyrke), rettet for, at en puls er kraftigere
   end en trekant.
3. SID'en har tre stemmer mod Amigaens fire kanaler. De tre vigtigste vælges: de kraftigste, men et
   nyt anslag tæller op til tre gange så meget, den, der allerede har en stemme, 1,3 gange, og to
   kanaler med samme tone får kun én. En kanal bliver på sin stemme, så længe den er med. En stemme,
   der klinger ud, beholder sin tone.
4. De tre kurver gives til `retro-c64-sound` (bevy-retro, `c64/sound`), som laver SID-registrene.

### Er noderne med?

`cargo run --release -- proev` læser de to filer og sammenligner dem med modulerne (`ALT=1` viser
også hvert instrument). En node er *med*, når en stemme i mindst fire femtedele af dens første 25
billeder har den rigtige tone og er åben; *delvis* mindst en tredjedel. *Toner* er korrelationen
mellem originalens lyd og en efterligning af SID'en over 60 halvtoner (rigtig oktav kræves), hele
melodien igennem, 1 = ens.

| melodi | før: noder med | toner | nu: noder med | toner |
|---|---|---|---|---|
| titlen | 1269 af 2171 | 0,549 | 1732 af 2177 | 0,567 |
| slutmelodien | 557 af 1589 | 0,548 | 1380 af 1598 | 0,704 |
| classic | 1654 af 2063 | 0,676 | 2614 af 2617 | 0,724 |
| beach | 669 af 1468 | 0,394 | 2235 af 2235 | 0,505 |
| cavelem | 1313 af 1595 | 0,410 | 2452 af 2462 | 0,493 |
| circus | 504 af 1129 | 0,430 | 1907 af 1907 | 0,584 |
| egyptian | 969 af 1973 | 0,482 | 2224 af 2254 | 0,549 |
| highland | 979 af 1976 | 0,715 | 2160 af 2164 | 0,788 |
| medieval | 671 af 1147 | 0,626 | 1318 af 1318 | 0,824 |
| outdoor | 988 af 1572 | 0,593 | 2225 af 2225 | 0,579 |
| polar | 1067 af 1822 | 0,607 | 1969 af 1969 | 0,618 |
| shadow | 464 af 1478 | 0,633 | 1913 af 1913 | 0,694 |
| space | 742 af 1241 | 0,880 | 1286 af 1341 | 0,892 |
| sports | 707 af 1535 | 0,543 | 2120 af 2171 | 0,652 |

De gamle filers noder er talt efter de nye instrumenter, så deres stortrommer (der var susen) og
akkorder (der var en for dyb tone) tæller som væk. *Med* måler værktøjet efter dets egne
instrumenter: en forkert grundtone ses der ikke, kun i *toner*. Derfor er hvert instruments tone
også holdt op mod toppene i samplets spektrum (29/12). De ti, cavelem mangler, er næsten uhørlige
anslag (styrke 0,06). Det, der stadig mangler, er næsten kun i titlen
og slutmelodien, hvor alle fire kanaler spiller samtidig. Tallene siger, at tonerne er rigtige, ikke
at det lyder godt; det skal nogen høre.

Prøvet og forkastet: at lade værktøjet gætte tre toner ud fra den færdige lyd. Det giver et lavere
målt afstandstal (3,9 mod 6,6), men lyder meget dårligt. Tallet kan ikke bruges til at vælge.

## Sådan laves filen

    cd c64/musik
    L2_DATA=<mappen med spillet> cargo run --release -- classic/tune ../build/musik 30

`cargo run --release -- reu` laver alle fjorten til spillet på under et minut.

Kræver bevy-retro ved siden af dette repo. Argumenter: melodi, mappe, sekunder i `.sid`-filen (højst 60).
I mappen ligger `tune.sid` (åbnes i en SID-afspiller, fx `vsid`; PAL, 8580, kører i ring),
`sid.wav` (værktøjets eget gæt på lyden) og `original.wav`. Filerne er spillets musik og må
**ikke** i git.

Afspilningen på C64 er en skrivning pr. billede til hver stemme, i denne rækkefølge: frekvens,
pulsbredde (`$D403`), AD (`rate & $F0`), SR (`rate | $F0`), kontrol. `$D418` = 15.

## Målt

| | |
|---|---|
| Registre | 15 byte pr. billede i `.sid`-filen (752 byte/s), 16 i REU'en (802 byte/s) |
| Classic (120 s) som ordrer til `retro-c64-sound`s afspiller | 30 KB |
| Lydstyrkens forløb mod `sid.wav` (før omlægningen 29/12): `.sid` i VICE (reSID) / optaget på C64 Ultimate (UltiSID) | 0,69 / 0,35 |

Forskellen på VICE og maskinen er ikke undersøgt. Maskinen har ingen fysiske SID-chips.

### Instrumenterne

`cargo run --release -- maal [melodi ...]` måler hvert instruments grundtone på to måder og tæller for hver
stemme de billeder, hvor den er tavs, men skulle høres, eller hænger. Fundet og rettet 29/12: to trommer
(cavelem, circus, egyptian, shadow, space; 6-12 % af tiden) havde fået en periode, der gav 10-30 Hz og dermed
stort set stilhed, og to instrumenter lå en halv til en hel halvtone forkert. Tilbage afviger kun to
instrumenter med præcis en oktav eller en oktav og en kvint; dér passer den valgte tone med melodiens andre
instrumenter. Ingen stemme er tavs i mere end ét billede eller hænger i mere end to.

## Mangler

- At nogen lytter til numrene og effekterne, i VICE og på en C64 Ultimate.
- Målt loadtid på C64 Ultimate.
- Ikke undersøgt: at spille de rigtige samples gennem "Ultimate Audio" fra REU'en.

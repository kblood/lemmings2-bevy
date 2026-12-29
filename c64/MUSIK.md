# Musik og lydeffekter på C64

Status 29/12 2026: alle 14 melodier og alle spillets lydeffekter er med i spillet: titlen (`Maintune`), slutmelodien (`endtune`)
og de tolv stammers. Hvilke registre der skrives, er prøvet i VICE, og effekterne er optaget og målt
mod originalen. **Ingen har hørt stammernes numre, slutmelodien eller effekterne i spillet**: målingerne
siger, at tone, styrke og længde passer, ikke at det lyder godt. Intet af det her er prøvet på en C64 Ultimate.

## I spillet

`cargo run --release -- reu` i `c64/musik/` skriver to filer, begge med 16 byte pr. billede:

| fil | indhold | i REU'en | i `l2levels.pak` |
|---|---|---|---|
| `build/music.bin` (256 KB) | `L2MU`, to længder i billeder, titlen på +$10, lydeffekterne på +$18000, slutmelodien på +$20000 | `$80000` | efter banerne |
| `build/tunes.bin` (1152 KB) | 12 pladser a $18000: `L2TU`, længden, registrene på +16 | stamme 1-5 `$B00000`, 6-10 `$B80000`, 11-12 `$500000` | `0x4840000` |

Pladserne er delt, så ingen melodi krydser en 512 KB-grænse, og intet af det, der lå der før, er
flyttet. Titlen hentes ved start, stammens nummer med banen og slutmelodien, når den skal bruges
(i mappen `l2data/` er de egne grupper, [LAGRING.md](LAGRING.md)). En bane spiller sin stammes nummer (banens nummer / 10, samme stil
som pc'en bruger). `irq.s` spiller ét billede pr. rasterafbrydelse fra en ring på 64 billeder, som
hovedløkken fylder fra REU'en. Tempoet holder derfor, også når spillet har travlt. Lydeffekterne
låner stemme 3. Højst to minutter af hver melodi er med. En banes melodi begynder i trin 45 som på
pc'en, efter "let's go" og klappen.

**NTSC** har 60 billeder i sekundet, så hvert sjette springes over (musik og effekter); tempoet er da
det samme som på PAL. Tonerne er 3,8 % (0,65 halvtone) højere, fordi chippens ur er hurtigere; det er
ikke rettet.

**N** slår musikken fra og til (den står stille imens), **L** effekterne. Pc'en bruger M til musikken, men
M er menuen her, og pc'en har intet valg for effekterne. Virker også i menuerne. `music_off` og
`snd_off` (irq.s) er til andre, der vil vise eller ændre valget.

### Slutmelodien

Originalen henter `endtune` ét sted, sammen med `endseq.dat` (programmet på `$1721c`): når alle 120
baner har mindst 30 reddede og guld. PC-udgaven har ikke den slutsekvens, og det har C64'en heller
ikke. C64'en spiller derfor melodien på stammekortet, når man går videre dertil fra resultatsiden
og kravet er opfyldt, indtil kortet forlades. Kun Classic kan spilles i dag, så det kan ikke nås i
almindeligt spil.

### Prøve

    sh c64/build.sh script
    python3 c64/test/musik.py --bane 10 400:f 420:-      # venter: titel, derefter beach

`test/musik.py` logger hver skrivning til SID'en (`-sounddev dump`, uden vindue og lyd) og finder
de billeder i `music.bin` og `tunes.bin`, der blev spillet. Banerne 1, 11 ... 111 gav hver deres
stammes nummer. Slutmelodien er prøvet med en udgave bygget med både `-DSCRIPT` og `-DAUTOTEST`
(banen spiller sig selv) og `--guld`: den kom på kortet, og ikke når en bane kun havde sølv.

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
mere end to minutter lang (vi stopper ved 120 s).

## Løsningen: omsæt noderne, ikke lyden

Modulet ved, hvilke noder der spilles. Det bruges direkte i stedet for at analysere den færdige lyd:

1. For hvert instrument findes grundtonen i samplet (selvkorrelation), og den af SID'ens bølgeformer,
   der ligner mest: trekant, savtak, puls eller støj (støj, når samplet ikke har en tydelig tone).
2. Modulet afspilles 50 gange i sekundet. Hver kanal giver tonehøjde og styrke (instrumentets styrke
   lige der gange nodens lydstyrke).
   En tromme uden fast tone (dykkende tone) får den midterste afstand mellem svingningerne som periode.
3. SID'en har tre stemmer mod Amigaens fire kanaler: de tre kraftigste vælges, og en kanal bliver på
   sin stemme, så længe den er med.
4. De tre kurver gives til `retro-c64-sound` (bevy-retro, `c64/sound`), som laver SID-registrene.

Prøvet og forkastet: at lade værktøjet gætte tre toner ud fra den færdige lyd. Det giver et lavere
målt afstandstal (3,9 mod 6,6), men lyder meget dårligt. Tallet kan ikke bruges til at vælge.

## Sådan laves filen

    cd c64/musik
    L2_DATA=<mappen med spillet> cargo run --release -- classic/tune ../build/musik 30

Kræver bevy-retro ved siden af dette repo. Argumenter: melodi, mappe, sekunder i `.sid`-filen (højst 60).
I mappen ligger `tune.sid` (åbnes i en SID-afspiller, fx `vsid`; PAL, 8580, kører i ring),
`sid.wav` (værktøjets eget gæt på lyden) og `original.wav`. Filerne er spillets musik og må
**ikke** i git.

Afspilningen på C64 er en skrivning pr. billede til hver stemme, i denne rækkefølge: frekvens,
pulsbredde (`$D403`), AD (`rate & $F0`), SR (`rate | $F0`), kontrol. `$D418` = 15.

## Målt

| | |
|---|---|
| Registre | 15 byte pr. billede = 750 byte/s; 30 s = 22 KB, 120 s = 88 KB |
| Samme melodi som ordrer til `retro-c64-sound`s afspiller | 30 KB |
| Lydstyrkens forløb mod `sid.wav`: `.sid` i VICE (reSID) / optaget på C64 Ultimate (UltiSID) | 0,69 / 0,35 |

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
- Originalens slutsekvens (billederne i `endseq.dat`).
- Ikke undersøgt: at spille de rigtige samples gennem "Ultimate Audio" fra REU'en.

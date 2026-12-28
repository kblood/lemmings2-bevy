# Musikken på C64

Status 28/12 2026: titel- og menumelodien (`Maintune`) og `classic/tune` er bygget ind i spillet og
målt i VICE og på en C64 Ultimate. De andre stammers melodier mangler.

## I spillet

`cargo run --release -- reu` i `c64/musik/` skriver `build/music.bin` (256 KB): `L2MU`, to længder i
billeder, og registrene med 16 byte pr. billede. `pack.py` lægger den efter banerne, og spillet
henter den til REU `$80000` ved start. `irq.s` spiller ét billede pr. rasterafbrydelse fra en ring på
64 billeder, som hovedløkken fylder fra REU'en. Tempoet holder derfor, også når spillet har travlt.
Lydeffekterne låner stemme 3. Højst to minutter af hver melodi er med. På NTSC går det 20 % for hurtigt.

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

## Mangler

- De andre stammers melodier (`music.bin` har plads til to).
- Ikke undersøgt: at spille de rigtige samples gennem "Ultimate Audio" fra REU'en.

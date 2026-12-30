# Bedre grafik på C64 Ultimate: andre tricks

Undersøgt 28/12 2026. Hvert udsagn er mærket **dokumenteret** (leverandørens tekst), **andres**
(andre har beskrevet at have kørt det), **simuleret** (regnet på pc'en her) eller **skøn**.
Intet var prøvet, da undersøgelsen blev skrevet.

**Status 29/12, kort:** egne farver bruges i menuerne, på siderne og på alle 124 baner, når maskinen har
palet-kommandoen og pakken ligger på kortet; ellers de faste 16. Punkt 2 (16 farver i hvert punkt) er ikke
prøvet. Ingen har set banernes egne farver på en rigtig maskine.

**Status 28/12:** punkt 1 er bygget ind for menu, kort, baneside og resultat (`c64/front.c`,
`c64-front.rs`: billederne ligger i to sæt) og startet på C64 Ultimate 1.2.1.

**Status 29/12:** også banerne har egne farver ("Banernes egne farver" nedenfor). Det er kun
simuleret på pc'en og prøvet i VICE med en efterlignet palet-kommando, ikke på en rigtig maskine.

## Kort svar

1. **Egen farvepalet pr. skærm og pr. bane.** Programmet kan selv sætte de 16 farver. Stor gevinst,
   lille arbejde, ingen ny visningsmetode.
2. **16 farver i hvert hires-punkt** (turbo skriver `$D021` for hvert punkt). Banesiden og
   resultatet kan komme meget tæt på pc'en. Kræver forsøg på rigtig maskine.
3. Sprite-lag, NUFLI, FLI og rastersplit giver lidt eller intet her. Lad dem ligge.

## 1. Egen palet

**Dokumenteret.**
- Firmware 1.2.0 og nyere (vi har 1.2.1): "New commands let a running program read, set, or reset the
  active 16 color palette while it runs" ([changelog](https://downloads.commodore-international.com/documentation/changelog-1.2.1.txt)).
- Command Interface, mål `$04` ([Control Target](https://1541u-documentation.readthedocs.io/en/latest/uci/control_target.html)):
  `$51` læs (48 byte RGB), `$52` sæt alle (48 byte RGB), `$53` sæt én (nr., R, G, B), `$54` tilbage til
  firmwarens standard. Ændringen gælder kun til genstart og gemmes ikke i flash.
- En `.vpl`-fil (VICE's format) kan også vælges i filbrowseren eller under "Palette Definition"
  ([Color Palette](https://1541u-documentation.readthedocs.io/en/latest/howto/palette.html)), og den
  indstilling kan sættes over REST. Det har spillet ikke brug for.

**Sådan bruges den (skøn).** `uci.c` har allerede kommandovejen, så det er ca. 50 byte kommando pr.
skærmskift. Konverteren skal regne 16 farver pr. skærm ud og lægge dem i `front.bin` og banehovedet.
Husk:
- Læs paletten med `$51` ved start, og læg den tilbage ved afslutning (ikke `$54`, så brugerens egen
  palet bevares).
- Lås farve 0 til sort og 1 til hvid (markøren). Simuleringen låser kun sort.
- Skift farver, mens skærmen er slukket (`$D011`), ellers ses de gamle billeder i nye farver et øjeblik.
- Panelet deler skærm med banen, så banens palet skal regnes med panel og lemmingfarver.
  Simuleringen har ikke panelet med.
- Uden kommandoen (svar `21,UNKNOWN COMMAND`, ingen Command Interface, VICE) bliver farverne forkerte,
  hvis billederne er regnet til en anden palet. Konverteren må enten skrive begge sæt (REU'en har
  plads), eller også prøver vi kun menuerne i VICE med Colodore-sættet.
- Standardpaletten på en Ultimate er ikke Colodore, som konverteren regner med. Alene det at sætte
  Colodore gør maskinen lig prøvebillederne.

**Hvilke 16 farver?** Forskellige pr. skærm er bedst. Én fælles for menu, kort, baneside og resultat
(simuleret, 16 farver pr. punkt) blev:

`000000 7b4b6e bab5ee 081e56 147a02 46b524 dfd55f 542143 574f41 9d9ea0 a81d0d 582dcf 013e01 fa2209 320501 be7b1c`

## 2. 16 farver i hvert hires-punkt

Ved 64 MHz har CPU'en 8 cykler pr. hires-punkt. En udrullet løkke skriver punktets farve i `$D021`,
mens strålen tegner det. Skærmen er tegnmode med tomme tegn, så hele fladen er "baggrund".

**Andres:** Martin Pipers ["Mega Multicolour Mode"](https://github.com/martinpiper/DebuggingDetails/blob/main/C64UltimateMegaMulticolour.a)
(160 brede punkter), og [320×200 kørt på en C64 Ultimate](https://retrogamecoders.com/c64-ultimate-16-colours-every-pixel/).
[Mosaicus](https://www.obliterator918.com/mosaicus/) kan eksportere til C64 Ultimate med turbo.

**Krav og ulemper.**
- Badline-timing slås fra (`$D031` bit 7); VIC tager alligevel 40 cykler i hver ottende linje, og de
  linjer skal have deres egen løkke (andres).
- CPU'en er optaget i hele det synlige billede. Musik, mus og valg må ske i rammen. På en stillestående
  menu er det nok (skøn).
- Et billede er 32.000 byte (to punkter pr. byte), og CPU'en skal læse det fra C64'ens RAM. **Det er der
  ikke plads til uden at ændre menuernes hukommelsesplan** (skøn: 160 brede punkter, 16.000 byte, går
  nemt; 320 kræver at kode flyttes eller hentes ind fra REU).
- Sprites tegnes ovenpå, så markøren virker. Om sprite-DMA flytter punkterne på markørens linjer, ved vi
  ikke. **Det skal prøves.**
- Timingen er skrevet til PAL (63 cykler pr. linje).
- VICE kan ikke vise det. Den nuværende hires-visning må blive som reserve.
- Kun til stillbilleder (menu, kort, baneside, resultat), ikke til selve spillet.

## 3. Det, der ikke giver nok

| Trick | Vurdering |
|---|---|
| Sprite-lag under bitmappen (ikoner og stammebillede) | Simuleret: se nedenfor. Synlig, men lille gevinst. 8 sprites pr. linje, 2 går til markøren; navneskilt og billede sammen er for brede |
| Sprite-overlay ovenpå | Som underlay, men dækker bitmappen i stedet for at fylde dens 0-punkter (skøn: ikke bedre) |
| NUFLI / MUFLI (FLI + sprites, [c64-wiki](https://www.c64-wiki.com/wiki/NUFLI)) | FLI-fejlen ødelægger de venstre 24 punkter, netop ikonkolonnen; afløses af punkt 2 |
| FLI, REU-DMA ind i `$D021` ved 1 MHz | Simuleret tidligere: 0-4 % |
| Interlace | 10-30 %, flimrer (tidligere runde). Egen palet giver flere nuancer uden flimmer |
| Rastersplit hires/multicolour | På banesiden deler billederne linjer med evneteksten, så et vandret skift hjælper ikke. Skift midt i en linje: skøn, skrøbeligt |
| Nye videotilstande i U64 / SuperCPU-funktioner | Fandt ingen nye grafiktilstande i C64 Ultimate-firmwaren. Palet, turbo og DMA er det, der er |

## Simulering

Billeder (med originalgrafik, derfor kun lokalt, ikke i git): `c64/build/sammenligning/`.
Målet er middelafstanden i farve (Oklab ×100) til pc-billedet, punkt for punkt; mindre er bedre.
Det straffer skakbrætsblanding, så "nu" på menu og kort ser værre ud i tal end for øjet.

| skærm | nu | egen palet, samme format | 16 farver pr. punkt + egen palet |
|---|---|---|---|
| baneside (Classic) | 3,7* | 2,4* | 0,9 |
| resultat | 3,7* | 1,6* | 0,07 |
| hovedmenu | 17,6 | 8,1 | 3,6 |
| stammekort | 17,1 | 6,2 | 2,1 |
| bane 1 | 6,2 | 4,0 | – |
| bane 11 | 14,7 | 3,1 | – |
| bane 41 | 18,2 | 2,4 | – |
| bane 91 | 15,0 | 1,2 | – |

\* Med sort baggrund som i dag. 16 farver pr. punkt har pc'ens stenbaggrund med.

Sprite-underlay på banesiden med Colodore (optimistisk regnet):

| område | nu | hires-sprite (1 ekstra farve) | multicolour-sprite (3 ekstra) |
|---|---|---|---|
| evneikoner | 7,8 | 5,3 | 4,8 |
| stammebillede | 17,9 | 16,1 | 14,9 |

## Rækkefølge

Tiderne er mit eget arbejde (skøn) uden ventetid på prøver på maskinen.

| # | hvad | arbejde | risiko |
|---|---|---|---|
| 1 | Egen palet på menu, kort, baneside, resultat | ca. 1 time | lille; VICE viser andre farver |
| 2 | Egen palet pr. bane i spillet (lavet 29/12; bane 11 set på maskinen 30/12, kun som farvenumre) | ca. 1 time | panel og lemmingfarver skal se rigtige ud |
| 3 | Lille prøveprogram: 320×200 med 16 farver + markør | ca. 1 time + justering på maskinen | timing, sprite-DMA |
| 4 | Hvis 3 virker: baneside og resultat, derefter menu og kort | ca. 2-3 timer | RAM-planen |
| 5 | Sprite-lag | springes over | – |

Trin 1-4 skal alle prøves på den rigtige maskine, og det kræver brugerens lov.

## Banernes egne farver

På en maskine, der selv kan sætte de 16 farver, og med pakken (`l2levels.pak`), får hver bane sit
eget billede og sin egen palet, regnet af pc'ens farver (`examples/common/c64_egne.rs`, kaldt fra
`c64-gfx`). Uden kommandoen eller pakken (VICE, almindelig C64, mappen `l2data`) er alt som før.

**Paletten** vælges pr. bane:

| plads | farve |
|---|---|
| 0, 1 | sort og hvid: kant, tal, tekst og sigtekorn (`view.c`) |
| de næste | banens bund og figurernes dragt, hår og hud (pc'ens farve 0-3), og byggebrikkerne (farve 7), når banen har en evne, der bygger. Er to ens, deler de plads |
| resten | det, der hjælper banens billede og panelet mest; små ting i en klar farve vejer med |

Den hvide er `FE FF FD`. Står den i maskinens palet ved start, er maskinen nulstillet midt i en
bane, og så hentes standardpaletten, før den gemmes som maskinens egen.

To punkter bliver til ét som gennemsnittet; er det ene bund, vinder det andet, så kanter hverken får
takker eller blandingsfarver. Panelets bund er pc'ens mørklilla (det faste sæt bruger banens bund).
Objekternes animerede celler, effekterne og byggebrikken regnes om med samme palet; gravet jord
bliver til bunden og lemmingfarverne som i det faste sæt. Lemmingbillederne er fælles.

**Lagring.** Kun det, der er anderledes, ligger i `build/egne<N>.bin`, 80 KB pr. bane:

| REU | indhold |
|---|---|
| `$72400`-`$7A3FF` | objekternes billeder og effekterne |
| `$30000`-`$3BFFF` | hoved, panel, bitmap, skærm- og farve-RAM; paletten på `$3BFC0`, mærket `L2EF` på `$3BFF0` |

Øvebanerne har desuden evnernes ikoner (`$5C400`-`$5F7FF`) og de sidste effektfelter (`$7C000`).

`pack.py` lægger dem i pakken fra `$5400000`, og resten af øvebanernes fra `$5DC0000`. `l2data` er ikke vokset.
Bitmappen kan ikke deles mellem sættene: flere farver giver andre punkter i næsten hver celle.

**I spillet.** `menu.c` kalder `front_colours` efter `load_level`, mens menuerne og indlæseren
ligger i RAM. Den lægger sættet (gruppe `$400` + banen) oven i det faste i REU'en; mangler mærket
bagefter, hentes banen forfra, og maskinens egne farver sættes. Ved genstart er sættet med i kopien
af banen og hentes ikke igen. Menuerne sætter deres palet, når de vises igen.
Slukket skærm viser kantens farve, så `view_off` sætter den til sort (0), som er sort i alle
paletter; før blinkede skærmen rødt mellem bane og menu, også på maskiner uden egne farver.

**Fejl i farverne** mod pc'ens billede (12 baner, én pr. stamme; begge billeder gjort fire gange
mindre, RMSE i Lab med ImageMagick):

| | faste farver | egne |
|---|---|---|
| banen | 0,078 | 0,013 |
| panelet | 0,069 | 0,028 |

**Prøver.** `c64-gfx -- --png <mappe>` skriver også `egne<bane>.png`, tegnet ud fra de færdige data.
`UCI=test/uci-pak.c sh build.sh script` og `test/egne.py` spiller en bane i VICE med pakken og
palet-kommandoen efterlignet. `test/oeve.py MAPPE egne [baner]` gør det samme gennem menuerne, også med
genstart og på øvebanerne.

## Banernes farver (C64'ens faste 16)

Nærmeste C64-farve pr. punkt gjorde mørke nuancer til sort og mørkeblå bunde til blå eller grå
(Shadow: sort terræn på blå bund). Derfor har Cavelem, Egyptian, Highland, Outdoor, Polar,
Shadow, Space og Sports nu en tabel i `crates/l2-sim/examples/common/c64_farver.rs`: hver af
stammens 16 farver får en valgt C64-farve, bunden er sort (Sports: blå), og de to punkter, der
bliver til ét, blandes ikke. Classic, Beach, Circus og Medieval regnes om som før.
Lemmingernes dragt er lyseblå i alle stammer, og panelets ikoner har ikke længere lilla dragter.
Farverne er valgt efter prøvebilleder på pc'en og i VICE, ikke prøvet på en rigtig maskine.

`c64-gfx -- --png <mappe>` skriver `gfx<bane>.png` (C64), `egne<bane>.png` og `pc<bane>.png` (pc'ens farver).

Statuslinjen viser hele evnenavnet (højst 13 tegn): navnene ligger 14 byte hver efter
banehovedet (REU `$30020`), og `view.c` henter kun det valgte.

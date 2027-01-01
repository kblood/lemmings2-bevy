# Plan: banerne bygges af klodser

Besluttet 1. januar 2027. I dag ligger hver bane som et færdigt billede på 512 KB, og datafilen er 94 MB. Pakning
ville kun skjule det. C64'en skal bygge banen ved start af klodser, kort og objekter som originalen, og en editor skal
bruge det samme format. REU'en er stadig arbejdshukommelse; det er kun det, der *gemmes*, der ændres.

## Målt (i `l2levels.pak` 30/12)

| Del af en banes 512 KB | I dag | Gemt som |
|---|---|---|
| billedet og kortet (bitmap, farver) | 120 forskellige | ca. 4.470 klodser a 20 byte (90 KB) + kort a 2 byte pr. felt (435 KB) |
| jordens planer, stål, animerede felter | 120 forskellige | intet: regnes ud fra klodser, kort og objekter |
| programmets tabeller, masker, ramme | ens i alle baner | een gang, ca. 70 KB |
| lemmingernes gang | 9 udgaver | een gang pr. udgave, ca. 210 KB |
| hoved, objekter, evner, grænser | hver sin | et par KB pr. bane, mest tomt |
| overlays med evnernes kode | 115 udgaver a 16 KB, 31 a 32 KB | hvert modul een gang (78, i alt 31 KB) og adresser, der rettes ved banestart (2.976): ca. 60 KB + placeringer |
| figurer og effekter til banens evner og objekter | 120 og 90 udgaver | hvert billede een gang, ca. 560 KB, og højst 6 KB lister pr. bane. 61 % af de udtagne figurpar har samme form og kun andre farver, så det kan blive mindre |
| egne farver (C64 Ultimate) | 80 KB pr. bane | egen palet og egne klodser pr. bane, ca. 330-410 KB; kortet deles med de faste farver. Figurerne er ikke målt |

Farverne vælges pr. klods og er ens i hele stammen (faste farver), så C64'en skal ikke søge efter farver. 6 % af
felterne afviger fra deres klods, formentlig fordi objekter er tegnet over dem.

## Regler

- Banens image i REU'en skal blive **byte for byte** det samme som nu. Så kan hvert trin prøves for sig, og spillets
  egen kode røres ikke.
- Formatet har kun numre på klodser, aldrig grafik, så egne baner kan deles.
- Kort tid ved banestart: mål ved 1 MHz efter hvert trin.

## Trin

1. Pc-værktøj, der samler en banes image af delte dele og sammenligner med det nuværende, for alle 124 baner.
2. Fælles baneformat (pc, C64, editor) og en fil med de delte dele. Pc'en kan åbne en enkelt banefil.
3. C64: klodser til bitmap og farver; planer; stål og animerede felter; objekter. En ting ad gangen, resten hentes som nu.
4. Evnernes kode een gang pr. evne. Figurer og effekter een gang pr. billede.
5. Den gamle pakke fjernes. Fuld test. Størrelsen måles, og så afgøres, om 2 MB kassette er mulig.
6. Editor.

## Prototypen (1. januar 2027)

`c64-klodser.rs` på grenen `agent/klodser` samler billede, planer, stål og felter for bane 1-120 uden een bytes forskel:
klodser 411 KB (64 byte jord og 20 byte C64-billede pr. klods) og 751 KB pr.-bane-data. Objekterne ligger endnu som færdige rettelser.

## Samme problem andre steder

Musikken (1,5 MB) er gemt som SID-registre for hvert skærmbillede, ikke som noder og instrumenter. Menuerne (ca. 3 MB) og
introen (ca. 6 MB) er færdige billeder. En kassette på 2 MB kræver også noget ved musik og menuer, og introen må nok ud.

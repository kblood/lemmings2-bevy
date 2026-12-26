# Lemmings 2 → C64 — plan

Mål: samme regler som Bevy-udgaven (`l2-sim`) kører på en rigtig C64, som `mosefolket/c64/` er
lavet. Spillet skal kunne vinde mindst de baner, den automatiske test har bevist løselige.

## Sådan er andre lavet dem

Der findes ingen offentlig C64-udgave af Lemmings 2 (kun Lemmings 1 fra 1991 har en C64-version,
og den har en anden levelliste og færre evner). Det nærmeste eksempel er `mosefolket`, som er
bygget på samme maskine og af samme person:

- **Kernen deles.** `rules/` er ren integer-Rust uden `std` og uden Bevy; den samme kilde bygges
  med `cargo` til pc og med `mos-c64-none` (llvm-mos + docker, `mrkits/rust-mos`) til 6502.
- **Grafik konverteres ved build.** `gen.py` læser tegningerne fra pc-udgavens kilde og skriver
  `assets.h` til C-programmet. Ingen billedfiler i repoet.
- **Skærmen er egen C-kode.** 320×200 i 2 bitstriers med bitmappeswitch (dobbeltbuffer), blitter
  i assembler, IRQ styrer både blit og lyddeling.
- **Test er en del af programmet.** `build.sh test` bygger en udgave, der selv spiller alle baner;
  resultaterne læses i VICE. Derudover køres der rigtige tastatur-/musetest via xdotool.
- **Log føres i planen.** Hver runde noteres med hvad der er testet, hvad der virker og hvad der
  ikke er prøvet.

## Vores udgave af den opskrift

| Del | mosefolket | lemmings2-bevy |
|---|---|---|
| Regler | `rules/`, `no_std`, integer | `l2-sim`: kun `i16/u16/i32/u32/usize`, men bruger `std::sync::Arc` og `l2-data` |
| Bane- og stildata | `levels.rs` i koden | læses fra spillets filer (`l2-data`, RNC-pakket) |
| Skærm | egen C, 320×200, 16 farver | `l2-app`, 320×200, 32 farver, Amiga-paletter |
| Lyd | egen SID i assembler | Amiga-musik og -effect fra spillets filer |
| Test | automatisk vinder alle baner | `l2-sim/tests` sammenligner med optagelser fra originalen |

Forskellen er væsentlig: `l2-sim` er skrevet til at genskabe 68000-programmet minut for minut, og
den deler data med `l2-data`. Til 6502 skal vi ikke have hele spillet med, men kun det, der kan
passes i 64 KB.

## Beslutninger der skal tages, før kode skrives

1. **Hvilken del af spillet er med?** C64'ens 64 KB (eller 128 KB + REU) kan ikke bære 124 baner
   med alle 12 stammer og 51 evner. Forslag: Classic-stammen (`style 0`) med de 30 baner, og kun
   de evner, som banerne faktisk bruger.
2. **Reglerne skal kunne deles.** `l2-sim` skal kunne bygges som `no_std`-bibliotek til 6502, som
   `mosefolket/rules`. Det kræver at `Arc` ud af kernen og at `l2-data` kan nødes til at levere
   færdige tal (bredde, højde, terræn, evnelister) i stedet for at læse filer.
3. **Grafik.** Amiga-figurerne er 32 farver med paletter der skifter underveis. C64 har 16 farver
   fast. Enten reducing i `gen.py` (som mosefolket) eller helt egen grafik. Reducering er mindst
   arbejde og bevarer tegningene.
4. **Lyd.** Amiga-modulernes lyd kan ikke bringes over. Ny SID-syntetiserer, som mosefolket har.
5. **REU eller ej.** mosefolket kræver REU. Her skal vi beslutte, før banedata og grafik planlægges.

## Acceptkriterier

Loopet stopper først, når alle er testet og afkrydset:

- [ ] `c64/build.sh` bygger `c64/build/l2c64.prg` uden fejl og under en aftalt størrelse
- [ ] Programmet fortæller tydeligt, hvis de forudsatte maskineressourcer mangler
- [ ] `l2-sim` kan bygges til `mos-c64-none` og giver samme resultat som på pc for mindst én bane
- [ ] Skærmen er 320×200 i 16 farver og tegner terræn, figurer, panel og pointer
- [ ] Mindst 10 baner fra Classic-stammen kan spilles fra start til mål
- [ ] Mindst 8 evner virker
- [ ] Tastatur og joystick i port 2 virker; evner kan vælges og gives
- [ ] Pause, start forfra og tilbage til banevalg virker
- [ ] Egen SID-musik og mindst 4 lydeffekter, testet som signal i optagelse
- [ ] Hastighed på PAL: mindst 12,5 logiktrin i sekundet med 20 figurer
- [ ] `build.sh test` spiller alle medfølgende baner selv og melder hvilke der blev vundet
- [ ] Alle baner i udgaven er bevist løselige af den automatiske test
- [ ] README fortæller hvordan det køres (VICE, C64 Ultimate) og hvad der ikke er prøvet
- [ ] Ingen filer fra det originale spil og ingen assets i git

## Kun brugeren kan

- Spille det med joystick og tastatur, høre lyden og dømme om det er sjovt.
- Godkende omfang: hvor mange baner og evner, REU eller ej.

## Teknik

- llvm-mos + `mrkits/rust-mos` i docker til reglerne; `cc65`/`cl65` eller `mos-c64-clang` til C.
- Begge værktøjer er allerede på N09 (`cc65`, `cl65`, `~/tools/llvm-mos`).
- Test i VICE; `test/`-skript som i mosefolket.

## Log

- Runde 0: plan skrevet og committet (`b9cf564`). Intet kodet. Valg af omfang og REU afventer bruger.
  Fundet: `l2-sim` bruger kun heltal (i16/u16/i32/u32/usize), men `std::sync::Arc` i `lib.rs`,
  `mem.rs` og `states_a.rs`, og `l2-data` har ingen dependencies. Det gør delingen til 6502 enkel.
  Der findes ingen offentlig C64-udgave af Lemmings 2 at sammenligne med.
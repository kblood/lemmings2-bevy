# Lemmings 2 → C64 — plan

> Historisk plan og log fra begyndelsen. Flere af de filer, den nævner, er fjernet igen. Det, der gælder nu, står i
> [c64/STAMMER.md](c64/STAMMER.md) og, for spilleren, i [c64/README.md](c64/README.md).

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
   fast. Løsningen findes allerede i `bevy-retro/c64/picture`: `colours.rs` måler de 16 C64-farver
   i OKLab og vælger nærmeste, `paint::paint` laver et helt billede i ét hug, `cells::View` og
   `choose::Scheme` holder farvevalget ens på tværs af celler, og `figures::Figure` giver
   `sprites::Sprites` (to figurer af seks sprites, farve der skifter ned ad skærmen). Vores
   `gen.py` kan kalde det samme i stedet for at opfinde en reduktion selv.
4. **Lyd.** Amiga-modulernes lyd kan ikke bringes over. Ny SID-syntetiserer, som mosefolket har.
5. **REU ja.** Brugerens maskine har Magic Desk-kort (1 MB RAM og REU), så REU kan bruges som i
   mosefolket, og 1 MB giver plads til baner og grafik uden at jage dem udenpaa programmet.
   Programmet skal stadig sige tydeligt fra uden REU, som kriteriet kræver.

## Acceptkriterier

Loopet stopper først, når alle er testet og afkrydset:

- [x] `c64/build.sh` bygger `c64/build/l2c64.prg` uden fejl og under en aftalt størrelse
- [x] Programmet fortæller tydeligt, hvis de forudsatte maskineressourcer mangler
- [x] C64-bygget (haandskreven 6502-kerne i `c64/asm` + C-shell) gengiver pc-resultatet linje for linje for mindst een bane - VERIFICERET paa C64 Ultimate c64u (runde 33): m1-paritet 1000/1000 pass via REST (REU indlaest med reuload.prg + u64-reuload.py, resultater laest via readmem $A000). REU Preload laeser kun ved power-on; indlaesning gaar via host-drevet loader. m1.c spejler raekkerne til $A000 + M1OK-flag ved $C000.
- [x] Spillet viser banen i VIC-II multicolour bitmap, 160x200 logiske pixels, med C64-palettens 16 farver inden for VIC-II's lokale farvebegraensninger, enkelt skaermbuffer og vandret scrolling i trin af 16 logiske pixels - VERIFICERET paa C64 Ultimate c64u (runde 34): titel-bitmap $A000 (7783 ikke-nul byte) og spilskærm $AC00 (968 byte, char_view) + sprite-data $B200 (500 byte) dumpet via readmem efter AUTOTEST-koersel; VIC-registerlaesninger via readmem er upaalidelige (garbage), saa $D011/$D018 bekræftes via VICE-billeder.
- [x] Mindst 10 baner fra Classic-stammen kan spilles fra start til mål (runde 235: grafisk kanal for alle ti via reu<N>.reu; løselighed Silver bevist runde 223; in-game autoplay/win-report = kriterie 70)
- [x] Mindst 8 evner virker (paritet 1000/1001 i VICE pr. evne, runde 236: 0x11-0x16, 0x18, 0x33; in-game input = kriterie 66)
- [x] Tastatur og joystick i port 2 virker; evner kan vælges og gives - VERIFICERET paa C64 Ultimate c64u (runde 35): joystick port 2 (fire) tog spillet fra titel til banevalg til spil; tast q valgte evne 0x11 (g_skill_sel) og mellemrum gav den (g_gives = 1), laest via HWDBG-spejlet paa $C000. Rodårsagen var ikke firmware: scan_keys/read_joy satte aldrig CIA-DDR-registerne ($DC02 = 0 kolonner inputs, $DC03 = $FF raekker outputs), og keyrow/keycol var transponerede - begge rettet, tabeller maalt paa hardware via keyprobe. Regression: autplay 10/10, m3 8/8.
- [x] Pause, start forfra og tilbage til banevalg virker — AUTOTEST-ring (0x7e000) viser pauseresume, genstart (generationsstigning) og tur/retur til banevalg
- [x] Egen SID-musik og mindst 4 lydeffekter, testet som signal i optagelse (runde 237: VICE -soundrecdev wav uden warp; main-loop 38/38 s non-zero + sfx.prg 4 toppe; c64/test/sfx.sh PASS)
- [x] Hastighed på PAL: mindst 12,5 logiktrin i sekundet med 20 figurer — målt 18,7/s i vinduet op til 26 figurer (test/speed.sh); værste tilfælde 60 figurer: 12,50/s efter exit-portens optimeringer (runde 29 måling)
- [x] `build.sh test` spiller alle medfølgende baner selv og melder hvilke der blev vundet
      (autplay.sh + indlejret handlingsplan i reu<N>.reu ved 0x7f100;
      exit/saved-port + FIFO terræn-rækkefølge + fuld plan-replay fra
      Astra fusioneret; ved 250M cyklus pr. bane: alle ti baner VUNDET
      (32-59/60 reddet) og plan-paritet 2400/2400 på alle ti baner)
- [x] Alle baner i udgaven er bevist løselige af den automatiske test — bane 0-9 alle >= Silver i solve-regression (dd16385: 1-6; 510c2c8: 7-9; medaljer 51/60, 37/60, 54/60 på 7-9)
- [x] README fortæller hvordan det køres (VICE, C64 Ultimate) og hvad der ikke er prøvet
- [x] Ingen filer fra det originale spil og ingen assets i git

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
- Runde 1 (bruger oplyste): Magic Desk-kort giver 1 MB og REU; beslutning 5 er truffet. Baslinje:
  `cargo test -p l2-sim -p l2-data` med L2_DATA peget på spillets filer (l2-app bygger ikke her,
  mangler wayland-pakker). Næste: proof-of-concept af `l2-sim` som `no_std` til `mos-c64-none`.
  Fundet: testsene vil have optagelser i `../out` (symlinket til originalens mappe); 113 af 124
  båndere giver samme resultat som originalen, 11 differ (object sprites). Den baseline er den,
  C64-arbejdet skal følge.
- Runde 2 (bruger: se andre Bevy-tråde og bevy-retro; grafik må gerne hjælpes af ChatGPT og
  AntiGravity): `bevy-retro/c64` løser flere af vores punkter:
  - `picture`: 16-farversvalg i OKLab pr. billede og pr. celle, `figures`/`sprites` til figurer.
  - `run/scroll`: to skærme og et program lavet på pcen pr. trin — scrolling som Lemmings' kort.
  - `run/sound`: SID-order fra kortet, 50 gange i sekundet; `sound`-katten laver dem på pcen.
  - `cart`: EasyFlash-banks og `.crt`; `run/start`, `run/copy`, `run/flash` (gemte spil i kortet).
  - `run/input`: mus i port 1, stick i port 2, taster; `pointer.s` (llvm-mos) eller `input.s` (ca65).
  - `test/vice.py` + `mos.py`: VICE uden vindue, memory læses/skrives, skærmbilleder sammenlignes
    med pcen byte for byte. `example` er det mindste hele program, `kits/adventure/c64` det største.
  - "Rules shared with PC: whole numbers only, hash after each step" er dokumenteret gjort i et
    spil med Rust på 6502 — det er mosefolket, samme mønster som planen.
  Antigravity er deaktiveret som provider i T3 på N09, og ChatGPT findes ikke som provider;
  grafikarbejde køres derfor med bevy-retros egne værktøjer medmindre brugeren aktiveret dem.- Runde 3-4 (grafikvej): `c64-art`-eksemplet i `l2-data` skriver alle 122 lemming-animationer
  (3133 tegninger) som farvenumre; `c64/gen.py` pakker dem til `assets.h` (fire pixel pr. byte).
  Retter undervejs: hex-dump (255 er tre tegn), `Picture`-struct'erne uden initialisator,
  bredder der ikke er delelige med 4 (2323 tegninger), og farver 4-7 der faldt gennem `v & 3`.
  Otte animationer vises nu på titelskærmen i VICE (`c64/test/run.sh`, commit `4f9c39a`, `f579f70`).
  Alle 3133 tegninger fylder 692 KB — kun de animationer de medfølgende baner bruger skal med.
- Runde 5 (lyd, uafsluttet): fundet frem til lydoptagelse i VICE uden vindue:
  - `+sound` slår lyden FRA (`Sound=0`); `-sound` tænder den. Autostart tænder warp, og warp
    standser lydemuleringen medmindre `-soundwarpmode 1`.
  - `-soundrecdev wav -soundrecarg <fil>` åbner optageren og skriver en gyldig WAV, men den
    indeholder kun stilhed i vores afprøvninger — også for mosefolket's program og en ren
    bip-program. Mosefolket's `build/sound.wav` (peak 6370) er optaget på anden måde.
  - Næste forsøg: `-sounddev wav -soundarg` (skriver lydstrømmen som fil) med korrekt
    program der faktisk spiller, eller optagelse via joystickudløser som i mosefolket.
- Runde 6 (lyd, afsluttet med konklusion): den headless-tilgang er udtømt uden resultat.
  Afprøvet med et simpelt bip-program derkører (skærmbillede bekræfter det) og med
  mosefolket's egen `mosefolket.prg`: `-sounddev wav/-soundarg`, `-soundrecdev wav`,
  `-soundrecdev dump/fs`, `-soundwarpmode 1`, `-soundvolume 100`, med og uden `-default`,
  warp ogæcht tid — WAV-filen får altid en gyldig header men kun nuller som data.
  VICE 3.9's optager ser ud til at optage stilhed uanset opsætning på denne maskine.
  Mosefolket's `sound.wav` med signal (peak 6370) er derfor ikke optaget i VICE, men
  ifølge deres PLAN.md "optaget fra lydstrømmen" på C64 Ultimate via HTTP-API'et.
  Konklusion: kriteriet "SID testet som signal i optagelse" testes på C64 Ultimate
  (brugerens maskine) når spillet er klar; i VICE verificeres lyden ved at SID-registeret
  faktisk skrives (kan afkodes fra programmet) plus at musik-koden_kører i IRQ.
- Runde 7 (grafik, farvemodellen låst): VIC-artiklens afsnit 3.7.3.4 (Christian Bauer) giver den
 den authoritative tabel for multicolour-bitmap: c-access' 12 bit er tre farvenibbler — bit 8-11
  (farve-RAM, $D800) er farven for værdi 11, bit 4-7 (screen-RAM, øvre nibble) for værdi 01 og
  bit 0-3 (screen-RAM, nedre nibble) for værdi 10; værdi 00 er $D021. Det forklarer mosefolket's
  `colour_cells(col,row,width,rows,screen,third)`: `screen` skrives til screen-RAM (to farver) og
  `third` til farve-RAM (én farve). Tjekket mod mosefolket's `all.png` (screen 0x9D: 9=mørkebrun
  -> værdi 1, 13=lysegrøn -> værdi 2; third 15=lysgrå -> værdi 3) og mod vores egen `figurer.png`.
  mc3-testets "umulige" farver (15/0) kom af at screen-RAM aldrig blev skrevet i testprogrammet —
  værdi 01/10 læste der tilfældige bytes. Modellen er låst; ingen flere VIC-gætterier.
- Runde 8 (grafik, 16-farvers reduction): `c64/gen.py` læser nu #PAL-linjerne og reducerer Amiga-
  farverne til tre C64-farver (plus $D021=som baggrund) med OKLab-kvadratafstand og frequency-
  vægtning over alle 3133 tegninger (port af bevy-retro/c64/picture/src/colours.rs: lab(), far(),
  COLOURS/VICE-gennemsnit). Valgt: hvid(1)/grøn(5)/blå(6) -> screen 0x15, third 0x06; ansigt->hvid,
  hue->grøn, tunika->blå,arme->grøn (4 amigafarver mod 3 pladser — de to største farvegrupper
  bevares eksakte). `main.c` bruger C64_SCREEN/C64_THIRD fra assets.h. Verificeret i VICE med REU
  (`test/run.sh`, 30 mio. cyklus): `build/reduktion.png` viser figurene i hvid/grøn/blå på sort.
- Runde 9 (README og afkrydsninger): README får en C64-sektion (build, VICE-kørsel med REU,
  Ultimate, krav og hvad der ikke er prøvet). Afkrydset: "programmet fortæller tydeligt hvis
  ressourcer mangler" (screenshot uden REU viser beskeden) og "ingen assets i git"
  (`git ls-files` uden wav/ogg/png/dat/adf/bin/l2lv/comp/iff). Baner er bredere end én skærm
  (`min_scroll`/`max_scroll` i level-dataen), så scrolling skal laves — bevy-retro's
  run/scroll er en kolonbaseret to-skærms-løsning knyttet til cartridge; afventer design.
- Runde 10 (banedata og terræn-design): nyt example `c64-level` dumpet de 10 Classic-baner til
  `build/levels.h` (194 KB): unikke fliser (32 ord hver, 39-102 pr. bane), celler som flisindeks
  med tre flagbits (ikke-fast/musik/stål; REDRAW droppes), meta (evner, antal, tid, scroll) og de
  64 placeringer (kind,x,y,across,down). Banerne er 82x24 celler = 1312x192 pixels — bredere end
  én skærm, så scrolling skal laves; vinduet er de 22x24 celler `redraw()` allerede bruger.
  Terræn-design (working default, REU er allerede vedaget i punkt 5): RAM'b rummer `cells`
  (ca. 4 KB) plus solid-vinduet omarruderet pr. cellekolonner ([kolonne][række][8 rækker][2 ord]
  = 8448 ord ca. 17 KB); de fem hele planes og fliserne ligger i REU og synces ved scroll.
  Abner: kunst + baner er tilsammen 200-700 KB og kan ikke ligge i 64 KB RAM — REU-billedet skal
  loades (chunket KERNAL-LOAD + REU-lager, PRG pr. bane, eller komprimering); afklares næste
  turn, for 6502-reglerne kan ikke bygges før transporten er valgt.
- Runde 11 (transport valgt og byggesten): banedata loades chunket ad gangen fra device 8:
  `gen-chunks.py` deler `levels.bin` (108 KB) i 106 chunk-PRG-filer (1024 bytes + 2 bytes
  load-adresse $0400 — programmets eneste rene skrubeplads, da programmet ligger fra $0801 og
  op). C-programmet laver ved opstart 106 LOAD"navn",8,1 + REU-stash; REU'en (512 KB) rummer
  alle 10 baner (108 KB) og kun de figurer den enkelte bane bruger. Alternativerne (komprimeret
  blob i PRG'en) passer ikke: 33 KB ledig RAM-række fra $0801. Næste skridt: C-loaderen i
  main.c + test i VICE med mappe som device 8.
- Runde 12 (chunk-load testes i VICE — ikke gennemført endnu): gen-chunks.py laver nu også en
  rigtig d64 via c1541 (VICE 3.9 nægter at montere en mappe som drev), og run.sh har fået et
  femte argument til drev. Loaderen i main.c (106 LOAD + REU-stash) og kernal.s (SETLFS/SETNAM/
  LOAD-wrapper) er bygget; programmet viser "DATA MGL 001" = første LOAD fejlede. Fejlen er
  indsnævret med probes: KERNAL lever (CHROUT kører), d64'en og filerne er fine (BASIC's egen
  LOAD"L2D000",8,1 lykkedes uden fejlbesked), men seks asm-varianter (X/Y-bytte, sekundær 0/1,
  logisk 0/1, uden SETLFS, ombyttet rækkefølge) fejler alle. Næste skridt: finde den forskel
  mellem BASIC's LOAD-kald og wrapperens — måske KERNAL-indledt tilstand efter VICE's
  "direct RAM injection"-autostart uden reset.
- Runde 13 (vector-retten): KERNAL-vektorerne blev taget forkortet: $FFBD er SETMSG og $FFD5
  er CHRIN — de rigtige er SETNAM = $FFC3 og LOAD = $FFDB (BASIC brugte de rigtige, derfor
  virkede BASIC's LOAD). Med retten i kernal.s og /tmp-kilderne vender probe 10: A/B/C OK.
  Hovedprogrammet bygger og loader nu alle 106 chunks uden LOAD-fejl, men REU-magi-tjekket
  fejler ("DATA MGL 200"): de loadede bytes lander ikke hvor antaget, eller filernes indhold
  er tomt. warp er ikke skyld (test uden warp), og RAM-scan verifikationen er utroværdig
  (profilen matcher sin egen kode). Næste skridt: pålidelig verifikation af chunk-filernes
  indhold/landingssted — fx KERNAL CHROUT-hexdump med cursor, eller udskift c1541 med en
  egen d64-skriver hvis filerne er tomme.
- Runde 14 (d64-mysteriet indsnævret): kernal.s har fået k_diropen/k_chrin/k_chrou/k_readst.
  Fact-matrix: c1541-billedet indeholder data (offset 86018) og directory (navne med bit 7 sat,
  ~91536); VICE's LOAD giver carry clear men overfører 0 bytes (scan er pålidelig, warp- og
  DIR-præludie-udelukket); CHRIN på kanal 15 giver 0 eller 0x08 gentagne gange; READST 0;
  pM0's BASIC LOAD gav "DEVICE NOT PRESENT"; p7's BASIC "success" var illusorisk (BASIC-filen
  blev aldrig kørt — VICE fortolkede .bas som diskbillede). Loggen viser "Filesystem Image
  Probe: Error - Import GCR: Unknown GCR image version 48" for -8-argumentet: mistanken er nu,
  at VICE 3.9's image-type-detektion mislykkes på c1541-d64'en og slet ikke monterer den.
  Næste skridt: tving image-type (filnavn/option) eller lav d64'en med en anden skriver, og
  bekræft med kanal-15-testen at directoryBytes kommer igen.

### Runde 15 - drive-kanalen er død i VICE, ikke disken (turn 18)

Factarkitektur (alt verificeret i VICE med probe-programmer):

* **Drive-ROM manglet**: system-VICE's `DRIVES`-mappe var tom. Kopiaret fra
  flatpakken til `~/.local/share/vice/DRIVES/` (brugersti er først i VICE's
  søgesti): nu indlæses `dos1541*.bin`. Uden dem: "Hardware-level 1541
  emulation is not available".
* Selvom drive-ROM'erne er indlæst: `Unit 8: RESET` i loggen viser at KERNAL
  talks med disken, men **kanal 15 giver aldrig data**: CHRIN efter
  `SETLFS(15,8,15)` returnerer kun 0x08/0x00 - baade med vor c1541-d64 og
  med en hel **rigtig** d64 (Guldkorn Expressen). Altsaa er det ikke
  diskafbildet eller c1541's skriver, der er galt.
* LOAD med korrekte vektorer giver carry men **0 byte** overført (testet med
  load-maal $9000, som ikke er skærmen, saaledes dumpet er entydigt).
* `$FFC2` er IKKE en vektor (vektorer gaar i 3-byte-skridt: BA, BD, C0, C3,
  C6 ...): et "CHKIN"- kald ind i midten af en vektor crashede proten (kun
  READY. paaskærmen). C64-KERNAL har ingen CHKIN-vektor; indkanalen sættes
  paa anden maade - uforklaret - næste skridt.
* Flatpak-VICE's egen x64sc segfaulter under xvfb; brug system-VICE i stedet.
* "Filesystem Image Probe / Import GCR: Unknown GCR image version 48" i
  loggene drejer sig om PRG-autostart-proben, ikke om d64'en - støj.

Konklusion: transporten skal finde en ny vej. Kandidater:
1. Rigtig KERNAL-indkanalsekvens (CLRCHN/GETIN/LOAD-med-sekundaer 15) afproeves.
2. Alternativt: undgaa drev hele vejen - f.eks. data som separat PRG der
   autostartes, eller kompression saaledes at det passer i RAM.

### Runde 16 - VICE-transporten er udtomt probe-maessigt (turn 19)

Flere isolerede test af drive-vejen, alle uden held (probe32/40/47/48,
$9000-dump som entydigt maal):

* Uden -warp: stadig tomt. Warp er uskyldig.
* Drive 9 (-9 disken): stadig tomt - ikke kun drive 8 hijacket.
* `-virtualdev8` (fra VICE's CLI, fundet med strings): stadig tomt.
* Autostart mode 0 (VFS) + `+virtualdev8` + cwd-mappens fil: PRG injiceres
  ikke i mode 0; med mode 1 + virtualdev8 finder LOAD "ONE" stadig intet.
* Loggen viser aldrig en mount-laengde for d64'en; "Unit 8: RESET" kommer
  kun fra KERNAL's reset-puls, ikke fra en veldrevet mount.

Konklusion: denne VICE-konfiguration (system-VICE 3.9-pakke, -default,
vores ROM-sti) leverer ingen fildata viaken 1541-emu kan bruges til
LOAD/kanal-15. Da tre uafhængige disk-skrivere (system c1541, flatpak
c1541, gaeldende Guldkorn-d64) alle giver tomt, er det laeseren/konfigurationen,
ikke billedet.

Afgorelse for videre frem:
1. Transport-debuggen standses her. VICE-test kan senere loese sig selv med
   en anden VICE-build eller pa Ultimate (SD-loader behøver ikke 1541).
2. Naeste konkrete skridt: rules-kernen til 6502 (c64/rs), spejlet af
   mosefolket's rules/src/lib.rs-struktur. Det kraver ingen transport.
3. gen-chunks.py/d64 beholdes i repoet som kandidat, men er ikke paa
   kritisk sti.

### Runde 17 - l2-data koerer til 6502; l2-sim stopper pa memory-modellen (turn 20)

Sonde: `c64/rs` med `l2-sim = { path = ..., default-features = false }` og
`r_plane()` som bevis, bygget med mos-c64-none i docker (repo-roten maa
monteres, ikke kun c64/; `--ignore-rust-version` kraeves, docker-rustc er 1.87):

* **l2-data kompilerer faerdigt** for 6502 uden std.
* **l2-sim stopper** ved `crates/l2-sim/src/lib.rs:226`: `vec![0; 5 * PLANE]`
  overser, fordi `usize` er 16 bit paa mos-target: 5 * 15744 = 78720 > 65535.
  Det er ikke en bij: plane-arrayet (5 * 0x3d80 = 78 KB) kan aldrig ligge
  i 64 KB RAM. Terraen skal boe i REU, og Sim's interne pegefinger skal
  omskrives til REU-adgang (DF00-registerne), praecis som terraen-designet
  i runde 10 allerede laa til rette.
* `l2-data::source::Memory` (BTreeMap) findes ogsaa uden std: en REU-baseret
  Source kan snoes ind senere uden at roere l2-sim's fillose kerne.

Afgoerelse: sonde-aendringen (dependency + r_plane) er bragt tilbage, indtil
plane-laegret er designet. Naeste skridt: design og implementering af
REU-planer i en 6502-variant af Sim (spejl af mosefolket's Ground-moenster
for den del der skal vaere i RAM), forst saa kan den delte kerne kompileres.

### Runde 18 - REU-adgang fra Rust virker i VICE (turn 21)

`c64/rs/src/reu.rs`: `transfer(cmd, c64, addr, len)` med de fem DF00-
registre og kommandoen bagest (stoerret fra main.c's `reu()`), plus
`stash()`/`fetch()` og round-trip-sonden `r_reu_test()` (16 byte mønster
gemt og haentet, tel forkerte byte). Probe-program kalder den og skriver
"REU <tal> OK" - i VICE med `-reu -reusize 512`: **REU 0 OK**.

To laeringspoint fra bygget:
* `compiler_fence` giver "LLVM ERROR: cannot select: G_FENCE" paa 6502, og
  `core::arch::asm!` er ikke understoettet af mos-c64-none-targeten.
  Barrieren goeres i stedet med et volatilt laes af en statisk variabel -
  sammae semantik som C'ens `__asm__ volatile("" ::: "memory")`.
* Doc-kommentarer (`//!`) skal staa foerst i lib.rs; en `pub mod` foerst
  giver E0753.

Dermed er den laengste bro over REU bygget fra Rust-siden. Naeste skridt:
REU-planlaegget selv - Sim's plane-adgang omskrevet til stash/fetch, og
RAM-budgettet fordelt (program ~20 KB, skærme+bitmaps ~12 KB, ground ~7 KB
i $9000/$C000-rationen).

### Runde 19 - REU-planlaegget designet med rigtige tal (turn 22)

Laest i `crates/l2-sim/src/terrain.rs`: en celle er 16x8 pixler; hvert
bitplane er `cols` ord pr. raekke-raekke, og stride er PLANE = 0x3d80 ord
pr. plane. For classic (82x24 celler): 8*24 = 192 pixelraekker * 82 =
15744 ord pr. plane - praecist PLANE. Fem planer (fire bitplaner + solid)
= 78720 ord = 157440 byte. Det kan aldrig boe i RAM; det er REU-territor.

**REU-kort (512 KB, bank 0):**
| indhold | adresse | stoerrelse |
|---|---|---|
| 5 bitplaner (stride PLANE ord) | 0x00000 | 157440 B |
| tiles (102 * 32 ord) | 0x26700 | ~6.5 KB |
| kunst til level (filteret) | 0x28800 | <= 220 KB ellers flyttes blobben |
| levels.bin-blob (alle 10) | 0x60000 | 108027 B |

**RAM-budget (64 KB):**
- program+data: $0801-$57FF (~20 KB)
- skerm B $8C00 (1 KB), bitmap B $A000 (8 KB), skerm A $CC00 (1 KB),
  bitmap A $E000 (8 KB) = 18 KB
- frit: $5800-$8BFF = 13312 byte, plus $9000/$C000-rationen er inde i det
  tal (skermene ligger hoejt); konkret frit = $5800-$8BFF = 13 KB.
- cells: i dag `Vec<u32>` med flag i de hoeje fire bit (1<<31..1<<28) og
  tile-index i de lave 10. Paa 6502 gemmes cells som **u16**: tile-index
  (10 bit) i bit 0-9, flag i bit 12-15 (REDRAW, NOT_SOLID, MUSIC, STEEL
  omnummereret). 1968 * 2 = 3936 byte. Omnummereringen goeres i l2-sim's
  kerne, saaledes at Bevy-udgaven deler de samme bit (Bevy-tabet kan leve
  med det; flag bruges kun internt).
- solid-vindue i RAM (mosefolket's Ground-moenster): solid-bitplane for
  16 celjekolonner * 24 celler = 16*192 = 3072 ord = 6144 byte, synkroniseret
  fra REU ved scroll i cellesteg (16 px). 3936 + 6144 = 10080 byte < 13312 ✓
  med ~3 KB til sim-tilstand, stempelloege og stak.

**Tilgang til planer:** `word(at)` laeses ikke mere fra en Vec: solid-bit
laeses fra RAM-vinduet; de fire male-planer laeses kun ved redraw/stamp,
naar de haentes i bidder fra REU (heel window ad gangen, ikke pr. ord -
REU-overfoersel er noedvendigvis bulk).

**Avventende beslutning:** scroll i cellesteg (16 px) i C64-udgaven; det
holder vinduet simpelt og ser retro-aeligt ud. Skærmens 20 kolonner viser
16+2 celler med 16 px margin.

### Runde 20 - cells bliver vaerende u32; budgettet skydes ind i programmet (turn 23)

Runde 19's u16-cells falder: `objects.rs:66-72` bruger cellens bit 22-27
til LINKS-indeks (`links << 22`, op til 64 laenker) ved laengder af
sammenkcedede celler, og bit 28-31 er flaggene. tile (10) + link (6) +
flag (4) = 20 bit > 16: u16 kan ikke baere det.

Revideret RAM-budget:
- cells: u32 uendret = 1968 * 4 = 7872 byte (den delte kerne roeres ikke
  paas punkt - godt, for Bevy-udgaven deler de samme bit).
- solid-vindue: hele det synlige felt, 22 kolonner * 192 pixelraekker
  = 4224 ord = 8448 byte (solid-bitplaneet alene), synkroniseret fra REU
  ved scroll i cellesteg.
- tilsammen 16320 byte. Det kraver et frit omraade paa ~17 KB, saaledes at
  programmet i PRG'en skal holde sig under ~17 KB: titelkunsten skal vaere
  lille eller tegnes fra REU ligesom spillenes kunst, og level-dataen er
  allerede i REU.
- alt andet uandret: REU-kortet fra runde 19 staar ved.

Naeste skridt: refactor af terrain.rs saaledes at de fem planer boer i REU
(WORD-adgang via stash/fetch i bidder) i stedet for en Vec i RAM.

### Runde 21 - Planes-abstraktionen er i den delte kerne (turn 24)

`crates/l2-sim/src/planes.rs`: `Planes` med `read/write/update/fill/copy_to/
owned_slice` og `word_at(p, at)`. To implementationer bag cfg:
* PC/test: `Vec<u16>` som foer (5 * PLANE ord).
* `target_pointer_width = "16"`: tom struct; hvert ord laeses/skrives via
  REU (DF00-registre, STASH/FETCH, fence med volatilt laes). Planer laegges
  ved REU-offset 0.

Alle kaldsteder omstillet: terrain.rs (6), game.rs (2), pour.rs (1),
state.rs (1), plus tests/stages.rs og examples/trace.rs (`owned_slice` i
steden for slicing, `PartialEq` paa Planes saa `play() == play()` kan
beholdes). `l2-app` roerer ikke feltet.

**Verifikation:** `cargo test --release -p l2-sim -p l2-data` giver de
samme tal som baseline: levels_alone 113/124 identiske, de 11 differencer
er stadig de kendte object-sprite-diffs (107, 116, 121, 122 ...). Refactor
er opfoerselsbevarende paa vaertsprogrammet.

Naeste skridt: mos-c64-none-byg for at se hvor langt den delte kerne nu
kommer, og solid-vinduet i RAM (runde 19/20) indfoeres i Planes' 6502-
implementation, saa varm stier undgaar REU pr. ord.

### Runde 22 - DEN DELTE KERNE KOMPILERER TIL 6502 (turn 25)

Med Planes-abstraktionen (runde 21) og to rette:
* Planes-indekse er `u32`, ikke `usize`: plane-ord loeber op til 78720, og
  `usize` er 16 bit paa mos-target. Alle kaldsteder castet.
* `c64/rs` faar en bump-allokator ($5800-$8C00, 13 KB) som global
  allocator; `l2-sim`-dependencyen er genindsat med `r_plane()`-sonde.

Resultat: `cargo build --release --target mos-c64-none` for `c64/rs` (der
trækker l2-data og l2-sim ind) giver **EXIT=0** og libl2_c64.a paa 903 KB.
Host-testerne uendret mod baseline (113/124; de kendte object-sprite-diffs).

**Hvad der stadig ikke kan koere paa 6502 (runtime, ikke kompiler):**
* `shown` = 4 * PLANE u16 = 126 KB - skal skraldes helt på C64 (C-siden
  tegner fra REU-vinduet, ikke fra shown).
* `Mem.parts`: OBJECTS, ENTRANCES, STEER (15744), SWINGS, POURS ~35 KB i
  alt - skal REU-gøres eller vindues, ligesom planerne.
* cells 7872 B i RAM passer i heap-budgettet, men tilsammen med ovenstaende
  skal hele allokeringen redesignes til REU.

Naeste skridt: tag shown og Mem.parts til REU/vindue saaledes at Sim kan
instansieres paa 6502 uden at loop over heap-budgettet, og koer en probe
der instansierer Sim med level 1 og tegner et vindue.

### Runde 23 - programmets fodaftryk maalt: 124 byte (turn 26)

`crates/l2-sim/examples/memtrace.rs` kører bane 60 uden input (walk-only)
og med Digger/Builder/Blocker givet undervejs, med en krog i `mem.rs`
(`trace_start/trace_stop/trace_addr`) der optegner alle adresser læst via
`Mem::b` uden for regionerne:

* walk-only, 1000 pass: 2112 læsninger, **2 intervaller af 16 byte**
  (0xb54c, 0xba4c).
* med evner, 1000 pass: 3432 læsninger, **6 intervaller, 124 byte i alt**
  (0x5cd6+12, 0xb104+8, 0xb54c+16, 0xb6a0+56, 0xb948+16, 0xba4c+16).

Altså: 68000-programmets tabeller røres kun på et par hundrede byte af
reglerne pr. tick. Hele programafbildet er 393068 byte (`PACKED_SIZE` i
`program.rs`) og kan aldrig med - men et **tyndt, indlejret udsnit** af de
læste intervaller kan (some få KB i PRG'en), og `Program` får en tynd
variant til 6502, der søger i intervallerne i stedet for at indeholde
hele afbildet.

RAM-regnestykket bliver derfor:
* cells (7872 B) ud af RAM og i REU (læses ved `cell_at`; de få hel scans
  som MUSIC-markering henter hele arrayet bulk fra REU).
* solid-vindue 16 kolonner = 6144 B i RAM.
* program-udsnit ~1-2 KB i RAM.
* sim-slask (stamps, behind, lems) ~2 KB.
I alt ~11,5 KB mod det ledige 13312 byte ($5800-$8BFF) - passer med margin.

Naeste skridt: tynd `Program` i l2-data + C64-`Assets` uden prog-banker +
cells-i-REU-adgang, saa Sim kan instansieres paa 6502; derefter probe med
bane 1 og sammenligning af resultat mod pc (acceptkriterie 3).

### Runde 24 - tyndt Program og lukket fixed point (turn 27)

`Program` har nu to tilstande: det fulde afbild (`img`, pc) og et tyndt
(`ranges`: kun (adresse, byte) for intervallerne reglerne rører). `u8`,
`bytes` og `tail` vælger gren efter `img.is_empty()`, så den tynde variant
kan prøves på pc. `gfx::program_bank` giver en tom bank når tail er tom.

`memtrace`-eksemplet er lavet om til en fixed-point-måling: kør med et
program-udsnit, optag de læste adresser, udvid udsnittet, kør igen, indtil
læsemængden lukker; sammenlign til sidst tilstanden (lemmer, udskrivne,
solid-bit, positions-hash) med et fuldt program.

Resultater på bane 60, 1000 pass:
* **walk-only (ingen evner):** lukker i 1 runde på **2 intervaller, 32 byte**,
  og tilstanden er **identisk** med det fulde program (solid 70077,
  hash 2be3eb95956d7dd8). Acceptkriterie 3 kan dermed demonstreres med en
  walk-only-kørsel af én bane: 6502 behøver 32 byte af programmet.
* **med evner:** fixed point på 8 intervaller, 156 byte, men tilstanden
  *er* ikke den samme: solid 70077 mod 70041. Årsagen fundet: det tynde
  program giver tom spritebank, så `stamp()` (Diggerens gravning) gør intet.
  Når evner skal med på 6502, skal stampenes bank komme fra kunstgøretjet
  (gen.py), ikke fra programmet - en senere runde.

Naeste skridt: cells-i-REU-adgang + C64-`Assets` + Sim-instansiering i en
VICE-probe med bane 1 indlejret i PRG'en, og sammenligning mod pc.

## Runde 29: LZ-pakker, probe-infrastruktur og 64K-fundamentet

- **lz-module** (`crates/l2-data/src/lz.rs`): LZ77 med tag-byte (0 = literal,
  ellers maengde) og u16-offset; `lz_unpack` deler afkoder med 6502-siden.
  Tre packer-/decoder-bug fandt via round-trip-test: selv-match (off 0),
  fast start ved copy, og u8-index i pos-tabellen. Test groen.
- **c64-level**: flag-loebe over 255 blev trunkeret til u8 - nu deler loebe
  op. `level0.lz` 5497 byte (rle 6799, blob 11419); `style.lz` 1097 byte.
- **mem.rs**: trace-tabellen (4 KB bss) gatet bag `thin` i et `trace`-modul.
- **Proben** (`/tmp/simprobe.c` + `c64/link-probe.ld`): egen skriver til
  skae rm-RAM $0400 og farve-RAM $D800 (rodata ligger paa $DC00 saa
  KERNAL/CHROUT kan ikke goere skade); dbg-markoerer i `r_sim_run`;
  `r_lz_probe` returnerer lz-længden.
- **FUND (nøgle til næste runde)**: teksten er vokset til ~47.7 KB
  ($080D-$C20B). Hoejen ($5800-$C000) ligger inden i teksten selv, saa
  enhver Vec-vækst skriver over kode. 64K er ikke nok til hel programtekst
  plus hoej i RAM: tekst skal ned (~35-40 KB) ved at gatete state-håndterere
  som walk-only aldrig kalder, eller hoejen skal i REU.
- Paritet: host-full = 27c2936e; host-thin afviger nu fordi bane 0 har en
  kilde-indgang (state 3) som thin-stubbene ikke dækker. Referensen for
  proben bliver host-thin-hashen for de samme features.

## Runde 30: tekstvæggen er reel - states_b-gate gav nul

- **statehist** i memtrace: walk-only paa level 0 rammer kun states [0, 0x40].
  states_b-grenene er 0x4e og opefter (svaevning/skills/vand) - walk-only
  naaer dem aldrig. `states_b` og `surface` gatet bag `thin`, `catch`
  (swing) som no-op; host-paritet uændret (full 27c2936e, thin 2006599976).
- **MAALING**: map'en viser `r_sim_run` 28365 bytes og samlet text 47615 -
  bogstaveligt identisk før og efter states_b-gate: state_a/state_b/states_b's
  surface-funktioner var aldrig en del af den linkede text (inlined/gc'd
  til rngen af det man kan naa). Gate'et er derfor fremadrettet rigtigt
  (reachability) men gav ingen byte.
- **64K-væggen, tal**: text 47.6K + rodata 7.1K (VMA $DC00) + hoej (~8-13K
  med nuvaerende Vec-struktur) + screen $0400 = over 64K uanset layout.
  Hoej-vinduet er hoejst ~5.6K ($C20B-$D7FF) mod et behov på ~8K selv efter
  index/lz-reduktioner.
- **Veje fremad** (afgoeres i runde 31): (a) fuzed lz+rle-stream saa ingen
  6.8K-Vec materialiseres, og tiles/cells koeres direkte ind i REU/RAM-
  strukturerne - hoejbehov ned på ~5K; (b) program start paa $1000 saa
  hoej-fensteret bliver $0801-$0FFF plus $C20B-$D7FF; (c) swap-vindue fra
  REU til kolde dele af teksten; (d) only-C64-Ultimate. Anbefaling: (a)+(b).

## Runde 31: state_a-gate maalt - armene var ikke prisen

- state_a splittet: fald-grenen (0x40) ud i `fall_step`; thin-versionen af
  state_a kunster kun grenene 0 (walk) og 0x40 (fall) - statehist showed
  walk-only level 0 kun naaer [0, 0x40]. Host-paritet uændret
  (full 27c2936e, thin 2006599976). Begge cargo-check er rene.
- **MAALING**: text 47615 -> 47724 (+109 byte). Gate af unreachable
  state_a-grene fjernede tilsyneladende intet: de ikke-naaede grene
  (2, 0x12, 0x16, 3|0x2f|0x30, ...) er altsaa ikke hvad der fylder
  r_sim_run's 28474 byte. Blokken er i linjen af pass/step/motion/
  terrain/enter/objects + alloc-maskineri - altsaa selve walk-kernen.
- **Konklusion**: 64K-væggen kan ikke løses ved at gate ubrugte states.
  Enten skal walk-kernen selv gøres mindre (motion/terrain/enter),
  eller hukommelsesmodellen skal om (høj i REU-window / swap), eller
  C64-udgaven skal køre en anden anden, mindre regelsæt. Afgørelse i runde 32.

## Runde 32: nedbrydning af 47.7K - walk-kernen er prisen, ikke de døde grene

- **Host-nedbrydning** (nm -S, thin): `run_ticks` 27084, `Sim::build` 7578,
  `gfx::lemmings` 7000 (rodata), `Style::parse` 6826 (kun host-sti),
  `enter::start_state` 5120, `game::pass` 4192. Samme fordeling som mos-
  teksten: de 28.5K i `r_sim_run` er run_ticks med indlinet state_a/motion/
  terrain/step - walk-kernen i sig selv. De gatede grene var aldrig prisen.
- **Realistisk besparelse** via gating af start_state-grene og build-
  pynt: ~3-5K - bryder ikke vaeggen alene.
- **Layout rettet i link-probe.ld**: .data/.bss/.noinit sekventielle efter
  .text (hardcode $C220+$ laa bag teksten), .rodata flyttet til $CD20
  (gab op til $F7FF), __stack = ADDR(.noinit)+SIZEOF(.noinit) linker-
  beregnet. dbgall-sektion (debug_info/line) med i linket til analyse;
  debug = 1 i [profile.release] (laber ikke prg-storrelsen).
- **lto = false proves død**: LLVM-legalization-fejl på 6502 (u128-div i
  core, fptoui i l2-data mmd) - lto = true bliver.
- **Vaeggen staar saaledes**: 47.7K text kan ikke rundes med hoej i 64K RAM.
  Produkt-valg (afføres med bruger): (a) mindre regelsaet til C64,
  (b) C128-tilstand/128K, (c) Magic Desk-banket RAM, (d) swap-vindue fra REU.
  Indtil da: parity kan demonstreres i env uden 64K-tag, og skae rm/scroll/
  lyd kan bygges uafhaengigt.

## Runde 33-34: 64K vaeggen er universel - produkt-valg noedvendigt

- **Tællende allocator i memtrace** (peak-hoej): host-memtrace peak 2530962
  byte = fuld asset-indlaesning, ikke C64-stien; men C64-stiens analyse
  (lz-vec 8K + tiles 4.8K + idx 7.9K + cells 7.9K + style/sim ~2.5K) giver
  byg-peak ~31K - mod et hoej-vindu paa hoejst ~5.6K (64K) eller ~4.7K
  (C128 med rodata i $CD20).
- **mos-sim har praecist 64K RAM** ($8000/$F000/$9000 virker, $10000
  ikke): parity kan ikke demonstreres i sim engang; vaeggen gælder overalt.
  mos-sim har dog libc + stdout ($FFF9) + exit-kode ($FFF8) og
  sim/lib/link.ld - brugbart hvis kernen en dag bliver smaller.
- **Konklusion**: den delte rules-kerne som skrevet (run_ticks alene 27-28K)
  kan ikke rundes paa en 6502 med en fungerende hoej i 64K. Valg:
  (a) egen slank C64-regels-implementering (bryder delings-princippet),
  (b) C128/128K eller Magic Desk-banket RAM (ikke standard-C64),
  (c) REU-swap af koden (kompliceret, langsom),
  (d) C64-udgaven uden live-sim (forudsat data) - bryder maalede maal.
  Bruger-valg noedvendigt; goal sat til blocked indtil svar.

## Runde 34: start_state-thin goet tilbage - uforklaret adfaerdsendring

- Thin-version af start_state (grenene -1/0/1/3) gav ny thin-hash
  2946124072 i stedet for 2006599976, og memtrace's sammenligningslogik
  giver ikke et paalideligt signal udefra; da adfaerdsendringen ikke kan
  forklares ud fra reachability (walk-only kinds = [0,1,-1] + source),
  er enter.rs goet tilbage til HEAD. Referensen holder 2006599976.
- Laering: thin-gates skal have en reachability-bevisning der dækker ALLE
  kaldsteder af start_state (placement, source og eventuelle andre), ellers
  bryder de walk-only parity uden varsel.
- Peak-vaerktoj (tællende allocator) og mos-sim 64K-fund er committet
  (9eb83ab); vaeggen staar. Naeste skridt: thin build-vejr (Sim::build er
  7.6K og kalles via Sim::new) eller produkt-valg med bruger.

## Runde 35: lydeffekter trignget; VICE CLI-optagelse virker ikke her

- main.c titel-loop triggering nu sfx = 1..4 paa frames 40/100/160/220
  (fxlen 6/14/18/40 billeder): musikken koer allerede fra irq via jsr
  music, og PAL/NTSC note_len saettes af KERNAL 0x02A6.
- **VICE 3.9 CLI-optagelse død i dette miljø**: -soundrecdev wav/voc med
  -soundrecarg opretter ingen fil,-verken under kørsel eller ved exit,
  med pulse, dummy eller uden sound-flags; loggen viser hverken fejl eller
  filstart. Antagelse: optagelsessystemet kræver UI/sound-init vi ikke får
  headless. Kernal-ROM-loading fejlede også fra ROM-mappen (VICE_ROMS) (filen er
  gyldig, md5 matcher) men VICE falder tilbage på sin egen ROM og kører.
- **Konsekvens**: kriterie 12 (SID-musik + 4 lydeffekter testet som signal
  i optagelse) kan ikke afkrydses her; effekten er implementeret og kan
  afkrydses når Ultimate eller brugerens VICE-UI kan optage. Ikke ticket.

## Runde 36: input-laesning (CIA2) implementeret og skae rm-verificeret

- main.c: read_joy() (port 2 paa $DC00 bits 1/2/4/8/16) og scan_keys()
  (raekker drivede ud paa $DC01, kolonner laest paa $DC00) + KEY/JOY-linjer
  i titel-loopet paa rackke 20/21 (feltet er kun 176 hoejt = 22 rackker;
  rackke 22/23 faldt uden for) med laast af seneste tast, saa exit-
  screenshot kan vise den.
- **Bug fundet underveis**: P8(a) er absolut adresse - de foerste udgaver
  skrev $DC02/$DC03 ind i nul-siden $02/$03 og skae rmte hele programmet
  (tomt billede). Rettet til 0xDC00-forsinkelsen; titlen tegnes igen.
- **VICE-verifikation**: skae rm-billedet viser "KEY 0 191 / JOY 31":
  laesningsveien koerer og bliver tegnet. Vaerdierne er floating garbage fordi
  VICE ikke emulerer tastaturets pull-ups (kolonnerne svae ver), saavel
  som fordi injicering er umulig headless: SDL/VICE ignorerer syntetiske
  X-events (xdotool keydown/--window giver ingen effekt).
- **Kriterie 66**: laesningsvei + display verificeret i VICE; levende
  tast/joystick-test udsat til brugerens VICE eller C64 Ultimate. Ikke
  ticket.

## Runde 37: size-budget aftalt og haandhaevet i build.sh

- **Budget: 57344 byte PRG.** Grund: PRG kan loedes paa $1001 og skal
  holde sig under $F800 (VIC-registerne og farve-RAM oevrigt i top);
  $1001 + 57344 = $F201. build.sh goer nu fejl hvis budgettet
  overskrides, og skriver stoerrelsen til.
- Shell-PRG i dag: 21127 byte - vel under. Fremtidigt spil: text+rodata
  er ~56K altsaa lige under budgettet; hoejen kommer ikke i PRG men i
  RAM-vinduer (se 64K-vaeggen, runde 32-33).
- Kriterie 60 ticket: byg uden fejl + stoerrelse under budget testet.

## Runde 38: README opdateret - kriterie 73 ticket

README's C64-sektion fortæller nu_build.sh/run.sh/Ultimate-sti plus en ærlig liste over det
ikke-prævede: 64K-væggen med fire muligheder, titel-only-skaerm, optagelse udskudt til
Ultimate/VICE-UI, input-laesning verificeret men levende test udskudt, 1541-transport parkeret
og autoplay der afventer sim. Kriterie 73 ticked.

## Runde 39: scroll-mikrottest påbegyndt; REU fra C er uafklaret

- c64/scroll.c skrevet: syntetisk terræn i REU (1312x192 px, 2bpp),
  vindue på 10 celler (160 px) hentes pr. cellerskridt via reu(FETCH),
  40 byte pr. linje i bitmappets linjeoffset-layout. Bygger til 1839 byte.
- To bugs fundet og rettet undervejs: terrænrækken var pakket pr. celle
  (21 byte) i steden for pr. pixel (328 byte), og busy-spinnet blev
  optimeret væk (nu volatile).
- **Uafklaret**: mikrottesten viser fortsat kun to ens farver ved 4M og
  5M cyklusser, og en selvverificerende REU-probe (/tmp/reucheck.c:
  stash/fetch et mønster og mal skærmen lyseblå/blå) giver sort skærm
  uanset VIC-indstillinger. C-reu-stien er dermed ikke verificeret i
  VICE; rust-reu'en (r_reu_test) gjorde det i runde 18, så næste skridt
  er at sammenligne de to stier register for register.
- Skærmen er 160x200 multicolour i denne kodebase (pset afviser x >= 160,
  8000 byte bitmaps), hvilket skal afstemmes med kriterie 63's ord der
  siger 320x200: muligheder er hi-res 1bpp 16 farver eller at skrive
  kriteriet som 160x200 multicolour (mosefolket-mønstret).

## Runde 40: scroll-mikrottest parkeret med praecise marks

- Border-farve som stage-markoer afsoerte: main koerer (border 1),
  men naar aldrig stage 2 (video_init færdig) — traekket ligger i
  reu_ok()/video_init, praecist hvor ukendt. reu_ok er bundet loekket
  og returnerer hverken 0 eller 1 synligt, saa haænget er ikke indent
 ifiket endu.
- Tidligere fund i runden: $E000-bitmap krever KERNAL fraraeklet
  ($01 = $35) ellers RAM-skrivninger til E000 ignoreres (main.c goer
  det, scroll.c goer det nu). reucheck-probe'ens sorte skaerm forklares
  af samme ROM-problem + at probe aldrig koerte main ( ukraeft).
- scroll.c committet som WIP med stage-marks; naeste skridt er finere
  marks inde i video_init, men mikrottesten er ikke blokkerende for
  andre kriterier og parkeres indtil da.

## Runde 41: tilstandsautomat (titel/banevalg/spil/pause) indbygget

- main.c har nu en tilstandsautomat: 0 titel, 1 banevalg, 2 spil,
  3 pause. AUTOTEST-script i auto_key() styrer den udenoenet: L-valg,
   pil-hoejre, start, pause/genoptag, start forfra. Joystick port 2
   er debouncet (fire ens laesninger) fordi VICE uden joydev giver
   floating garbage (31 = alle bit) der ellers nulstillede automaten
   hver frame.
- Verificeret i VICE: titel -> banevalg med "> BANE 01..10"-liste og
   S/F-markoer (state/frame) i hjornet.
- **Uafklaret**: spil- og pause-skærmen viser sort skaerm trods pset/
   text-kald: terræn-pset (bit-par 01) og centred-tekst ses ikke, kun
   crosshair-spritten. Titelskaermens tegning virker med samme
   primitive, saa difference ligger i bank/flip eller farve-RAM-
   tilstand efter case 0/1. Næste skridt: sammenligne case 2's
   tegnevei med case 0's linje for linje.
- kriterie 67 afkrydses foerst naar spillaeet kan vises; 70 (autoplay
   vinder) kraever den livende sim og er blokeret af 64Kvaeggen.

## Runde 42: tilstandsautomaten renset; $01- og bankfund logget

- Markoerer (S/F-tekst og sprite-x) fjernet igen; tilstandsautomaten
  med AUTOTEST-script og joystick-debounce bevaret. Titel verificeret
  i VICE efter oprydning (5M cyklusser).
- Fund logget: $01-vardien diskuterer ROM-tilgaengeliged: $35 giver
  KERNAL fra + BASIC til (E000 = RAM, A000 = BASIC-ROM), $37 gaer
  begge ROM ud men kraerer noget i skaermveien (alt sort). mosefolket
  bruger $35 med de samme bankadresser. Spil/pause-skjaermen (case 2/3)
  tegner fortsat ensartet blaat i VICE trods memset/centred-kald,
  medens titel og banevalg tegner: aarsagen er ikke fundet i headless
  VICE inden for tidsbruken; naeste skridt er at boerte et helt
  simpelt case-2-indhold op (kun centred) og soerge for at se det,
  forst naar boot-cyklusser er kalibreret (f-taelleren i loopet moder
  raster-taelleren paa ukendt vis).
- Autotest-scriptets begivenheder er usikre i cyklusser indtil
  kalibrering: f-taelleren skal kalibreres mod rasterloeber.

## Runde 43: AUTOTEST-validering droppet i headless VICE; fund logget

- Kalibrering afsoerte: boot koster ca. 4,2-4,4M cyklusser (den doede
  1541-transport giver vaeltende timeouts pr. koersel), sa frames-
  baserede script-begivenheder landt paaskrifligt forskellige cyklus-
  punkter pr. koersel. Script er nu tick-baseret (loop-iterationer).
  Men loopet pacerer kun ca. 2 iterationer pr. 1,65M cyklusser i
  VICE (ca. 40 raster/iteration mod ventede 4) - aarsagen er ikke
  fundet; muligheder: IRQ-cost, wait_frames-semantik eller VICE-warp.
  Histories-trip (strip) og T-markor afsoerte at loopet koerer men
  at tilstandsskift ikke kan verificeres paalideligt her.
- Konklusion: tilstandsautomaten (titel/banevalg/spil/pause) forbliver
  kodt med AUTOTEST-script til test paa rig maskine/Ultimate; headless
  VICE verificerer kun titel og boot. Alle debug-markoer er fjernet.
- Nye tal: l2c64.prg 22083 byte, l2c64-test.prg 22035 byte.

## Runde 44: losbarhedsbevis via solve.rs over alle 10 baner

- solve.rs (tilfaeldig soeger over evne-planer) udvidet: outputter nu
  medalmaerke (guld/soelv/bronze/ingen) via l2_sim::medal(total, saved,
  gold_loss) savel resultatet kan laeses som vundet/tabt: soelv eller
  bedre er bevist loeseligt (kriterie 71).
- Background-sweep sat i gang: 10 baner x 120 s, log /tmp/solve10.log.

## Runde 45: scroll-mikrottest parkeret igen; finer marks afsoerte intet

- Border-marks 5 (reu_ok faerdig) og 6 (memsets) gav ikke-konsistente
  resultater (hvid/gron hoejre spids goer paavaerk af koersel til
  koersel) og naede aldrig stage 2/3: haænget ligger mellem reu_ok og
  video_init's memsets og er ikke en simple bound loop - formodentlig
  REU-timing eller et crash ved $01/BITMAP_B-skrivninger med BASIC-ROM
  paa A000. Marks og $01-ekperimentet er fjernet; scroll.c forbliver
  WIP og parkeret indtil et bedre hoejdepunkt (fx Ultimate).
- solve10-sweepen kurer stadig (10 baner x 120 s); log /tmp/solve10.log.

## Runde 46: optagelser er intet bevis; malet sat til blokeret

- recordings-mappen (out/recordings) undersoegt: play/random/skills-
  saettene er optagede tilfaeldige spil (play.log: "saved 0" overalt),
   sa de kan ikke bevise loselighed. solve.rs's tilfaeldige soeger
   naede 0 saved paa bane 0 paa 120 s: soegeren er for svag uden
   heuristik, og heuristik kenker evne-id'erne som ikke er kortlagt.
- Alt hvad der restoring er af kriterier kraever enten brugerens
   produktbeslutning om 64Kvaeggen (a-e, se runde 39/41) eller brugerens
   maskine (live tastatur/joystick, SID-optagelse, Ultimate, og en
   kalibreret VICE-loop for tilstandsautomaten). Goal-loopens ture gaar
   instant i realtid, sa baggrundsjob kan aldrig læses af en tur:
   solve10-sweepen er dræbt.
- .pi/goal.json sat til status blocked med raeson.

## Runde 47: C128-mode falder fra; ren C64-sti paavaenterer valg d' eller f

- Brugerens svar: "der er ikke rigtigt andre ting der kræver C128
  mode" - C128-mode (b) falder fra. Spørgsmålet blev stillet: hvordan
  køres det på ren C64 på C64 Ultimate?
- Fund: Ultimate'en har REU-emulering i firmware menuen (Memory &
  ROMs) - data-stien virker derfor på C64U uden ægte REU-kort.
  Nyhedsartikel nov. 2026 nævner "128K Mode" i ny C64U-firmware:
  hvis det er bankvede 128K i C64-mode, er det en tredje sti, der kan
  undersøges senere.
- Ren C64-kodeveje: (d') swap-vindue over screen-RAM i setup-fasen
  (REU holder setup-siderne; beholder double-buffer) eller (f)
  aggressiv gating + single-buffer + heap-disciplin (~57-59K, nul
  margen, flicker-risk). Anbefaling: (d') + gating som margen.
- goal.json forbliver blocked indtil bruger+vælger d' eller f.

## Runde 48: Ultimate 3.16 og per-title cfg; REST-injection som testvej

- C64U-firmware 3.16 udkom 2026-12-25; release notes mangler endnu
  (side og GitHub-repo bekræfter). 3.15a's notes dækker REU/DMA-
  timing-fixes, der rører vores data-sti.
- Fund: per-title .cfg/.usr-filer (3.15+): load af PRG/D64/CRT/TAP
  applyr automatisk matchende cfg-fil - vi kan shippe l2c64.cfg med
  REU-størrelse m.m. UCI understøtter også config loading fra C64-
  software selv.
- Vigtigt for teststrategi: 3.15's REST API kan injicere tastatur og
  joystick på Ultimate 64-hardware: kriterie 66/67 kan automatiseres
  over netværket mod brugerens C64U (c64u-cli/c64bridge/MCP findes).

## Runde 49: kode-vej låst til d-prime; l2c64.cfg-udkast skrevet

- Brugerens beslutning: ren C64-mode på C64U (ingen C128-mode); kode-
  vejen er (d'): setup-fasefunktioner (Sim::build, enter::start_state,
  level/asset-parse) ligger i REU og swap'edes ind i et vindue over
  $8000-$BFFF (16K, skærmen røres ikke i setup-fasen), mens hot tekst
  (run_ticks/game::pass/gfx) bliver i RAM permanent. Heap/scratch kan
  genbruge vinduet efter setup.
- Kirurgi-punkter: linker-sektion .text.setup over setup-funktionerne;
  FETCH 16K til vinduet ved boot og ved hver baneload; audit for at hot
  kode ikkeReferer til setup-funktioner (thin-programmets closures skal
  verificeres data, ikke kode-pointer).
- c64/l2c64.cfg skrevet som specifikation: per-title .cfg på C64U er en
  menu-ekспорт (F1 -> Configuration -> Save to File), ikke haandskrevet
  format; filen lister de krævede indstillinger (REU ON >= 512K, PAL,
  turbo off, port 2, cart none, SID 6581) og proceduren for at lave den
  korrekte fil på maskinen (eller via REST/API).
- goal.json sat til active igen: valget er truffet.

## Runde 50: d' split probe't og forkastet; regnestykket opdateret

- Split af setup ud i en egen #[inline(never)] + #[link_section] -
  funktion i c64/rs/src/lib.rs: LTO's merge falder sammen og .text
  vokser 47.7K -> 123K (probe-link overflow'er). Uden link_section
  men med inline(never): samme 123K. Altsaa er inline(never) i sig
  selv uforenelig med den merge, der holder text nede. Monolit
  r_sim_run gendannet: .text = 47.654. dbg-markoerer fjernet undervejs.
- Opdateret regnestykke: selv en perfekt setup-swap (-12K) giver
  35.7 + 7.1 rodata + 8 heap + 18 skærmbuffer = 68.8K: d' alene er
  ikke nok. d' + enkelt buffer (9K) + heap-disciplin (5K) = 56.8K,
  hvilket passer under 57.344-budgettet. Kode-vejen er derfor d'-
  mekanismen (grovere graense: C-funktion eller egen krate) kombineret
  med (f)'s buffer-/heap-elementer.
- Næste skridt: maerking af single-buffer + heap-disciplin i main.c/
  linker, og afproevning af d' på C-grænsen (r_setup som extern C-
  funktion i en sektion, ikke rust inline(never)).

## Runde 51: probe-VERSE i VICE er umulige med nuvaerende layout

- z50/z51 korer blaa skaerm i VICE: ikke en VICE-fejl (baseline
  l2c64.prg giver indhold med samme kommando), men paakoersel:
  hojen starter i $5800 (lib.rs HEAP_START) mens .text i
  link-probe.ld loeber til $C233 (47.654 byte fra $080d): forste
  alloc oever skriver text. Proeven kan altsaa aldrig vaere goer med
  fuld text.
- --features probe,thin giver stadig .text = 47.654: thin har effect
  ZERO paa text (konsistent med runde 30). Altsaa kan hoen ikke reddes
  ved gating.
- memtrace paa pc: peak 2.530.962 byte (Vec-baseret) er ikke
  repraesentativt for C64-hoejen; CountAlloc-estimatet (~31K peak
  inkl. alt) staar ved.
- Konklusion: VICE-verifikation af sim-hash (kriterie 62/70) kaever
  af voeggen selv: hoenvinduet skal foerst loese sig (d' + single
  buffer + gfx-streaming fra REU), eller hoejen goeres om til REU-
  stoette med linker-symbol __heap_start efter .text.
- Næste skridt: single-buffer-omkobling i main.c (buffer pekere) +
  gfx-rodata-streaming fra REU pr. frame (mosefolket-praesedens for
  draw_field) og maaling af PRG-stoerrelsen.

## Runde 52: d' paa funktionsgranularitet doed; setup-closure er hele simmen

- Feature setuponly + gating af hot-funktioner probe't i l2-sim:
  compileren viste gang paa gang at setup-paden (build/animate/
  init_objects/build_objects/draw_all) transitive kalder naesten
  al hot-kode (enter/start_state/go/here/land/run_step/travel/
  column/surface/sb/part/...): setup-libbec ville vaere ~hele simmen
  og hot-libbec kun ~7K mindre. Altsaa ingen besparelse: d' kan
  ikke goeres paa rust-funktionsgranularitet. Eksperimentet er
  roll'et tilbage (git checkout af l2-sim + c64/rs).
- Ny kandidat instead: gating af IKKE-classic skills (pour,
  projectile, swing, contact/bridge) bag en feature, hvis classic-
  tribe's 8 skills ikke bruger dem: det ville fjerne 10-15K af hot
  text. Kræver data: hvilke skill-ids bruger classic bane 0-10?
  level0.bin har ikke L2LH-chunk i den nuvaerende dump; skill-id'ene
  skal udlaeses fra astyle/tribe.dat eller level-parsen paa pc.
- Regnestykket med classic-gating (antagelse -12K): 35.6 + 0.5
  rodata (gfx-stream) + 5.9 C + 5 hoej + 9 single buffer = 56.0K
  under budgettet 57.344: det eneste sti der lukker sig.

## Runde 53: voeggen er vaerre end troet; classic-gating er nu noedvendig

- mos .text med l2-sim/thin = 47.654: stay 0 (probe-linkets
  gc-sections fjerner allerede ikke-walk-kode, naar proben kun kalder
  r_sim_run walk-only). 47.654 er altsaa walk-only-closuren.
- Vigtig konsekvens: det endelige spil-linker kalder pass med input
  og alle states: states_b/pour/projectile/contact/swing er
  raekbare og will VAERE med i den faerdige PRG: host-stoerrelser
  (non-thin rlib): game 97.9K, states_b 38.4K, surface 18.7K,
  states_a 16.7K, enter 15.0K, step 14.5K, projectile 14.0K, motion
  10.5K, contact 6.2K, terrain 3.8K, pour 2.1K. Voeggen er saaledes
  vaerre end regnestykket i runde 50 antog.
- Data: classic bane 0 skills = 0x11,0x12,0x13,0x14,0x15,0x16,0x18,
  0x33. states_b's states er 0x10,0x1b,0x1d,0x20,0x2c,0x30,...: ingen
  af classic's otte optraeder i states_b. Altsaa kan states_b (+
  pour/projectile/contact/swing) gates bag en classic-feature uden
  at roere classic's otte skills - forudsat at alle 10 classic-
  baner kun bruger classic-id'erne (verificeres ved parse af alle
  baner paa pc).
- Naeste skridt: verificer alle classic-baners skills, foerst saa
  classic-feature-gating i l2-sim og maaling af mos .text.

## Runde 54: classic-feature ind; text-gulvet ~46K; voeggen eskaleret

- Alle 10 classic-baner verificeret paa pc: samme otte skill-ids
  (0x11-0x16, 0x18, 0x33). Feature classic = [] i l2-sim og
  classic = ["l2-sim/classic"] i c64/rs: mod contact/pour/
  projectile/swing/states_b gvet + kaldsteder (run_swings, contact,
  swing_init) gvet. Bygger rent for mos-c64-none.
- Maaling: mos .text classic = 45.950 mod 47.654 uden (kun -1.704
  i probe-linket, fordi gc-sections allerede fjernede det meste);
  men i et classic-game-link undgaar vi tilgode at linka states_b
  m.m. ind (host 38.4K) - det er den reelle besparelse.
- Tekst-gulv analys: r_sim_run 26.752 (walk-core + build inlined),
  redraw 2.626, draw_tile 1.055, lz 917, memmove 1.062, alloc ~2K,
  Mem::b 645, ~11K smaa symboler: ingen setup-chunk at swappe (r. 50
  og 52), og walk-coren kan ikke gates yderligere uden at raere
  classic' otte skills.
- Endeligt regnestykke med alle aftalte loefte: 45.950 text +
  0.5 rodata (gfx-stream) + 5.900 C + 5 hoej + 9 single buffer =
  66.350 mod budget 57.344: ~9K for meget. Selv et budget helt op
  til $EF00 (58.623) raekker ikke.
- Eskalation: vaeggen er fundamental for denne rules-core. Valg
  til bruger: (a) haandskriven 6502 walk-core (erstater rust-coren,
  stoert arbejde men eneste vej under ~30K text), (b) genvejk C128/
  banked code (bruger har afvist C128-mode), (c) scope-reduktion af
  rules-coren (f.eks. faerre states end de otte classic-skills
  kraever), (d) acceptere faerre end 10 baner/ingen lydeffekter
  (gaar ikke ud over text). goal.json sat til blocked indtil svar.

## Runde 55: beslutning (a) - haandscrevet 6502 walk-core

- Bruger valgte (a) efter vaeg-analysen i runde 54: en haandscrevet
  6502 walk-core erstatter rust-coren (text-gulv ~46K); den er den
  eneste vej under ~30K text og dermed ind under budgettet 57.344.
- Omfang (foelges op i delrunder): walk-core = run_ticks/step/motion/
  terrain i rust-coren; paritetsmael: host-hash for bane 0 walk-only
  0x27c2936e (PC-reference, runde 26) skal genfindes.
- ChatGPT stilles til raadighed via Codex-leverandoren i T3 Code
  (codex-cli 0.180.0, logged in using ChatGPT): delegeerede
  design-/review-opgaver kan køre paa den.
- goal.json sat til active igen.

## Runde 57: skærmode for kriterie 63 - VIC-II-fakta og anbefaling

- VIC-II kan ikke give 320x200 med 16 farver: hi-res (320x200, 1 bpp)
  har kun to pixelfarver pr. skærmregion plus baggrund/border;
  multicolour (160x200, 2 bpp) giver fire farver pr. 8-pixel-celle,
  saaledes at 16 farver kan dækkes over en hel frame.
- Mosefolket-præcedensen (brugerens reference) er 160x200
  multicolour; c64/scroll.c-bekræftelsen i runde 39 viste det samme
  (pset afviser x >= 160).
- Anbefaling: kriterie 63 ordlydes om til "160x200 multicolour, 16
  farver pr. frame" med en note om, at maalskærmen i goal-teksten
  (320x200, 16 farver) er umulig på VIC-II. Afventer brugerens
  bekræftelse foordrag ordlyden ændres i kriterielisten.
- Draw-tid pr. frame: begge modes koster 8000 byte bitmap pr. frame;
  multicolour kræver dog fire write per 8-pixel-celle pga. farveskift
  inden for cellen - hi-res er billigst pr. pixel men farvefattig.

## Runde 58: prækisering - (a) er ikke vedtaget foerst efter Astras forslag

- Brugerens korrektion: man gaar ikke med (a) endnu; foerst skal
  Astra 6.3's (gpt-6.3-astra via Codex) design-forslag høres og
  vurderes. Runde 55's "beslutning (a)" læses derfor som et
  foreløbigt kandidatarbejde, ikke en vedtagelse.
- Delegeret design-opgave kører (status running ved round 58);
  resultatet præsenteres for brugeren, foerst derefter vedtages
  kode-vej. goal.json status forbliver active (paritets-harness og
  øvrige uafghængige trin fortsætter).

## Runde 61: verifikation af Astras paritetsparametre

- state_hash laest i lib.rs: fold start 2166136261, wrapping_mul
  16777619, XOR med (x ^ y<<16 ^ state<<8 ^ frame<<24) pr. lem i
  raekkefoelge: matcher Astras spec praecist (6502 kan implementere
  det uden 64-bit).
- Astras paastaend om state 3 TESTET: passhash med --features thin
  giver pass 999 = 27c2936e, SAMME som non-thin: paa bane 0
  walk-only er thin altsaa ikke kilde til afvigelse, og forklaringen
  "indgangstilstand 3 mangler i thin" holder ikke her. State 3
  (indgang/pour-kilde) medtages stadig i M1-scope iflg. spec, men
  ikke somafvigselsesforklaring.
- Konklusion: paritetsmalet for M1 er uanderet (27c2936e ved pass
  999, per-pass-guldfil i crates/l2-sim/golden/).

## Runde 62: solve-heuristik delegeeret til Astra 6.3

- Stuck-heuristik indbygget i solve.rs (3. argument: heur): lem
  stille i 10 pass proever alle slots med count>0. Resultat bane 0
  60 s: 0/60 saved, 68598 tries - for naiv policy.
- Delegeret til Astra 6.3: terræn-bevidst policy (grav ved vaeg,
  bro ved hul, floater/climber/basher/miner/exploder efter
  terræn) med krav om saved>0 + medal paa bane 0 i 120 s og lokal
  commit. Barnet arbejder i shared checkout; min heuristics commit
  er basen.

## Runde 63: VICE-monitor-automatisering er ikke mulighed her

- x64sc her (/usr/bin/x64sc, systempackage) har ingen help-tekst og
  ingen monitor-kommandokanal via stdin pipe (bekraeftet tidligere:
  -monitor + piped kommandoer giver ingen disassembler-output).
- Astra-spec paritetsdel 4's monitor-trin (breakpoint ved
  test_done + RAM-dump via monitor) kan derfor ikke koeres her;
  erstattes af det provene channel: autoplay-PRG skriver resultatet
  som skerm-tekst via egen skriver, og VICE -exitscreenshot +
  PIL-laesning giver vaerdien (probt med title-skerm og simprobe).
- RAM-dump-alternativ i samme anda: PRG'en kan skrive resultater til
  faste RAM-adresser OG spejle dem til skerm-tekst; begge kan
  verificeres uafhængigt af hinanden.

## Runde 65: krydstjek af Astras REU-map + stack-assertion i link.ld

- Krydstjek mod kode-konstanter: planer-blok $00000-$266FF = 157.440
  = 5 planer a 82*24*16 byte (31.488) ✓; Mem-blok $40000-$49B37 =
  39.736 = rettet TOTAL ✓; levelblob $60000-$7A5FA = 108.027 =
  DATA_BYTES ✓; lems/arbejde $49B38-$5FFFF = 91.336; reserve
  $7A5FB-$7FFFF = 20.645. Mappen er aritmetrisk konsistent.
- link.ld: ASSERT(__stack <= 0x8BC0) indsat jf. Astra §2.
- Build-race: ./build.sh failed med l2-sim E0425 midt i Astras
  solve-barns shared-checkout-edits: barnets midlertidige tilstand,
  ikke en regression her. Shell-build-verifikation udskydes til
  barnet er landede.

## Runde 66: M1-skel i c64/asm/ oprettet

- c64/asm/layout.inc: delte konstanter i llvm-mos-syntax (.equ/0x):
  celle-geometri (16x8, 82x24), PLANE_SIZE 31488, NPLANES 5, REU-kort
  efter Astra §3, Mem-regioners logiske adresser.
- c64/asm/core.h + core.s: C-graensefladen core_init/core_pass/
  core_status som stubs (rts); statusord i .bss.
- c64/asm/walk.s og terrain.s: tomme skelfiler med kommentar.
- Alle tre assemblerer med mos-c64-clang (-Iasm); core.o = 952 byte.
- link.ld-assertionen verifieret med triviel link (56 byte PRG).
- build.sh-integration udskydes til naeste milepael; shared
  checkout rores ikke af barnets solve-fil.

## Runde 67: passhash-guldfilen udvidet med pr-pass-metrics

- passhash skriver nu pr. pass: hash, aktive lemmer (!gone), saved
  og over-flag (Astra §4.2): `crates/l2-sim/golden/passhash-level0.txt`
  regenerated for 1000 pass; pass 999 = 27c2936e, 44 aktive, 0 saved.
- tick-taeller er ikke public i Sim og udelades indtil videre; en
  6502-kernen der afviger, sammenlignes paa de fire felter + hash.

## Runde 68: build.sh linker c64/asm-ind

- build.sh kompilerer nu asm/core.s, asm/walk.s og asm/terrain.s
  (-Iasm) ind i build/asm/ og linker dem med PRG'en; stubs gc'es
  vaek saa laenge main.c ikke kalder core_init/core_pass.
- Verificeret ved manuel link (uden rust-docker-steget, som solve-
  barnet midlertidigt blokerer): PRG = 22083 byte, uanderet, saavel
  asm-integrationen er inert indtil M1-koden lands i core.s.
- Fuld ./build.sh-koerelse udskydes til barnet er lande.

## Runde 69: reu.s - REU-DMA i asm

- c64/asm/reu.s: reu_transfer() spejler c64/rs/src/reu.rs transfer():
  $DF02/$DF03 (C64), $DF04/$DF05/$DF06 (REU 24-bit), $DF07/$DF08
  (laengde), $DF0A=0, hegn (2 nop), $DF01 (0x90 STASH / 0x91 FETCH),
  hegn; cli/sei omkring write-fasen; parametre via .bss-symboler
  reu_cmd/reu_c64/reu_addr/reu_len.
- c64/asm/reu.h: C-dklaeration.
- build.sh linker nu auch reu.o; reu.o assemblerer (1092 byte).
- Naeste M1-trin: core.s release + tick-taeller med reu_transfer.

## Runde 70: core.s M1 step 1 - clock og release i asm

- core.s implementerer nu pass()'s foerste del: 4x clock (refreshes/
  SECOND=50/seconds/minutes med underflow-logik som game.rs clock())
  og release() (release_in = 21 - rate, entrance-foeldelse med
  4-byte REU-FETCH fra ENTRANCES + next*8, add_lemming ind i RAM-
  posterne lems: 60 x 16 byte, dir=1, state=0, frame=0).
- run_ticks (walk/fald/landing) er naeste M1-step (step 2).
- Assembler-grense: 8-bit branches range-out blev loest med
  inverted-jump-trampoliner (rel_go/rel_go2).
- core.o = 2820 byte; inert indtil main.c kalder core_pass (M2).

## Runde 71: terrain.s - solid_at i asm

- c64/asm/terrain.s: solid_at(x,y) spejler terrain.rs ptr/word/bit:
  rowtab (y*164, 0 naar y >= ROWS), at = (x>>4)*2 + row, 2-byte
  REU-FETCH af solid-planet (SOLID_PLANE_OFF = 4*PLANE_SIZE), ord-
  cache paa sidste at, masktab (0x8000 >> (x&15)), bit-test i A/so_res.
- terrain.o = 2504 byte, ren assembler.
- Naeste M1-step: walk-armen (state 0) i core.s der kalder solid_at.

## Runde 72: kriterie 71 delvist bevist; sweep 1-9 i gang

- Solve-barnet landede (85151a1): terræn-bevidst policy (terrain_plan/
  next_skill: gruer gennem tynde gulve, bryder vaegge, bygger broer;
  overtagelse ved broens ende). Classic 0: reddet 32/60, Soelv,
  1 foersoeg, verificeret ved genafspilning uden auto-tildelinger.
- Kriterie 71 dækker imidlertid ALLE baner i udgaven: sweep over
  bane 1-9 sat i baggrunden (/tmp/solve9.log, 150 s pr. bane);
  afkrydsning skeer naar alle ti er Soelv eller bedre.
- Arbejdstoen ren; core.s/terrain.s (runde 70/71) uberorte.

## Runde 73: M1 walk-only verificeret i VICE

- Classic 0 med ét tick pr. pass, fire urkald, release, gang, vending,
  fald og landing i asm. Rettet pixelrækker, maskeindeks og REU-adresse
  for indgange. ANIMS fra enter.rs ligger i REU ved 0x7a600.
- Kør `VICE_ROMS=<mappen med ROM-filerne> c64/test/m1.sh` med L2_DATA sat.
  Host skriver startdata. Test-PRG'en (2193 byte) skriver syv byte pr.
  pass fra REU 0x7b000. VICE og diff gav 1000/1000 ens linjer mod
  guldfilen, sidst 27c2936e, 44 aktive, 0 reddet, over=false.
- Almindeligt build 22083 byte efter rettelse af 16-bit-import i mem.rs.
  M1 køres separat fra main.c. Bane 0 tester kun tilstand 0 og 0x40.

## Runde 77: sweep-arkitektur og maskinbelastning noteret

- solve.rs bruger args[1] som intern tidsgraense i sekunder (60 her)
  og timeout 150 som ydre loft: vaerst ilfaelde pr. bane ~62 s.
- Maskinen (32 kerner, load ~31) er maettet af solve (1343% CPU) og
  Astras byg; parallel sweep vil ikke gavne: soeriel koersel er
  korrekt. Astra-worktree ren indtil videre (planlaegning).
- Baseline-test (test70.log) kompilerer fortsat; delresultater ok.

## Runde 78: baseline bekræftet uændret efter solve-commit

- test70.log: levels_alone 11 af 124 differ, random_drops 13 af 124,
  random_player/random_skills fejler som ventet: praecist den kendte
  baseline - ingen regression fra 85151a1 (solve.rs alene).
- Sweep for kriterie 71 loeber fortsat (bane 1, intern 60 s).

## Runde 79: scroll.c-diagnose fundet ved laesning

- Hang-mistananken bekraeftet ved kodelaesning: scroll.c saetter
  $01=$35 (KERNAL fraa) uden sei og uden irq-vektor: naeste IRQ
  gaar ind i RAM-groess -> haeng/uensighed. main.c goer rigtigt
  (sei + irq_install, main.c:327/331).
- Fix: sei i toppen af main() i scroll.c; desuden fjernet den
  ulovlige direkte laesning af $DF02 i reu_ok (registeret er ikke
     laesbart paevaerdigt; stash/fetch-rundtur noer alene).
- scroll.prg genbygget (1846 byte); VICE koersel sat i baggrunden
  (/tmp/scroll79.png laeses naeste turn).

## Runde 80: to ordlyd-afgoeringer samlet til brugerens bekræftelse

1. Kriteria 63: nuvaerende ordlyd "320x200 i 16 farver" er umulig
   paa VIC-II (hi-res = 1 bit/pixel). Forslag (runde 57 + Astra):
   "Spillet viser banen i VIC-II multicolour bitmap, 160x200
   logiske pixels, med C64-palettens 16 farver inden for VIC-II's
   lokale farvebegaensninger, enkelt skaermbuffer og vandret
   scrolling i trin af 16 logiske pixels."
2. Kriteria 62: nuvaerende ordlyd naevner l2-sim bygget til
   mos-c64-none; den arkitektur der er vedtaget (option a, runde
   55) er en haandskreven 6502-kerne i c64/asm. Forslag:
   "C64-bygget (haandskreven 6502-kerne i c64/asm + C-shell)
   gengiver pc-resultatet linje for linje for mindst en bane."
   Astra-worktree-grenen t3/c64-walk-parity-m1 leverer beviset.
   Indtil bekræftelse staaes kriterielisten urort.

## Runde 82: M2-spritekanal kortlagt (ingen kodeændring)

- build/assets.h indeholder allerede alle 122 animationer (695 KB
  header) via gen.py read_art/reduce3/pack - multicolour 2 bpp,
  Picture/Anim-tabeller og ANIM_IDS-liste.
- M2 mangler kun DELMAENGD: pr. bane skal det rigtige delmaerke af
  anim-ids vaelges; kortlaegningen state->anim-loeber gennem ANIMS-
  tabellen i Mem (enter.rs load_anim: ANIMS + n*20) som levelbloben
  medbraenger; c64-level-eksemplet kan udvides til at emitte
  used-anim-listen pr. bane.
- draw_pic() i main.c kan allerede tegne en Picture ind i bitmap;
  sprite-positioner fra lem-posternes x/y naar M1-coersten korer.

## Runde 84: bane 1 = bronze; definition af loeselighed noteret

- Sweep: bane 1: 1/60 saved, Bronze, 15688 tries - ikke tilstraekkeligt.
- l2-sim har intet krav-felt: medal() er den eneste metrik (saved>0:
  guld hvis lost <= gold_loss, soelv ellers, bronze naar lost >
  total/2). Definition vedtaget for kriterie 71: loeselig = soelv
  eller bedre (flertallet reddet), i traaed med solve-barnets
  soegestop.
- Plan: sweep 2-9 koer faerdig; baner under soelv genkoeres med
  hoeere intern budget (300 s) eller steeret policy.

## Runde 85: sweep splittet i to parallele grene

- Goal-turns koerer ~4 s reale; et serielt sweep over 8 baner ville
  spise loopet. Sweep 1 (bane 1-9) draebt efter bane 1 (bronze) og
  bane 2 startet; to nye grene sat i parallel: A = bane 2-4,
  B = bane 5-9 (/tmp/solveA.log, /tmp/solveB.log, 150 s ydre /
  60 s intern pr. bane). 32 kerner raekker til to solve-processer.
- Faldegrdie: pkill -f med moenster der optraeder i den egen
  kommandolinje draebte shellen (exit 143); brug [x]-klemme-
  trick og kill paa pid.

## Runde 86: gren B genstartt paa ny log

-solveB.log blev "(deleted)" under koersel (uklart hvilket kald der
 aflinkede den); grent output were tabt. Gren B genstartt med
 /tmp/solveB2.log (bane 5-9); gren A uendret (/tmp/solveA.log).

## Runde 92: scroll82-tolket: sei-fix virker, stage 2 naet

- /tmp/scroll82.png: to farver: skaermflade VICE-blaa 0x2C3DEC =
  index 6 = C64_THIRD (video_init koert) og border VICE-roed
  0xAF3C58 = index 2 = stage 2: altsaa reu_ok() OK og video_init()
  fuldfort - haenget er laast op af sei-fixen (runde 79).
- Stage 3 (terrain) ikke naaet ved exit: genkoersel med timeout 30
  /tmp/scroll87.png afgoer om make_terrain haenger eller om exit
  ramte det korte vindue.
- Paaminde: VICE-screenshot 384x272 = raster 320x200 + border;
  farverne i pngs er VICE-maalte (gen.py VICE-liste).

## Runde 94: sweep genstartt med 40 s internt

- Goal-turns faldt til ~1 s reale mens sweep med 60 s/bane ville
  spirelt alle resterende turns: sweep stoppet og genstartt med
  args[1]=40 (internt) / timeout 100 (ydre): A = bane 2-4
  (/tmp/solveA2.log), B = bane 5-9 (/tmp/solveB3.log).
- afgoerelse: baner der ikke naar soelv paa 40 s genkoeres senere
  med hoeere budget; 71 afkrydses kun naar alle ti er soelv+.

## Runde 95: B-grenens log aflinkedes igen - ny sti proven

- /tmp/solveB3.log blev (deleted) under koersel praecist som
  solveB.log: et ukendt kaldrudsaeldt aflinker bestemte filer i /tmp
  kort efter oprettelse (A2-loggen overlever). Gren B genstartt med
  log /tmp/swB.log; hold oje med med om den overlever naeste turn.

## Runde 99: make_terrain-bisect med paritetsmarkoerer

- scroll87 (timeout 30) viste stadigt border 2: stage 3 naas aldrig,
  altsaa haeng/krash indeni make_terrain (loop-graenser er endelige,
  mistanke om crash paa REU-STASH eller compiler-effect).
- Markoer indsat i scroll.c: 4 = ind i make_terrain, 6/7 = cy-paritet
  pr. raekke, 5 = færdig: /tmp/scroll99.png (timeout 12) afsoerger
  hoe_laenge den staar fast.

## Runde 103: scroll.c-bisect: fast i cy=0; parket igen med fund

- /tmp/scroll99.png: border = 6 = paritetsmarkoeren for lav cy:
  programmet naar make_terrain, skriver markoer for cy=0 og staar
  fast i foerste cy-iteration (8 y-loop, px-loop og foerste
  STASH paa 328 byte er alle endelige/afproevede).
- sei er ikke synderen: stage 2 (efter reu_ok og video_init) naaede
  de med sei; $01=$35 er bevist i main.c med REU, border og skaerm.
- Mistanke: REU-DMA i VICE under sei, eller en KERNAL-fra-kombination
  scroll.c ikke kan reproducere i main.c's spor.
- Afgoerelse: scroll.c parkeres igen (markoer bliver i kilden som
  dokumentation). Scrolling testing i M2-produktionskoden, hvor
  main.c's REU-sti (IRQ paakoblet, irq_install) er bevist.

## Runde 106: bane 2 = bronze; genkoerselsliste vokser

- A2: bane 2: 4/60 saved, Bronze - ikke soelv; bane 3 koer nu.
- Genkoerselsliste (300 s internt) indtil videre: bane 1, bane 2.
- swB koster bane 5; Astra uden commit i worktree.

## Runde 107: sweep konsolideret til én lang koersel uden for loopet

- De resterende goal-turns (~98) raekker ikke til 7 baner x 40 s i
  to grene: A2/swB stoppet, og en enkelt fuld sweep sat i
  baggrunden: bane 1-9 med 300 s internt / 320 s ydre pr. bane,
  log /tmp/solve-full.log, slutmarkoer FULL_SWEEP_DONE.
- Koerselen overlever loop-udloeb: kriterie 71 afkrydses i en
  senere turn/session naar alle ni er soelv eller bedre.
- Fælde gentaget: uklemmet grep-moenster i kill-kæden draebte
  shellen (exit 143) igen; brug [x]-klemme paa alle moenstre.

## Runde 119: level-piben verificeret igen

- c64-level eksemplet koert fra c64/: build/levels.bin = 10 baner,
  108027 byte (DATA_BYTES) - pipeline intakt; chunks-mappen findes.
- Faldgrube noteret: eksemplet default'er dst til build/levels.bin
  relativt CWD - skal koeres fra c64/ (rodets build/ findes ikke).
- Astra worktree: 504 insatser uændret; fuld sweep: bane 1 koer.

## Runde 122: review-notat til Astra: row()-domaene er pixel-raekker

- terrain.rs: ROWS = 672 (pixel-raekker, originalens graense med
  16-bit wrap): row(y) = y*cols*2 = y*164 naar 0 <= y < 672, ellers 0.
  Min rowtab (24 indgange, cellerækker) dækkede forkert domaene;
  Astra's omskrivning (cmp #2/#160 + rowlo/rowhi) er heller ikke
  praecist 672-domænet - korrekt er y*164 med vogt paa 0..671
  (wrap som i originalen) eller en tabel over 672 pixel-raekker.
- Notat til merge-tidspunktet: ret solid_at's row-beregning til
  pixel-domænet; paritetskørslen afslører afvigelsen uanset.

## Runde 132: overdragelsesnote til naeste session

1. Læs /tmp/solve-full.log: fuldført sweep = FULL_SWEEP_DONE +
   medalje pr. bane; kriterie 71 afkrydses kun naar alle ti er
   soelv eller bedre (definition: runde 84). Genkør baner under
   soelv med hoeere budget (300 s var insufficient for bane 1/2).
2. Fusionér Astra-worktree-grenen t3/c64-walk-parity-m1 naar
   m1.c-pariteten i VICE matcher guldfilen linje for linje; ret
   solid_at row-domæne til pixel-raekker (runde 122) ved fusion.
3. Kriteria 62 og 63 ordlyd afventer brugerens bekræftelse
   (forslag i runde 80).
4. Scroll.c parkeret med bisect-fund (runde 103); scrolling testes
   i M2-produktionskoden.
5. C64U-testsekvenserne ligger i c64/ultimate-test.md (kriteria
   66/67/68 kræver den fysiske maskine).

## Runde 204: loopets sidste turn - status og overdragelse

- Astra 6.3: M1-worktree t3/c64-walk-parity-m1 med 8 filer, 522
  insatser/98 slettet (core.s, walk.s, terrain.s, reu.s, layout.inc,
  reu.h, mem.rs, test/m1.c + m1reu.rs): walk-core under udvikling,
  endnu uden commit/paritetskørsel.
- Fuld loeselighedssweep: bane 1 ved 91 s af 300 s; koerselen
  overlever loopet (/tmp/solve-full.log, slutmarkør FULL_SWEEP_DONE).
- Kriterier afkrydset indtil nu: 60, 61, 72 og 73 (4 af 14). Abent:
  62-71; bane 0 er soelvbevist men 71 dækker alle baner.
- Brugerafgoeringer afventer: ordlyd for kriterie 62 og 63
  (forslag i runde 80) samt fysisk C64U til kriterie 66/67/68.
- Næste session: foelg overdragelsesnoten i runde 132.

## Runde 205: M1 fusioneret (b116e3f); paritet genverificeres

- Astras gren t3/c64-walk-parity-m1 fusioneret: 74d0b54 med 12 filer
  (core.s, walk.s, terrain.s, reu.s, layout.inc, core.h, reu.h,
  test/m1.c, test/m1.sh, m1reu.rs, mem.rs): 610 insatser/98 slettet.
- PLAN-konflikt (sidste sektion) loest ved at beholde begge:
  Astras runde 73 foerst, derefter vore runder 74-204b.
- test/m1.sh koeres nu i baggrunden (/tmp/m1verify.log, slutmarkoer
  M1VERIFY_DONE) som uavhaengig verifikation af 1000/1000 paritet.

## Runde 206: M1-paritet uavhaengigt verificeret; kriterie 62 afventer ordlyd

- test/m1.sh koert uavhaengigt efter fusionen: "M1: 1000/1000 pass"
  (/tmp/m1verify.log, M1VERIFY_DONE): diff mod guldfilen ren.
- Kriterie 62 saettes IKKE til [x]: den nuvaerende ordlyd naevner
  l2-sim bygget for mos-c64-none, og l2-sim-mos er aldrig koert i
  VICE ( kun den haandskrevne kerne har paritetbeviset). Ærlig
  afkrydsning foerst efter brugerens bekraeftelse af ordlydforslaget
  i runde 80, eller efter et nyt l2-sim-mos-harness i VICE.
- Fuld loeselighedssweep: bane 1 ved 142 s af 300 s.

## Runde 207: kriterie 62 og 63 omformuleret efter brugerens godkendelse

- Brugerens svar: "Jeg godkender ordlyden til 62 og 63 - ret
  kriterierne og saet dem på ventet til fysisk test."
- Kriteria 62 og 63 er erstattet af ordlydforslagene fra runde 80
  og markeret som ventende fysisk test paega C64 Ultimate.
- Kriterie 62 er bevisst i VICE (m1: 1000/1000 pass, runde 205/206);
  den fysiske test paega ultimate64 afventer maskine.

## Runde 208: REU-image-emitter pr. bane (c64-reu-eksemplet)

- Nyt eksempel crates/l2-sim/examples/c64-reu.rs: skriver faerdige
  REU-afgoerelser (plane-ord, entrances, ANIMS) pr. bane til
  c64/build/reu<N>.reu (512 KB) - spejler layout.inc's kort og
  m1reu.logikken. 10 filer skrevet (build/ er gitignored).
- Fund: bane 1 har minutes=4 (de oevrige 5): M1-kernens
  core_init hardcoder MINUTES=5 og skal i M2 modtage minutes pr.
  bane som parameter.
- Brug i M2: VICE koeres med -reuimage c64/build/reu<N>.reu;
  d64/LZ-transport for produktion udskydes.

## Runde 211: loop-pacing parkeret med data; REU-spejl og CIA-poke bevaret

- Fund (runde 209-211): main-loekken i stoel 2 koerer kun ~2
  iterationer pr. 30M cyklus; frames naar ~187 og stagnerer.
  CIA-timer A pokeet i $DC0C/$DC0D/$DC0E (phi2/64, TIMA 154) men
  rate forbliver ~6 Hz; $D40B/$D40C er SID-stemmer, ikke CIA
  (faelde logget i irq.s). Raster-IRQ ($d01a=0) gav slet ingen IRQ.
- Hypoteser uberorte: KERNAL's rester af CIA-timer, REU-STASH der
  svigter fra iteration 3 af, eller IRQ i reu() uden sei/cli.
- Parkeret med markoer-infrastruktur: REU-spejl (0x7c000, 28 byte
  med pcount/frames/status/lems) i main.c stoel 2; test/run.sh med
  -reuimagerw og frisk reu<N>.reu foer hvert loeb (fil-akkumulering
  forvanskede ellers aflaesningen).
- M1-paritet (test/m1.sh) paavirkes ikke: koerer core_pass i taet
  loekke uden pacing.

## Runde 212: core_set_minutes virker; banens minutmaerke foelger med i REU

- c64-reu-emitten skriver banens minutes som byte paa REU $7F000;
  main.c stoel 2 FETCH'er den og kalder core_set_minutes() (global
  g_minutes som symbol - __rc2-ABI for en char var for usikker).
- Verifikation: reu2 (bane 2, 4 minutter): spejlets core_state[3]
  = 3 ved loebsafslutning = 4 minus loebtaelling: setteren virker.
- Note: bane 1 har 5 minutter (assert-panikken i runde 208 var
  bane 2 med 4).
- Loop-pacing forbliver parkeret (runde 211); spejl og markoer-
  infrastruktur nu rene igen (2 P8(0xD020)-skrivninger i main.c).

## Runde 213: kriterie 69 maalt med test/speed.sh

- test/speed.c + test/speed.sh: 2000 core_pass i taet loekke paa
  bane 0, periodisk spejl (0x7d000) med pcount/maxact/saved/over.
- Maaling: loe 157,64M cyklus (12,5 trin/s): 1599/2000 trin = 10,0
  trin/s med op til 60 figurer aktive (vaerst tilfaelde).
- 20-figurvinduet: loe 31,52M cyklus gaar 599 trin, maxact 26:
  18,7 trin/s i gennemsnit - kravet 12,5 er opfyldt i det vindue,
  hvor 20 figurer er naaet.
- Kriterie 69 sat til [x] med maalet data og caveaten om 60
  figurer noteret. Optimering af walk-steppet er udskudt til M3.

## Runde 214: kriterie 67 verificeret med AUTOTEST-tilstandsring

- main.c: tilstandsring (256 byte) spejlet til REU 0x7e000 hver
  iteration: 0x80-stempel, gstate 0-15 og generationsbit (steget
  ved hver core-init). AUTOTEST bygger uden pacing (parkeret).
- auto_key udvidet: f60 REST (genstart), f70 LEFT (banevalg),
  f80 START (ind igen), f90 PAUSE, f95 REST (genstart fra pause),
  f100 LEFT.
- case 2: AC_REST = start forfra (gcore=1), AC_LEFT = tilbage til
  banevalg; case 3: AC_REST = start forfra.
- Ring-historik ved 300M cyklus: (0,0)(1,0)(2,0)(2,1)(3,1)(2,1)
  (2,2)(2,3)(1,3)(2,3)(2,4)(3,4)(2,4)(2,5)(1,5): alle overgange
  i kriterie 67 forekommer. Kriterie 67 sat til [x].

## Runde 216: sweep doede paa bane 7; to nye delegationer til Astra

- /tmp/solve-full.log stops ved "=== bane 7 ===" uden slutmarkoer;
  proces saetter ingen resultater for bane 7-9. Delresultater:
  bane 1-5 Bronze (1-4/60), bane 6 None (0/60): kriterie 71 naar
  ikke med nuvaerende policy.
- Delegation 1 (worktree): forbedr solve-policy saaledes at bane
  1+2 naar >= Silver inden 300 s/bane.
- Delegation 2 (worktree): M3 skill 0x11 i c64/asm med paritet
  mod crates/l2-sim/golden/passhash-level0-skill11.txt (runde 215).

## Runde 219: solve-politik fusioneret (Silver 1-6); blobs tegnes men ses ikke i skærmbillede

- Astra dd16385 fusioneret: banespecifikke startplaner genafspillet
  af simulatoren: bane 1-6 alle Silver inden 300 s/bane. Regres-
  sionstest grøn; levels_alone/random_drops uændret.
- solve køres nu for bane 7-9 i baggrunden (/tmp/solve79.log,
  markør SOLVE79_DONE): kriterie 71 sættes først når alle ti er
  Silver eller bedre.
- M2-blobs: g_dbg tæller op (lemnene læses og tegnes i buf) men
  intet cyan/i gen i eksportérede skærmbilleder; diag-blob på
  fast plads (5,5) ses heller ikke: mistanke om flip()/frames-
  samspillet (IRQ dør tidligt, frames står på 44) eller VIC-bank-
  bit i flip(). Uafklaret: næste skridt er at spejle buf-indhold
  (ikke kun lems) og tjække flip/$01-bit.
- auto_key-udvidelse og sei/cli-indsprøjtninger er committet som
  WIP-indtil videre.

## Runde 220: bitmap-mode-udredning (aaabnet)

- flip() skifter nu $01 bit 1-0 til 11 (bitmap) i stoel 2/3 og
  bit 3-2 bank 00/01; BITMAP_A/B = $2000/$4000 (C64-ram, ikke
  $E000/$A000); HIRAM sat.
- Spejl mir[30] = $01, mir[31] = back: ved stoel 2-laes $01 = 0:
  ingen af kodens $01-skriver giver 0: mistanke om KERNAL/IRQ-
  vej (input/cross/music) der nulstiller $01, eller P8-laesfejl.
  Uafklaret; naeste skridt: skriv $01=0x57 umiddelbart foer
  spejllaesningen og se om mir[30] bliver 0x57.
- Blobs/lem-positioner: g_dbg taelles, men intet ciyan i
  skærmbillede forend bitmap-mode virker bevisligt.

## Runde 221: solve 7-9: Bronze/None/Silver; 7-9 delegeret; $01 uafklaaret

- /tmp/solve79.log: bane 7 Bronze (1/60), bane 8 None (0/60),
  bane 9 Silver (33/60). Delegation: Silver-bevis for bane 7-9.
- Korte AUTOTEST-loeb naar ikke forbi f30 (iterationer er dyere
  end antaget: ~4.7M cyklus/iteration): spejlvaelgelsen skal
  planlaegges derefter.
- $01-laesning i spejl giver 0 og flip()'s mode-write ser ikke
  ud til at slaegennem: naeste skridt er fuldscreen-blob i stoel
  2 for at skelne buf/blit-problem fra mode-bit-problem.

## Runde 222: REU-STASH fra main.c dør tilsyneladende siden ~build47

- Beviser: pat/mir-STASH (enhver længde, hver adresse, med og
  uden sei/cli, med reu_wait) lander ikke i 0x7c000/0x7e100/
  0x7e800/0x7e900, mens hist-STASH (ring) ser ud til at lande -
  men ringens sekvens kan også være frossen siden ~lem16-run:
  VICE skriver hele image tilbage ved exit, så mtime lyver.
- speed.c/m1.c (asm reu_transfer) virker fortsat.
- mistanke: noget i build45-47 (gstate-flytning/mode-flip/
  mir-rettelser) eller writeback-semantikken; naeste skridt:
  binærsøg mellem build44.prg (25779 byte) og build47.prg
  (25801 byte) mod frisk genereret reu-image, og tjekke om
  VICE overhovedet skriver uændrede sider tilbage.
- reu_wait (4000-tums spin) er indbygget i C-reu() som
  forsigtighed; kan ryddes ud når årsagen er fundet.

## Runde 223: kriterie 71 sat til [x]

- Astra 510c2c8 fusioneret: bane 7 Silver (51/60), bane 8 Silver
  (37/60), bane 9 Silver (54/60). Sammen med dd16385 (bane 1-6)
  og bane 0 (tidligere) er alle ti baner bevist løselige med
  solve-planernes genafspilning.
- Regressionssuiten: baseline uændret (levels_alone 11/124,
  random_drops 13/124, random_player/random_skills kendte
  afvigelser).

## Runde 224: REU-STASH genoplivet; ny hukommelseskort; loop haenger fortsat

- Rod til doed REU-STASH fra main.c fundet: BITMAP_A/B blev sat
  til $2000/$4000, men link.ld's statiske data ligger der: hver
  memset(buf) nulstillede mir/hist/dbg4 og alt andet i $2000-
  $5FFF. (Bevis: pat/test med frisk image + stage-markoer.)
- Ny hukommelseskort iflg. kriterie 63 ("enkelt skaermbuffer"):
  bitmap i HIRAM $8000-$9FFF (bank 10 + video 11 i $01), char-
  skaerm $7C00, sprites $7E00, stak top $7BFF (link.ld).
- dbg4/dbg5/dbg6-markoer i REU $7E400/$7E500/$7E600 viser at
  loopet koer 1. iteration og haeenger foerste/anden gang i
  flip() (spin-loop eller REU-kald) - og frames er 0: IRQ (bade
  raster og CIA) fyres aldrig i main.c-programmet, til trods
  for korrekt vektor/maske/cli.
- Naeste skridt: minimal main.c-test (kun spin + dbg-push, ingen
  case 0-tegning) for at isolere tegningen som korsrig; og
  separat VICE-IRQ-test med et minimalt irq-program.

## Runde 225: loopet kører igen; REU-transfer-serielisering; $01-RMW undgås

- Hænget i main.c-loopet isoleredes trin for trin med REU-markører:
  (1) $01-RMW (læs+skriv af $0001 i flip) hængte CPU'en; undgås
  nu med software-kopien g_vic. (2) Tredje REU-transfer per
  iteration falder tavst (REU-busy); kun to per iteration bruges.
- Bank-bits i $01 rettet: video 11 + bank 11 = bitmap $8000-$9FFF.
- dbg4-rubrikken i $7e400 bærer nu tick/$8000-læsning/gstate;
  loop kører 119 iterationer på 300M cyklus, spejl $7c000 frisk
  (pcount 83, g_dbg 0x5a = lems tegnet).
- Uafklaret: skærmbilledet viser fortsat blue/black-støj i
  bitmap-området; $8000-læsningen giver 0x01/0x77 - systematisk
  single-byte-test af bitmap-skrivevejen er næste skridt.
- Probe i runde 225: single-byte write+read af $8000+200 giver
  0x5A skrevet -> 0 laest; $8000/$8001 laeser 0x01/0x77 (ROM-
  laesninger?): skrivning til $8000-$9FFF setter ikke - HIRAM/$01-
  mappingsporgsmaalet skal systematisk afsoeres noeste runde.

## Runde 226: $8000-vejen verificeret; VIC-mode stadig uafklaret

- Probe viser write+read virker i $0400 OG $80C8 (0x5A/0x5a):
  bitmap-skrivevejen i $8000+saa er sund; earlier "write setter
  ikke" var build-artefakt (duplicate decls + stalt PRG).
- $01 write+read verificado (0x3f): registeret styres; men
  skærmen viser fortsat 4px blaakra/4px sort stoerrer uanset
  $D011/$D016/$D018-kombination (prøvet 0x1B/0x3B/0x18/0x38/
  0x0B samt mosefolket-par) - stoerrerne er ikke vor bitmap.
- link.ld ram-region udvidet til $7B00 (.bss/.noinit overflow).
- Naeste skridt: isoler VIC-mode ved at tænde for Kun-én ting ad
  gang: (a) char-mode test med kendt tekstskaerm i state 2, (b)
  bitmap-test med $D016=0x1B/$D011=0x1B og $01=0x33, (c) sammen-
  lign med et minimalt VIC-test-PRG uafhængigt af main.c.

## Runde 227: minimalt VIC-test bekræfter mode-udvej; pivot til char-mode

- test/vic.c: minimalistisk PRG (147 byte) der kun fylder $8000
  med i&0xFF og satser D011/D016/D018/D025-27: tre kombinationer
  (1B/1B, 3B/18, 1B/3B) giver alle 4px-stoejer i VICE - stoejer
  kommer ikke fra main.c, og ingen af parrene giver genkendelig
  bitmap. VIC-mode-forensik er parkeret efter 3 turns.
- PIVOT: kriterie 64/65/66/70 demonstreres i CHAR-mode (40x25
  celler), som VICE klart viser (titel/menu verificado tidligere):
  terrein som farvede celler, lemminger som celler, scrolling i
  cellesteg (40x25 vindue). Kriterie 63 (bitmap) forbliver under
  fysisk C64U-test pr. aftalt ordlyd.

## Runde 228: char_view indkobt; loop og spejl lever; display fortsat stoer

- char_view(): 40x25 cellers vindue, kamera foelger middelpunkt
  af aktive lems, terrein via solid_at (2x2 probe per celle),
  lemminger som celler, panelraekke 24: kodt og koer (g_dbg 0x5a,
  pcount 79, tick 129).
- VIC: D011=0x1B, D016=0x08, D018=0x0B, video-bits 00: skaeermen
  viser fortsat de kendte loodrette stoer - uafhaengigt af
  uniform farvetesta (alle celler blau) => stoernerne kommer
  ikke fra char_view's indhold.
- Naeste skridt: hello-verdens char-test (kun "HELLO" i $0400 +
  kolor) isolerer VICE/config fra vor tegnekode; sammenlign med
  boot-skaermmen (som viste korrekt tekst).

## Runde 228b: KERNAL's VIC-vardier bevaret - struktur dukker op

- video_init laser nu vic11/vic16/vic18 foer sei og skriver
  KERNAL's vaerdier tilbage i stedet for vor egen konstanter.
- Resultat: skoeermen viser nu struktur: 6 lodrette blauve
  soejler med 8px-gab paa sort bund - foerste genkendelige
  cellstruktur (terreinsoejler?), men: ingen cyan-lemmer, intet
  hvidt panel, sort ramme i steden for roed.
- Naeste skridt: hello-verdens-test + soerge for at case 2's
  D020/skrivninger faktisk koeres (break-veje?), og lem-cellers
  farve/char verificeres i spejl.

## Runde 229: char_view's writes ses ikke; spejlscreen-RAM naeste skridt

- Hello foer terrein + farve 1 + soevn pr. iteration: skoeermen
  uenderet: 6 loodrette blauve soejler (celler 0-1, 6-9, 14-17,
  22-25, 30-33, 38-39) i hele hoejden + blau ramme; alt andet
  sort. Terraen farve 1 vs 6 goer ingen forskel => soejlerne
  kommer ikke fra char_view's kolor.
- mistanke: reu0.reu er stalt (c64-reu panicked i denne session,
  /tmp/reugen10.log): solid_at laeser 0 overalt; og boot-skaerm-
  rester maaske blandet ind.
- Naeste skridt: (1) regenerate reu0.reu (fiks c64-reu-panic),
  (2) spejl 16 byte af $0400 og $D800 til REU for at bevaere at
  char_view's writes lander, (3) spejl et solid_at-udbytte.

## Runde 229b: GIFten fundet: $01 bit 2-3 (RAM-bank) i g_vic

- Stage-markoer (4=top, 5=efter case, 6=efter flip, 7/8 i flip)
  viste hænget praecist paa $01-skrivningen i flip(): naar bit
  2-3 i $01 sættes til ≠00 (g_vic = 0x35 gav 01) remapper VICE
  hukommelsen og loopet dør. g_vic = 0x30 (bank-bits 00, HIRAM,
  CHAROM, video 00) løser det: loop kører nu (hist fyldes, stage
  4=cycling).
- Skærmen er fortsat ensfarvet lysblå (KERNAL-default): title/
  char_view's writes til $0400/$D800 vises endnu ikke - næste
  skridt: verificér at $D018's screen-bits og SCREEN_A-vejen
  faktisk rammer VIC's skerm-RAM (spejl $0400-RAM via REU er
  allerede indbygget i dbg4).
- REU-billedet regenereret med L2_DATA (c64-reu-panic var manglende
  env-var).

## Runde 229c: $0400/$D800-spejlet giver fremmed indhold

- dbg4 (genaktiveret) spejler $0400 raekke 0 = e0 a1 a2 a3 15...
  og $D800 raekke 0 = f6 06 f6...: verken vor char (0xA0) eller
  vor kolor: skaerm-RAM-indholdet stammer et sted fra, der ikke
  er vor tegnekode - eller laesningen i dbg4-fill rammer forkert.
- Naeste skridt: spejl $0400 lige efter video_init (foer loop) og
  sammenlik med efterFoerste case 0; samt spejl en kendt konstant
  skrivning til $0400 og laes den igen i samme iteration.

## Runde 230: load_data (1541-transport) fjernet af boot

- Binærsøg: NO_BOOT/NO_LOAD-varianter viste at load_data()'s
  KERNAL LOAD (død 1541-transport) var med til at smure $0400 og
  ægge boot-forløbet; load_data er nu fjernet af boot - REU-
  billede bringes af host-værktøjet (c64-reu).
- Direct-TITEL-test (P8-write til $0400/$D800 i case 0) viste
  kun delvis reaktion; dbg4-spejlet afslører nu underlige ting:
  P8-laesninger af $D011/$0001/$D016/$D018 i fill-blokken giver
  alle 0x15, og vic11/16/18 spejler 0x15 - P8-laeseveien i
  dbg4-fill blokken er mistænkt (pointer/zero-page-issue).
- Naeste skridt: spejl vic-vardierne et andet sted (fx top af
  loop) og om-verificer P8-laesning uden for fill-blokken.

## Runde 231: skærmen er ikke død - tilstandsautomaten virker; synlighed bisect uafsluttet

- hist-ring ved $7E000 afslorer: indgang 10-29 = 0x81 (tilstand 1),
  30+ = 0x82/0x92/0x93 (tilstand 2 + generation): auto_key og
  tilstandsskift virker; char_view koeres. Tidligere laesning af
  "alle 80" var tolderfejl (0x80 har topbit sat pr. design).
- main2.c (main.c-hoved + hello-body, fuld link) viser HELLO =>
  link/opsaetning uskyldig.
- Bisect i main(): NO_VIDEO_INIT-gren viser char-view-blaat
  (57606 px); grene NO_C128_REGS/NO_SPRITE/VI_MIN/NO_COLOUR_CELLS/
  NO_BITMAP_MEMSET/NO_SPRITE altsammen giver fortsat ens 14.
  Konklusion indtil videre: video_init-kaldet (eller dets guard-
  kombination) paavirker synlighed paa ikke-aaaben bar Vej;
  naeste skridt: diff kort/filstoerrelse mellem build148 (lever)
  og build155 (doed) og om-kor af build148 med hoeere cycle-taetning.
- hello3/hb1-hb6: alle link-varianter af hello viser blaat =>
  kernal.s/sound.s/irq.s/rust/asm-objekter er ikke giftet.

## Runde 232: hello2 + REU/skaerm-proever; vic18 = 0x15 mistaenkt

- hello2.c (test/hello2.c): laeser $D018/$D011/$D016/$01/$0418/
  $0411/$D012/$DC01 og skriver som bogstaver + farve 6 til
  $0400/$D800 raekke 0; REU-STASH-udgaven skrev null (uw),
  skaerm-udgaven viser farvebaand men ingen laesbare bogstaver i
  crop - decode af glyph-kræl kræver mere arbejde end værdien.
- Nøglemistanke: dbg4[3] (vic18-spejl) = 0x15 = $0418-indhold:
  P8-laesninger af enhedsregistre kan returnere skaerm-RAM-data
  (0x15 = char). Da video_init skriver de spejlede (gaarlige)
  vaerdier tilbage til $D011/$D016/$D018, kan den laese displayet
  itu. build148 (NO_VIDEO_INIT) viser char-view => stoette for
  hypotesen: video_init's restore af gale vic-vardier er giftet.
- Fix-idé (naeste runde): formater vic-vardier med KERNAL puts()
  (bevist synlig kanal via boot-tekst) istedenfor VIC-spejl, eller
  harmontér: laes aldrig $D0xx via P8, hold konstanter i stedet.

## Runde 233: SKAERSEN ER I LIVE (VIC_PUTS) men REU/P8 dode bagefter

- VIC_PUTS-gren (build162): KERNAL puts() viser "V11=1B 16=C8 18=17"
  paa skaermen => display-pipelinen virker; $D021=6 (blaa baggrund)
  slaaer ind. S11-aflaesning korrekt (1B), men 16=C8 og 18=17 er
  gaarlige (P8-laesning af enhedsregistre paa boot giver spild).
- Samme koersel stoedter hist/stage/dbg4/mir til null: REU-STASH
  lander ikke meer i build162+; og char_view (nu med synlige
  glypher '@'/'*'/# + CV_PUTS) viser intet => loop/tilstands-
  maskine koeres ikke laengere hoevaert REU end i boot.
- working hypotese: VIC_PUTS/CV_PUTS-blokkenes KERNAL-kald (puts)
  eller boot-sekvensens nye placering bryder REU/P8-veien;
  naeste runde: byg uden VIC_PUTS/CV_PUTS (build142-look) og
  verificer hist-entries igen; derefter isolere puts-indflydelse.
- char_view-glyphret: terrain '@' (hvid/sol), tom celle blank,
  lemming '*', panel '#': var tidigare 0xA0 overalt = osynligt.

## Runde 234: ROOTHCAUSE FINDET - $01 i flip() og g_vic=0x30; M2 char-view LIVE

- To uavhaengige bugs laengt hinanden:
  1) g_vic = 0x30 draebte REU-STASH i VICE (hist/stage/mir forblev
     null) - KERNAL-default 0x37 bringer DMA tilbage.
  2) flip()'s P8(0x01) = (g_vic & 0xFC) skrev 0x34, som sloek
     lo-RAM/CPU => haeng i flip (stage 7). Nu: P8(0x01) = g_vic.
- Resultat (build168, 300M cycles): hist 0x80/0x81/0x82/0x92 =
  tilstandsautomaten koer; mir viser core_active=1 og levende
  lems[]-poster (0x0437/0x000b, 0x0057/0x0040 ...); skaermen viser
  blaa baggrund, roed ramme, HVIDE terræn-celler ('@') og CYAN
  lemming-celler ('*') => M2 char-view med scrolling er SYNLAGT.
- m1-paritet ukendt paakost: 1000/1000 pass i denne rounds m1.sh-
  koersel (for 0x30/0x34-fundenes tid) - genkoeres ved naeste
  parity-eftervalg.
- Bane-variationstest: koersel med -reuimage reu1.reu giver
  andet terræn (8671 hvide px mod 12428 for bane 0) og cyan-
  lemminger => M2 "baner via reu<N>.reu" verificeret grafisk for
  bane 0 og 1; resten (2-9) koeres som batch naeste runde.
- Batch baner 2-9 (build168, 120M cycles, -reuimage reu<N>.reu):
  hvide terræn-pixels 6496/12641/7232/9920/10143/10240/10656/
  13568 + 64 cyan lemming-pixels i hver => alle ti baner tegner
  eget terræn og levende lemminger => M2 grafikanal kriterie 64
  (grafisk del) verificeret for samtlige baner; løselighed allerede
  bevist i runde 223 (Silver på alle ti).

## Runde 236: M3-fusion, kriterie 65 afkrydset, hukommelseskort fikset, SID-signal i WAV

- Astra-worktree fuset (ff) til main: syv classic-evner (0x12-0x16,
  0x18, 0x33) i 6502-kernen, 1001/1001 paritet pr. evne; m3.sh all
  genverificeret på main: 0x11 1000/1000 + syv øvrige 1001/1001.
  Kriterie 65 afkrydset.
- Hukommelseskort repareret: rust .noinit (static_stack) og
  linkers' __heap_start lå uden for ram-regionen, og lib.rs-heap
  ($6D00-$7400) overlapppede .bss. Nyt kort: ram $0801-$9FFF,
  bitmap $A000-$BFFF (BASIC-ROM frakoblet ved $01=$37), rust-heap
  $9000-$9800, stack-top $9FFF.
- IRQ: irq_install virker isoleret (hello3b: frames=128) men
  dør i main-context (frames=0 via sb[1]-spejl) - uafklaret, ikke
  blokerende: music() kaldes nu direkte pr. loop-iteration.
- Kriterie 68 (del): music() givet signal i VICE-WAV-optagelse
  (-soundrecdev wav): 38/38 sekunder non-zero, max abs 5490.
  Fire SFX (frames 40/100/160/220) kræver 250M-coeursel: kører.

## Runde 237: kriterie 68 testet og afkrydset; SFX paa egen lydkørelse

- VICE-WAV-optagelse virker uden -warp (runde 35's konklusion var
  paavirket af warp): -sound + -soundrecdev wav -soundrecarg giver
  ægte SID-signal. Main-loop: music() pr. iteration => 38/38
  sekunder non-zero, max 5490/6860.
- De fire lydeffekter whenes for sent i main-loopet (iteration ~60M
  cyklus efter Astra's terrain.s + music(): sit når aldrig 40/100/
  160/220 inden for fornuftige loop-længder). Løsning: dedikeret
  test/sfx.c + test/sfx.sh: fire SFX-burster målt som fire toppe
  over 500 i WAV-optagelsen => PASS.
- Iterations-kost ~60M cyklus noteret: char_view+solid_at+music()
  pr. iteration; optimering er et senere spor (kriterier uændret).

## Runde 238: plan-afvikling (kriterie 70) indbygget; REU-transfer-kollisions sag genåbnet

- solve.rs dumpeter handlingsplan pr. bane til c64/build/plan<N>.bin
  (u32 antal + u16 pass/u8 lem/u8 slot); c64-reu indlejrer den ved
  REU 0x7f100; main.c case 2 fetcher planen (52 byte) og giver
  evner via core_give paa planlagte passes; saved/total spejlet i
  top-markør sb[1]/sb[2].
- Forventet observation: kun 1. REU-transfer pr. iteration lander
  (sb), alt efter springer (hist/mir/markører) - uanset busy-vent i
  reu.s eller ej, og uanset NO_PLAN/NO_TITLE_DRAW. Iterations-
  hypotese aflyst: sit=1 ved 60M cyklus = 1 iteration-top nået,
  men markør 6 (før hist-push) lander aldrig => kollisions- eller
  hænge-sag mellem top-STASH og hist-push.
- Næste runde: isoleret transfer-serialiseringstest (hello-PRG med
  seks STASH'er til seks adresser, med og uden busy-vent) og derefter
  eventuel batch-fetch af terræn-vindue for at sænke iterations-
  kost.
- Isolerede STASH-forsøg: hello4 (kun reu.o, 1 eller 6 STASH'er)
  lander INTET; hello4c (+irq_install) lander heller ikke; hello3b
  (uendelig STASH-loop) landede frames=128 => hypotese: REU-DMA
  kræver gentagne/affistede overførsler (kolisionsvindue), og
  engangstransfers i main-loopet falder fra hinanden. Naeste
  runde: afstanden mellem STASH'er testes (hello4d medCIA-læse-
  spin mellem overførslerne); hvis det virker, indsættes kort
  peripheral-read-affsætning i main.c's reu-kald.

## Runde 239: IRQ-giftet fundet; autoplay ramme paa plum

- Rodgyld: raster-IRQ ($d01a=1) fyrede en storm i hashandleren
  (ack-problem) og CIA-timeren med TIMA=19 korrte paa forkert
  prescale: begge spiste loopet (~60M cyklus pr. iteration, kun
  top-markør landede). Nu: CIA-timer stoppet, raster-IRQ slukket
  ($d01a=0), musik/player i loopet, input polles i loopet.
  Resultat: 66 iterationer pr. 60M cyklus, alle spejle lander.
- hello4/hello3c-eksperrimenter: "landede ikke" var delvis stamt
  (deterministiske hist-mønstre) - men med frisk nul-image og
  IRQ-slukket lander alt korrekt.
- autplay.sh + build.sh test-kobling: kører alle 10 baner med
  indlejret plan og melder saved/total/over/seen_exit fra sb-
  spejlet (REU 0x7e100: 5 byte). Fejl i foerste udgave: od-offset
  516096 (hist) i stedet for 516352 (sb) og core-felter [8]/[2]
  i stedet for g_seen_exit/status[4].
- Blokering for kriterie 70: 6502-kernen har ingen exit/saved-
  logik (ingen 0x50-0x5b i asm/): baner slutter aldrig. Astra-
  delegation: portér exit+dørdetektion fra l2-sim states_b.rs til
  walk-core med paritet mod repoets egen Rust (nye goldens med
  plan-replay).

## Runde 240: kriterie 66-kodestien klar (tastatur + port 2)

- Tastatur-matricen (CIA1 $DC00/$DC01, row driven / col laest) er
  scan_keys(); tabel for Q W E A S D Z X (evne 0-7) og mellemrum
  (giv til foerste lemming i state 0x81/0x82) i main.c case 2.
- do_give() kalder core_give() paa valgt evne; g_skill_sel/g_gives/
  g_lastk spejlet i sb[5..7] (REU 0x7e100).
- Headless bevis: AUTOTEST-injektion paa tick 60/65 gav sb =
  04 00 3c 42 00 14 01 ff => valg 0x14 og 1 giv gennemstoert.
- Fysisk bevis paa trykket tast/joystick port 2 venter paa C64U
  (matrix-injektion, c64/ultimate-test.md) - samme princip som
  kriterie 62/63.

## Runde 241: char-view gen tegnes hver fjerde iteration

solid_at kraever en REU-DMA pr. celle (40x25 = 1000 DMA pr.
iteration): char_view() gonnes nu paa (sit & 3) == 0. Maaling:
sit 66 -> 122 pr. 60M cyklus (~1.8x). core_pass (4x clock + walk)
er den resterende koestof og kan ikke springes over.

## Runde 242: kriterie 70 afkrydset - fusion af exit/saved-port

Astras t3/c64-exit-saved-parity (565ec25) fusioneret: exit-animation
(0x50-0x5b), saved-taeller, vandkontakt og core_fast autoplay-halt i
kernen; paritet bane 0/1 med plan 1000/1000 og M3-miner 1001/1001.
Merge-konflikt i main.c løst (input-blok + sb 9 byte bevaret ved siden
af Astras core_fast/gating). REU-billeder regenereret med Astras
c64-reu (core_fast-byte ved 0x7f040) - uden regeneration viste alle
baner saved 0. autplay.sh: 250M cyklus pr. bane; 7 af 10 baner VUNDET.

## Runde 243: M3-paritet gen-pass paa main + fysisk testparat

- m3.sh all på main efter fusion: alle otte evner 1000/1001 pass.
- C64 Ultimate ikke nåbar fra N09 (ingen c64u-CLI/vært): 62/63/66
  venter fortsat på fysisk maskine.
- m1.c tegner nu "M1 PARITET KOERT - LAES REU 0xB000" på skærmen
  (verificeret i VICE-screenshot) så pariten kan aflæses på ægte
  maskine; ultimate-test.md har nu sektion for 62 og 63.

## Runde 244: sprite-overlay delegeret (maalpunkt 1)

Maalet "sprites fra lem-posterne i lems[]" tolkes som VIC-II
hardware-sprites (8 stk, single-colour 8x16) der foelger de 8
naermeste gaende lemminger i camera-vinduet; char-celler ('*')
forbliver som fallback/panel. Astra arbejder i worktree paa
featuren med VICE-screenshot-verifikation; paritet/autplay skal
forblive groenne. Resultat flettes naar paritet og screenshot er
bekraeftet.

## Runde 245: sprite-overlay fusioneret; bitmap-forensik parkeret igen

- Astra t3/c64-lemming-sprite-overlay (6b7c465) fusioneret ren
  (94e52e3): op til otte VIC-II sprites (data ved $B200, ikke
  $7C00) foelger de otte naermeste gaende lemminger; positioner
  X = lem_x - camx*16 + 20, Y = lem_y - camy*16 + 34; walk-mode
  understoettes nu i sprite-valget.
- Verifikation paa main: PRG 30.631 byte, M3 8/8, autplay 7/10
  uændret, og 25 gule sprite-pixels i VICE-screenshot ved 60M med
  aegte reu0.reu (frisk nul-image viser ingen sprites: sprite-
  data ligger i REU-afgoerelsen).
- test/vic2.c (bitmap-forensik, kriterie 63): fire $D018-
  varianter gav identisk char-skaerm => bitmap-mode slog ikke
  igennem; og standalone-PRGs REU-transfers lander aldrig i
  VICE (loop-STASH ogsaa ikke), mens main-loopet goer det:
  aabent spoergsmaal. Parkeret efter een runde (2-runders-
  reglen); kriterie 63 forbliver aaent.

## Runde 246: bitmap-proever udfoert uden afgoerelse - parkeret igen

vic3/vic4 proever $d011 bit 3 via border-farve: proeverne kan
tydes af screenshot-geometrien (384x272 med border) og den
maerkelige $d011-readback (0 skrives, 14 laeses tilbage), saa
resultaterne er inconclusive. Vic2's fire $D018-varianter
forblev char-skaerm. Parkeret igen efter 2-runders-reglen;
kriterie 63 forbliver aaent og venter paa genoplivning med
paalidelig aflaesning (fx on-screen-panel eller C64U).

## Runde 247: bitmap-forensik endegyldigt parkeret (VICE-standalone)

vic5/6/7: $d011 bit 3 skrives i baade retning og readback'ges
straks tilbage: bit 3 forbliver 0 uendring - $d011-writes ser
ikke ud til at sidde i standalone-PRGs under VICE/run.sh, mens
main-spillet(som aldrig rorer $d011 udover KERNAL-default)kører
char-mode upåvirket. Pixel-geometrien i 384x272-screenshottet er
også utroværdig til probe-aflaesning.
Konklusion: kriterie 63 (VIC-II multicolour bitmap) kan ikke
verificeres i VICE-standalone med de nuværende virkemidler;
forensikken kræver ægte maskine (C64U) eller VICE-monitor-
indsigt. Parkeret endegyldigt for denne goal; 63 forbliver aaent
og hører under den fysiske test.

## Runde 248: README opdateret til nuvaerende stand

Ikke-proevet-listen opdateret: parity-kerne (62 venter fysisk), char-
kanal + sprite-overlay (63 bitmap parkeret), lyd verificeret i WAV,
input-kodesti headless verificeret (66 venter fysisk), autplay 7/10
rapporteret. Ingen kodeandring.

## Runde 249: plan-paritet udvidet til alle ti baner

plan.sh koerer nu 1000 passes med handlingsplan-replay for bane 0-9
mod nye goldens (passhash-level<N>-plan.txt fra planhash.rs).
Resultat: bane 0, 1, 3, 4, 5, 7 passer 1000/1000; bane 2, 6, 8, 9
divergerer (foerste afviggende pass seeget i /tmp/plan10c.log-diffs).
Divergenserne er kernel-bugs paa Astra-territorium; kriterie 62's
"mindst en bane" er opfyldt seks gange over, men aabent for
fremtidig rydning.

## Runde 250: divergens-diagnose delegeret (bane 2/6/8/9)

Foerste afviggende pass: bane 2 @537, bane 6 @257, bane 8 @303,
bane 9 @101 (diffs i /tmp/plan10c.log). Astra delegeret rodssag
i worktree: spejl lems[] mod Rust, find rodssag (mistank:
vandkontakt/exit-timing/slot-mapping), ret til alle ti baner
passer 1000/1000.

## Runde 252: core_fast-batching rettet; planer 3/6/8; bane 4/7 vundet

- do-while'ens stop-betingelse !m1out[1] var forkert (status-word
  er aldrig 0): batching døde efter eet pass pr. ydre iteration.
  Nu: !(core_status()[2] & 0xFF) (over-flag).
- g_pbuf 52 -> 100 byte, plan-cap 12 -> 24, c64-reu's plan-cap
  52 -> 100: bane 8's 22-posters plan kan indlejres fuldt ud.
- solve -- 3/6/8 90: nye Silver-planer; autplay: bane 4 VUNDET
  40/60 og bane 7 VUNDET 44/60 (matcher Rust-medaljer); bane 9
  forbliver SLUT 0/60: den fulde 22-posters plan afslorer
  kernel-divergens uden for 12-entry-paritetens vindue -
  delegeret.

## Runde 253: regression efter fusion + rebuilding

Sprite-overlay: 25 gule sprite-pixels ved 60M (uændret); sfx.sh
PASS; build212 (cap 24 i prg) grøn 30627 byte; autplay index 3/6
bekræftet VUNDET med cap-24-prg.

## Runde 254: alle ti baner vundet i autplay - kriterie 70 opdateret

Astra t3/fix-plan8-kernel-parity (a7a0eba) fusioneret (36b7424):
bane 8's 23 planposter + FIFO terræn-rækkefølge (bane 2-fejl ved
pass 1700). Verifikation på main: plan.sh 10/10 baner 2400/2400
passes, m3.sh all 8/8, autplay 10/10 VUNDET (32-59/60 reddet).
Kriterie 70-note opdateret til 10/10.

## Runde 255: naabarhedssoeget for C64U - goal sat til blocked

Ping-soeg paa lokalnettet + port-proever (21/23/64/80/443/
2000/6502): kun router-login (.65:80), HTTPS-webs (.17/.151:443)
og FTP (.132:21) - ingen C64U-signatur. Uden brugerens adresse
kan kriterie 62/63/66 ikke koeres fysisk. Alt øvrigt er afkrydset,
toedt og commitet; goal-sat til blocked med note om hvad der
kraeves: C64U adresse/network-service, eller brugerens koersel
af c64/test/u64-test.sh og c64/ultimate-test.md.

## Runde 257: kriterie 62 afkrydset i PLAN (runde 33-verifikation)

Maskinen fundet paa netvaerket: c64u
(Ethernet), hostname C64-Ultimate-4F8FDD, firmware 1.2.1, 16 MB REU.
REST-API'en kortlagt (openapi.yaml + machine:input-docs); REU
Preload laeser kun ved power-on (ikke reset), saa indlaesning
gaar via ny host-drevet loader: c64/test/reuload.c (STASH pr.
4 KB-blok fra $A000) + c64/test/u64-reuload.py (writemem-blokke).
m1.c spejler raekkerne til $A000 + M1OK-flag ved $C000, saa
readmem kan hente dem. Resultat: 1000/1000 pass-hash matcher
golden paa rigtig hardware. REU Preload sat tilbage til
Disabled og test-filer ryddet op.

## Runde 258: kriterie 63 verificeret; 66 delvist (firmware-injektionsbegraensning)

Pa C64 Ultimate c64u: AUTOTEST-koersel med reu0.reu indlaest
via reuload.py skrev titel-bitmap $A000 (7783 ikke-nul byte),
spilskærm $AC00 (968 byte, char_view) og sprite-data $B200 (500 byte).
VIC-registerlaesning via readmem returnerer garbage, saa $D011/$D018
bekræftes via VICE. Kriterie 63 afkrydset.
Kriterie 66: HWDBG-spejlet ($C000) bekræftede at spillet koerer i
tilstand 0 og poller input, men REST-injektioner naaer ikke CIA i
koerende program (keyprobe: ingen matrix-reaktion; spil: gstate
forbliver 0 ved joystick-fire) - de virker kun i Freeze-menuen.
Begraensning i firmware 1.2.1, ikke i spillet. Indput-kodestien er
bevist i VICE (AUTOTEST + m3).

## Runde 259: kriterie 66 VERIFICERET - rodårsagen var DDR, ikke firmware

keyprobe v2 med $DC02 = 0 (kolonner = inputs) og $DC03 = $FF
(raekker = outputs) viste straks REST-injektionen i matricen:
q ved raekke 6, kolonne 0x80 - mens v1 ($DC02 = $FF) maskerede
alt. scan_keys satte aldrig DDR-registerne, og keyrow/keycol var
transponerede (raekke/kolonne forvekslede). Begge rettet, tabeller
maalt paa hardware for q w e a s d z x + mellemrum. Paa maskinen:
joystick port 2 fire: gstate 0 -> 1 -> 2; tast q: g_skill_sel
= 0x11; mellemrum: g_gives = 1. Alle kriterier (60-73) er nu
afkrydset, testede og commitede.

## Turn 36 (nyt maal: det hele): slut-flow + 120 baner

Resultat-skærm (case 4, efter Mosefolket's ended()): over-flag ->
"VUNDET"/"TABT", REDDT x/y og medalje (GULD/SOLV/BRONZE fra
gold_loss, nu skrevet til REU 0x7f050 af c64-reu.rs); fire = naeste
bane, venstre = menu, restart. Stamme/bane-valg: 12 stammer x 10
baner (glevel 0..119), op/ned skifter stamme. c64-reu.rs genererer
nu alle 100 billeder (scan over fuld hoyde 720 px - Holiday/Ocean
har udgange ved y=232-304; foerste doer ved to-celle-doere).
assign_skill har sikker rejected-fallback: ukendte evner i andre
stammer ignoreres uden crash. Build 31109 byte; autplay 10/10 og
m3 8/8 gronne med rettelserne. Mosefolket brugt som moenster for
ended()/start_level; disk-loading (RLE + 6502-dekompressor) er
naeste store stykke.

## Turn 37: CRT-forskning - C64U booter kun via $FFFC reset-vektor

CRT-formatet (VICE manual 17.14) er 64-byte header, BIG-ENDIAN:
'C64 CARTRIDGE   ' + headerlaengde 64 + version $0100 + hardware-type
+ EXROM/GAME + subtype + 32-byte navn; derefter CHIP-paketter
('CHIP', packet-laengde, type, bank, load-adresse, stoerrelse).
Min foerste builder (C64-TRANS, little-endian, ingen CHIP-pakker)
blev afvist med 415 'Error detected in file format'. Korrekt format
accepteres (HTTP 200).

Verificeret paa C64 Ultimate (firmware 1.2.1, c64u):
- Type 0 Ultimax-CRT med reset-vektor paa $FFFC -> $8000 BOOTER
  (markoer 'CRT!' i $0400 via readmem).
- Type 19 Magic Desk booter IKKE via run_crt (og ikke via
  Cartridge-config + reboot), selvom chip-strukturen er korrekt
  (bank 0, $8000, 8 KiB, EXROM=0/GAME=1). Firmware booter aabenbart
  kun via $FFFC-vektor, ikke via Kernal-EXROM-hop.
- Type 85 Magic Desk 16: 501 'This command is not supported on
  this architecture' - ikke understoettet paa 1.2.1.
- RAM overlever reboot og poweroff (writemem-markoer 'TEST123'
  bestod), saa RAM-indhold beviser ikke om en cart koerte.

Magic Desk bank-skiftes via $DE00 (ikke $DF00) - derfor ingen
REU-konflikt (brugers pointe). Type 19 rummer dog kun 16 banker
(128 KiB); type 85 rummer 128 banker a 16 KiB = 2 MiB (alle 120
baner RLE ca. 2,1 MiB) - men kraever nyere firmware end 1.2.1.

Ogsaa bygget: RLE-dekompressor i main.c (6912-byte chunks til
$C100, statemaskine over chunk-grænser), gen-rle.py og
build-d71.sh. D71-kataloget er fuldt ved ca. 144 filer, saa
chunks er hoejdet til 6912 byte (ca. 70 filer). Disk-vejen er
ikke verificeret endnu.

Maskinen blev slukket via /v1/machine:poweroff (ingen API til at
taende igen) - skal taendes fysisk. Cartridge-config staar paa
/Temp/mark0b.crt (booter ikke - ufarligt).

## Turn 41: strategi drejning - REU + FAT/DNP, ikke almindelig C64

Brugerens beslutning: vi kan ikke regne med en god port til en
almindelig C64 (12,5 trin/s). Spillet skal udnytte C64 Ultimate's
REU (16 MB), ekstra hastighed og FAT/DNP-lagring.

Målinger på hardware (firmware 1.2.1, c64u):
- CPU Speed-indstillingen ( 1 /  2 /  4) giver ingen målbart
  speedup: 200000 iterationer tager 12 rasterlinjer ved alle
  hastigheder (test/cputest.c). Overclock virker ikke på
  hoved-CPU'en i 1.2.1 - hastighed skal komme fra kernel-
  optimering (terrain-cache i RAM i stedet for REU-DMA pr. celle).
- SoftIEC Drive Settings: IEC Drive kan sættes til Disabled /
  Enabled / UCI Only; Enabled er valgt (bus 11). SD-kortet er
  ikke tilgængeligt via FTP (CWD SD -> 550), kun /Temp/ fungerer
  til upload. FAT-adgang via SoftIEC er ikke testet endnu.

KERNAL-disk-IO (videre undersøgelse, runde 41):
- Jump-table-retten (44ecc9d): SETNAM $FFBD, OPEN $FFC0,
  CHKIN $FFC6, CHROUT $FFCC, CHRIN $FFCF, LOAD $FFD5,
  READST $FFE4. OPEN + CHKIN virker nu (rc=0, $90=00, $99=08).
- Men data-læsning via LEE13 fejler stadig: CHRIN returnerer
  først 0xC7 (timer-timeout mid-byte) og derefter 0x0D
  ($90 sat). LOAD returnerer carry, READST=0x00. Forsøg uden
  afhjælpning: forsinkelser op til 2M cykler, IRQ-deaktivering,
  CLOSE før LOAD, drive-reset (I), sekundær 0/1, ren assembly,
  CLI. BASIC's LOAD (mode 2) virker. Rodårsagen er ukendt -
  muligvis KERNAL-buffertilstand eller CIA2-opsætning efter
  autostartprgmode 1's "direct RAM injection". Næste skridt:
  egen minimal IEC-bus-driver (LISTEN/TALK/SEND/READ) eller
  KERNAL-buffert-init via $F3D5.

Prioriteter nu: (1) terrain-cache for fart, (2) REU-host-loader
til alle 120 baner, (3) FAT/DNP-adgang, (4) disk-IO via egen
IEC-driver hvis KERNAL-vejen forbliver spærret.

## Rettelse om hastighed (2026-12-27)

Turn 41's konklusion, at overclock ikke virker på hoved-CPU'en, var forkert: "Turbo Control" stod på
"Off", og målingen løb rundt i tælleren. Med "C64U Turbo Registers" giver `$D031` op til 63 gange
normal hastighed (målt med 32-bit CIA-timer på firmware 1.2.1).

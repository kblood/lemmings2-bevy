# Stammerne på C64: sådan flytter man en evne

Referencen er altid pc-reglerne i `crates/l2-sim`. Målet er samme tilstand
trin for trin, og samme faste jord.

## Status

- Kernen spiller alle banemål (22×84 til 82×24, 1–4 indgange).
- Classic: `sh c64/build.sh test` 10/10 vundet, `test/m3.sh all` 8/8,
  `test/plan.sh` 10/10, og med evnerne blandet `test/blandet.sh` 10/10 (3000 trin
  og samme jord).
- Flyttet: jumper (01), scooper (08), skater (0a), clubbasher (0f), fencer (1c),
  stomper (1d) og det fælles grundlag nedenfor.
- Alle 110 stammebaner, 800 trin, tildelinger kun af
  `11,12,13,14,15,16,18,33,08,0f,1c,1d,01,0a`: 108 stemmer (før 80). De to andre:
  bane 69 (pc'en ændrer jorden gennem en objektanimation) og 108 (gynger).
- Samme kørsel med 2500 trin: 106 stemmer. Ud over de to: bane 55 og 95, hvor en
  figur fanger en gynge.

Med en mus, der selv flytter sig (`--mus`), stemmer 107 af de 110 ved 800 trin:
bane 95 fanger da en figur i en gynge allerede i trin 753.

Mange baner får få tildelinger på den måde, og fælder prøves kun, hvor figurerne
går i dem af sig selv. Tallet siger mest om den fælles kerne.

## Det fælles grundlag

| Del | Hvor | pc |
|---|---|---|
| Flugt: `set_velocity`, `fly_on`, stød, landing, tilstand 0x41 | `asm/flight.s` (kernen) | `motion.rs`, `surface.rs`, `step.rs` |
| Fælder og objekter: link-art 2, 5, 6, 7, 8, 9, 11, 12, deres tilstande, `run_objects` og animationens billedtællere | `common/objects.s` | `contact.rs`, `objects.rs` |
| Eksplosionens krater og tryk | `common/crater.s` | `step.rs`, `projectile.rs` |
| Is (og skater) | `common/ice.s`, `skills/0a-skater.s` | `surface.rs` `slide` |
| Markørens `takes()` for stammerne | `view.c` (tabellen `$b104`) | |

Filerne i `common/` kommer med i alle banes overlays, eller, med en linje
`/* kun: 1,2,6 */`, kun på baner med et objektlink af den art (`common/objects.s`
gør det; den fylder 2,7 KB). Kontakten, lunten og isen kalder overlayet gennem
krogene `hook_object`, `hook_explode` og `hook_ice`, som `.ovl.init` sætter.

Banebilledet har fået tre ting, som C64'en ikke kan regne ud:

| REU | indhold |
|---|---|
| `0x53000` | de færdige kast (`$2a8c`, under tabellerne `$4000`–`$CFFF`) |
| `0x54800` | antal billeder i hver objektdel, på pladsen (adresse − OBJECTS) / 2 |
| `0x7a600` | animationerne for alle `$90` tilstande (før kun til `$7d`) |

Objektposterne og linkene læses og ændres i `0x40000` og `0x41000`.
**Banebilleder og pakken skal laves forfra** (`c64-reu`, `c64-gfx`, `build.sh`,
`pack.py`).

Ikke flyttet:

1. **Gynger** (link-art 14, `swing.rs`, `catch()`): fanger figurer i luften.
   Banerne med dem melder F1 fra første trin.
2. **Kontakter** (art 10, én bane) og **hælderen** (art 13, én bane): F1.
3. **Kanoner, der flyttes med musen** (art 0, 1, 3, 4: `touch_object`), viftens
   vind og alt andet, der følger musen. Kernen og paritetsprøven har musen (se
   "Musen"), men ingen kode bruger den endnu.
4. **Objektanimationens ændring af jorden** (`redraw`, kun i billedudsnittet).
5. **Spillet selv:** objekterne står stille på skærmen, `HIDDEN` skjuler ikke
   figuren, menuen vælger kun Classic, og spillet sætter ikke `kmouse_*` eller har
   en vifteknap. `./build.sh script` åbner alle baner til
   `test/play.py`. Ingen af stammernes evner eller fælder er set i selve spillet.

## Opbygning

| Hvor | Hvad |
|---|---|
| `asm/tribe.s`, `asm/tribe.inc` | banestart, tabeller, kontakt, stammernes trin, hjælpere |
| `asm/walk.s`, `terrain.s`, `core.s` | gang/fald m.m., jord og stempler, Classics trin |
| `skills/XX-navn.s` | én evne (XX = tilstandsnummeret i hex) |
| `lib/navn.s` | kode, flere evner deler |
| `common/navn.s` | kode, der kommer med i alle overlays (eller efter `kun:`) |
| `asm/flight.s` | flugt: fælles for alle stammer, ligger i kernen |
| `tribes/<stamme>/*.s` | kode, kun den stamme har (ingen endnu) |
| `ovl/head.s`, `tail.s`, `ovl.sh`, `ovl.py` | bygger overlays |
| `plads.py`, `anslag.txt` | plads tilbage pr. bane |
| `link.ld`, `swap.S` | hukommelsesplanen og skiftet mellem kerne og menuer |

`ovl.py` bygger ét overlay pr. bane: de `skills/`-filer, der passer til banens
(højst otte) evner, plus `common/`, stammens egne filer og det, filerne beder om.
Baner med samme filer deler overlay (ca. 80 forskellige for de 110). En ny fil
`skills/XX-navn.s` kommer selv med på de rigtige baner; der er ingen lister at
rette. Banernes evner og objektarter står i `build/levels.skills`, som
`c64-survey` skriver af spildata (ikke i git), når den mangler eller er ældre
end programmet. Alt linkes i én omgang med kernen, så overlayet kalder kernens
rutiner direkte. Overlayet lægges i banens REU-billede på `$3C000` (16 KB), og
`tribe_init` henter det ind ved banestart, i op til tre dele.

`ovl.py` fordeler selv filerne på de tre områder i RAM. Det mindste, den kan
flytte, er en sektion i en fil: del meget store filer med
`.section ".text.navn"`. Skriv **ikke** `.ovl2`/`.ovl3` i nye filer.

Et overlay hører til netop den `.prg`, det blev bygget med (et id tjekkes, F0
ellers). **Efter `sh build.sh` skal pakken laves igen med `pack.py`.**

Classic (stamme 0) har sit eget trinforløb i `core.s`. Stammerne bruger
`tribe_ticks`. Rør ikke Classics forløb.

## Sådan flytter man en evne

1. Find tilstanden i `states_a.rs`/`states_b.rs` (trinnet) og i `enter.rs`
   `start_state` (indgangen). Læs også, hvilke andre tilstande den går til.
2. Lav `skills/XX-navn.s` (XX = evnens nummer i hex; navnet som i tabellen
   nedenfor).
3. Skriv en post pr. tilstand:

```asm
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x1d
    .word step1d, load_anim     /* trin, indgang (0 = behold den residente) */

.section ".text", "ax", @progbits
step1d:
    ...
    rts
```

4. Kør `python3 c64/test/paritet.py circus:4 --skills 1d`, og til sidst
   `c64/test/stammer.sh` og `python3 c64/plads.py --kort`.

Gode forbilleder: `skills/1d-stomper.s` (kortest), `08-scooper.s` (masker og
pc-tabeller), `0f-clubbasher.s` og `1c-fencer.s` (`lib/digstep.s`).

Regler:

- **Ingen `.bss`** i overlayfiler. Variable lægges i `.data` (kopieres ind ved
  banestart og er derfor nulstillet for hver bane). Data pr. lemming skal ligge
  i `xrec` (v26–v2e, hot_x, hot_y, stat), for rutinen deles af alle lemminger.
- Fælles kode: `/* needs: lib/navn */` i filen. Det gælder også en anden
  evnes fil: går din kode til en tilstand, der bor i `skills/YY`, så skriv
  `/* needs: skills/YY-navn */` (banen har ikke nødvendigvis evnen YY).
- Banestart: `.section ".ovl.init"` + `.word rutine`. Kode hvert trin efter
  lemmingerne, før stemplerne: `.ovl.tick`. Klik og holdt knap: `.ovl.input`.
- `prog_fetch` når kun `$4000`–`$CFFF`; tabeller under `$4000` skal med i
  banebilledet for sig, som kastene på `$2a8c`.
- Ting, pc'en kan, men overlayet ikke kan endnu: `lda #kode; jsr missing`, så
  paritetsprogrammet siger det i stedet for bare at afvige.

### Grænsefladen til kernen

Figuren, der regnes på: `px py dir state frame fall turned gone abilities
counter` (`current`) og `v26 v28 v2a v2c v2e hot_x hot_y stat` (`xrec`).
Ordene er 16 bit; `hot_x`/`hot_y` er fortegnsbytes.

| Rutine | Gør |
|---|---|
| `load_anim` (A = tilstand) | skift tilstand, animation og hotspot |
| `enter_state` (A) | pc `start_state` via tabellen; `assigned`, `ent_ok` |
| `enter_walk`, `enter_fall` | tilbage til gang/fald |
| `probe` | jord under figuren? (NE = ja) |
| `up`, `down`, `beside`, `reverse`, `advance_frame` | flyt og vend |
| `point` (A = dx, Y = dy) | `t_x/t_y` = figuren + (dx, dy) |
| `point_dir` | som `point`, men dx spejles med retningen |
| `solid_at` | fast jord i `t_x/t_y`? |
| `set_velocity` (A = vx, X = vy) | kast figuren (derefter `enter_state` 0x41 e.l.) |
| `fly_on`, `fly_low` (A = hovedhøjde) | et trins flugt; C = ramt, A = 1 gulv, hovedhøjden væg, `$ff` loft |
| `finds_ground`, `land`, `land_hard`, `crash` | efter et stød |
| `bounce` (A), `bump_head`, `back_one`, `half_v2a` | vend, stop og fald |
| `skilled` (A = maske over `abilities`) | skift til en væg-, fald- eller skærmevne |
| `set_throw` (A), `play` (A/X = tabel) | pc'ens færdige kast; billedliste |
| `surface`, `slide` (`common/ice.s`) | vandoverfladen; glid på is |
| `queue_stamp` (A = maske, Y = billede) | grav med en af pc'ens masker i `t_x/t_y` |
| `steel_table` (A/X = tabel, Y = antal) | pc `steel()`: A = 1 ved stål |
| `steel_up` (A = k) | stål i (`t_x`, py − k)? |
| `prog_fetch` (A/X = adresse, Y = antal) | programmets tabeller `$4000`–`$CFFF` til `prog_buf` (høj byte først) |
| `kmouse_*`, `fan` | musen og viften (nedenfor) |
| `cell_fetch`, `liquid` | cellen og væsken i `t_x/t_y` |

Se kommentaren ved hver rutine for, hvad den ødelægger. Kræver en evne noget
nyt i kernen (nye stempler, der *bygger*, skud, objekter), så lav det i `asm/`
som en særskilt commit, ikke i et overlay. `queue_stamp` kan i dag kun slette.

## Musen

Kernen har musen som pc'en (`game.rs` `take_input`, uden panelet):

| Variabel (`tribe.s`) | Indhold | pc |
|---|---|---|
| `kmouse_x`, `kmouse_y` | musens sted i banens punkter, sat før `core_pass` | `mouse` |
| `kmouse_keys` | 1 venstre knap holdes, 2 viften er valgt, sat før `core_pass` | `left`, `mode` |
| `kmouse_held`, `kmouse_click` | knappen; 1 i det trin, den går ned | `held`, `clicked` |
| `kmouse_px`, `kmouse_py` | stedet i forrige trin (cellen til `touch_object`) | `pointed` |
| `fan` | viftens styrke 0–8, gælder fra næste trin | `fan` |

Trinnene ser stedet og knappen fra samme trin. Holdes knappen på banen (og
viften ikke er valgt), kaldes rutinerne i `.ovl.input` efter trin og tildeling;
`kmouse_click` skiller klik fra hold. Et klik giver ikke en figur en evne; det
gør spillet med `core_give`. Flere filer kan stå på listen: hver ser selv, om
klikket er dens. `fan_force` (pc'ens tabel `$1c264`) og vindtabellerne er
ikke i banebilledet endnu.

## Paritet

```sh
export L2_DATA=... VICE_ROMS=...
python3 c64/test/paritet.py circus:4                    # banens evner på skift
python3 c64/test/paritet.py circus:4 --skills 08,0f     # kun disse
python3 c64/test/paritet.py 34 35 36 --passes 2000      # flere baner på én gang
python3 c64/test/paritet.py circus:4 --script fil       # linjer: trin evne [lemming]
python3 c64/test/paritet.py circus:4 --mus              # en mus, der selv flytter sig
c64/test/stammer.sh                                     # alle 110 (SKILLS, PASSES)
```

I et script styres musen med `trin mus x y [taster]` (banens punkter; 1 knap,
2 vifte), og den bliver stående til næste linje:

```
50 mus 200 100 2    # viften valgt
60 mus 200 100 3    # knappen holdes: styrken stiger
95 mus 300 60 1     # viften fra, klik og hold
```

Meld de evner, du har flyttet, i `SKILLS`. Melder det første trin, der afviger,
felterne for de lemminger, det gælder, de seneste tildelinger og hvad C64'en
mangler (`core_missing`). Efter sidste trin sammenlignes den faste jord og de
linkede objektposter også (hashen ser ingen af dem), og viftens styrke trin for
trin. Filer: `c64/build/paritet/bane<N>/`. Sæt `CYCLES_PER_PASS` op, hvis
programmet ikke når igennem. Kør ikke to `paritet.py`, `build.sh` eller `ovl.sh`
samtidig i samme worktree (fælles byggemappe); giv den i stedet flere baner.

Før commit: `sh c64/build.sh test`, `c64/test/m3.sh all`, `c64/test/plan.sh`,
`c64/test/blandet.sh`, `c64/test/stammer.sh`.

Et nyt worktree mangler den ignorerede mappe `c64/build` (spildata; må aldrig i
git). Kopiér den fra hovedudtjekningen (uden at skrive i den), og lav så
banebillederne forfra: `cargo run --release -p l2-sim --example c64-reu -- 120`
og `cargo run --release -p l2-sim --example c64-gfx`. `plan.sh` skriver `reu0-9`
om uden grafik: kør `c64-gfx` og `build.sh` bagefter.

## RAM

Planen gælder under spillet. `link.ld` har en region til hvert område, så bygget
fejler, når et område løber fuldt eller rammer et andet (lld og `ASSERT`;
overlayenes assertions skrives af `ovl.py`).

| Område | Under spillet | Uden for spillet |
|---|---|---|
| `$033C`–`$03FB` | kernens celletabel | |
| `$0400`–`$07FF` | lemmingbilledernes tabel, kernens rækketabeller | KERNAL-skærm (kun fejlbeskeder ved start) |
| `$0801`–`$57FF` | program, data, bss og stak (ned fra `KERN` = `$5800`) | samme |
| `$5800`–`$7BFF` | **kernen** (`core`, `walk`, `terrain`, `tribe`, `flight`, `bob`) | **menuerne** (`front.c`, `$5800`–`$87FF`) |
| `$7C00`–`$87FF` | overlay, del 3: 3072 byte | menuerne |
| `$8800`–`$887F` | sigtekorn | hånden |
| `$8880`–`$8BFF` | fremgangen, kernens blokeringstabeller | samme (fremgangen overlever spillet) |
| `$8C00`–`$8FFF` | skærm A | skærm A |
| `$9000`–`$9FFF` | overlay, del 1: 4096 byte | banekopien i VICE (`$9E00`), før overlayet hentes |
| `$A000`–`$BF3F` | bitmap A | bitmap A |
| `$C000`–`$C47F` | skærm B, sigtekorn | skærm B, hånden |
| `$C480`–`$CFFF` | overlay, del 2: 2944 byte | kortets buffere (`$C500`–`$C7FF`) |
| `$D000`–`$DFFF` | RAM under I/O: `bob.s`' tabeller, musikkens ring | samme |
| `$E000`–`$FF3F` | bitmap B | bitmap B |

Hver bane har **10109 byte** til sit overlay. I dag bruger de højst ca. 4500.

### Plads med de evner, der mangler

`python3 c64/plads.py` (efter `sh c64/ovl.sh`) viser hver bane: det byggede nu,
anslaget for de manglende evner og biblioteker (`anslag.txt`, ca. 9 byte pr.
linje i pc'ens kode) og resten. Når en fil findes, tælles den målt i stedet;
`anslag.txt` skal ikke rettes. Målt 28/12, mindste rest pr. stamme:

| beach | cavelem | circus | egyptian | highland | medieval | outdoor | polar | shadow | space | sports |
|---|---|---|---|---|---|---|---|---|---|---|
| −435 | 577 | 168 | 490 | 950 | −750 | 3260 | −1000 | −1791 | 540 | −83 |

105 baner har plads. Fem løber over efter anslaget: 96 (−1791), 89 (−1000), 70
(−750), 20 (−435) og 118 (−83). Bygget fejler for dem, først når deres sidste
evner kommer (`ovl.py` siger hvilken bane og fil). Så, i denne rækkefølge:

1. Skriv mindre: `superlem` (bane 89, 96, 20, 118) og `roper` er anslået til
   1400 og 600 byte og står på næsten alle fem. Læg tabeller i REU'en.
2. Del `common/objects.s`, så en bane kun får de objektarter, den har (flere
   filer med hver sin `kun:`-linje). Bane 96 og 70 har objekter.
3. Sænk `KERN` i `link.ld` til `$5400` og læg `OVL3` på `$7800`, `$1000` byte
   (`asm/tribe.inc` og `REGIONS` i `ovl.py`): 2048 byte mere til alle baner, men
   programmet har så kun ca. 950 byte til stak og ny resident kode i stedet for
   3000. Lav det som en særskilt commit, og meld det.

Fri plads (målt 28/12, `llvm-readelf -S build/l2c64.prg.elf`):

| | byte | til |
|---|---|---|
| program, bss og stak | ca. 3000, heraf stakken | ny resident kode og data |
| kernens område | ca. 400 | det, alle stammer bruger hvert trin |
| menuernes område | ca. 2100 | menuerne |
| `$DA40`–`$DAFF`, `$DF00`–`$DFFF` | 448 | tabeller (kun med `$01` = `$34`) |

Regler:

- **Kerne og menuer** ligger på samme adresser. `swap.S` gemmer begge i REU'en
  (`$5E0000`, `$5E8000`), før bss nulstilles; `main.c` kalder `swap_front()` og
  `swap_kernel()`, før den anden bruges. Intet i kernen må kaldes, mens menuerne
  ligger der (heller ikke `core_status`), og omvendt.
- En funktion i `front.c`, der skal kaldes under spillet, skal omdøbes til
  `LOWCODE` i `build.sh` ligesom `front_total`. `front.c` oversættes derfor uden LTO.
- Kernens kode skal stå i `.text.kern`; almindelig `.text` bliver i programmet.
- Vokser kernen forbi `$8000`, eller menuerne forbi `$8800`: sænk `KERN` i `link.ld`.
- prg'en fylder ca. 37 KB, for stak og bss er nuller i filen, og menuerne ligger
  efter kernen (op til ca. `$9C00`). Efter en reset skal den hentes igen; `RUN`
  alene virker ikke.
- Programmet linkes ikke længere med Rust-biblioteket (kun `memcpy`, `memcmp` og
  `strlen` blev brugt; llvm-mos' egne sparer ca. 1 KB). `build.sh` kræver derfor
  ikke docker.

## Hvem bruger hvad

Allerede i kernen: digger 11, climber 12, builder 13, basher 14, miner 15,
floater 16, exploder 18, blocker 33. Flyttet til overlay: 01, 08, 0a, 0f, 1c, 1d.

Hver banes evner står i `build/levels.skills`; `c64-survey` uden argument viser
stammernes fulde lister.

Mangler, fælles først (en evne laves **én** gang og deles):

| Evne | Stammer | Baner | Hvilke (hvis få) |
|---|---|---|---|
| 22 platformer | 11 | 57 | |
| 03 filler | 11 | 38 | |
| 2d roper | 11 | 31 | |
| 06 attractor | 11 | 27 | |
| 30 gluepourer | 11 | 22 | |
| 04 ballooner | 10 | 18 | |
| 07 bomber | 10 | 18 | |
| 17 laser | 10 | 15 | |
| 02 runner | 9 | 32 | |
| 1f stacker | 9 | 31 | |
| 24 flamethrower | 9 | 15 | |
| 1a bazooker | 8 | 13 | |
| 2e twister | 8 | 11 | |
| 2a rockclimber | 7 | 14 | |
| 09 hopper | 7 | 12 | |
| 05 archer | 6 | 16 | |
| 25 superlem | 6 | 11 | |
| 2c shimmier | 6 | 10 | |
| 20 polevaulter | 6 | 10 | |
| 29 slider | 6 | 9 | |
| 21 mortar | 6 | 8 | |
| 2b jetpack | 6 | 7 | |
| 0d roller | 6 | 6 | |
| 2f sandpourer | 4 | 6 | beach, egyptian, medieval, outdoor |
| 23 diver | 4 | 5 | beach, outdoor, space, sports |
| 28 parachute | 4 | 5 | cavelem, egyptian, medieval, outdoor |
| 1b spearer | 4 | 5 | medieval, outdoor, space, sports |
| 32 hangglider | 4 | 4 | beach, cavelem, highland, outdoor |
| 31 icaruswings | 4 | 4 | highland, medieval, outdoor, polar |
| 0b kayaker | 3 | 5 | beach, outdoor, sports |
| 0c swimmer | 3 | 3 | beach, egyptian, shadow |
| 0e carpet | 3 | 3 | beach, circus, sports |
| 19 magnoboots | 3 | 3 | polar, space, sports |
| 10 thrower | 2 | 5 | highland, polar |
| 26 surfer | 2 | 2 | highland, medieval |
| 27 planter | 2 | 2 | outdoor, shadow |
| 1e skier | 1 | 2 | polar |

## Deling mellem flere agenter

Del efter evnefamilie, ikke efter stamme (næsten alle evner bruges af flere).
Forudsætningerne (overlay pr. bane, museinput) er lavet. Fire agenter kan arbejde
samtidig; med tre tager én agent både 3 og 4's evner. Hver ejer sine filer, og
ingen retter i de andres.

| Agent | Evner (stammer / baner) | Egne filer ud over `skills/` |
|---|---|---|
| 1. Byg og hæld | 22 platformer (11/57), 03 filler (11/38), 1f stacker (9/31), 30 gluepourer (11/22), 2f sandpourer (4/6), 27 planter (2/2); hælderen (art 13) | `lib/pour.s`, `common/pourer.s` (`kun: 13`), **`asm/terrain.s`** (stempler, der tegner) |
| 2. Skud og ødelæg | 2d roper (11/31), 07 bomber (10/18), 17 laser (10/15), 24 flamethrower (9/15), 1a bazooker (8/13), 2e twister (8/11), 05 archer (6/16), 21 mortar (6/8), 1b spearer (4/5), 10 thrower (2/5) | `lib/shot.s`, `lib/rope.s`, `lib/beam.s`, `common/crater.s` |
| 3. Fart, vægge og vand | 02 runner (9/32), 06 attractor (11/27), 2a rockclimber (7/14), 09 hopper (7/12), 2c shimmier (6/10), 20 polevaulter (6/10), 29 slider (6/9), 0d roller (6/6), 23 diver (4/5), 0b kayaker (3/5), 0c swimmer (3/3), 19 magnoboots (3/3), 26 surfer (2/2), 1e skier (1/2) | `lib/run.s` (`follow_ground`), `lib/water.s`, `lib/ride.s`, `common/ice.s` |
| 4. Luft og objekter | 04 ballooner (10/18), 25 superlem (6/11), 2b jetpack (6/7), 28 parachute (4/5), 32 hangglider (4/4), 31 icaruswings (4/4), 0e carpet (3/3); gynger (art 14), kontakter (10), kanoner med musen (0, 1, 3, 4) | `lib/wind.s`, `common/objects.s`, `common/swing.s` (`kun: 14`), `common/cannon.s` |

Afhængigheder:

- 10 thrower og 1b spearer bruger løbet: agent 3 laver `lib/run.s` (og 02 runner)
  **først** og committer det for sig; agent 2 henter det.
- Agent 2 og 4 melder sig begge på `.ovl.input`; de deler ingen variabler der.
- Hælderen er agent 1's, selv om de andre objekter er agent 4's.
- Kun agent 1 lægger bygge-stempler i kernen. Andre, der skal tegne, henter dem.

Fælles filer, og reglen for dem:

| Fil | Regel |
|---|---|
| `asm/tribe.s`, `tribe.inc`, `walk.s`, `core.s`, `flight.s`, `core.h` | kun tilføjelser, i en commit uden andet, så de andre kan hente den med det samme. Rør ikke Classics forløb. Kernen har ca. 400 byte tilbage til alle fire |
| `crates/l2-sim/examples/common/image.rs` | nye tabeller i banebilledet (skud, vind): en egen funktion pr. gruppe og én linje i `build()`. REU: agent 2 `$53100`–`$534FF`, agent 4 `$53500`–`$53BFF`, de andre `$53C00`–`$53FFF`. Lav banebillederne forfra bagefter |
| `test/paritet.*`, `examples/c64-paritet.rs`, `ovl.py`, `link.ld`, `plads.py`, `anslag.txt` | rettes ikke; meld, hvad der mangler |
| `test/stammer.sh` | hver agent føjer sine evner til `SKILLS`-listen som det sidste; ved konflikt tages foreningen |
| `STAMMER.md` | hver agent retter kun sit eget afsnit under "Status pr. agent" |

Fremgangsmåde for hver agent:

1. Eget worktree og egen gren fra denne gren; kopiér `c64/build` og lav
   banebillederne forfra (se "Paritet").
2. Én evne ad gangen: skriv den, kør `paritet.py` på en bane, der har den (søg i
   `c64/build/levels.skills`), med den og de allerede flyttede, og commit, når
   den stemmer. Brug `--mus` eller et script med `mus`-linjer til evner, der
   følger musen.
3. Før aflevering: prøverne under "Paritet" og `plads.py --kort`. Grenene flettes
   én ad gangen, og prøverne køres efter hver fletning.

Til sidst en agent pr. et par stammer, der spiller stammens ti baner igennem med
`paritet.py` og retter det, der kun findes der.

### Status pr. agent

#### 1. Byg og hæld

Ikke begyndt.

#### 2. Skud og ødelæg

Flyttet 29/12: 21, 1a, 10, 1b, 05, 2d (før: 07, 17, 24, 2e). Ikke tegnet: skud i
flugten, det prikkede reb og sprøjt; det, der sætter sig i jorden, tegnes.

| Fil | Indhold |
|---|---|
| `lib/shot.s`, `shot.inc` | 6 skudposter, fri post, retning, fald, grænser, tegning i jorden |
| `lib/strike.s` | linjer og spidsen, der sætter sig |
| `lib/bomb.s` | granaten (1a, 21) |
| `lib/throws.s` | kastebevægelsen med tilløb (10, 1b) |
| `lib/aim.s` | sigte, museklik, lige skud (05, 2d) |
| `lib/rope.s` | rebene (2d) |

- **Plads:** `KERN` er sænket til `$5400`, og overlayets 3. del ligger på
  `$7800`, `$1000` byte. Programmet har ca. 640 byte til stak og ny resident kode.
- **Otte baner har stadig ikke plads til alt** (19, 32, 46, 70, 89, 96, 109,
  119). `ovl.py` udelader dér roper (bane 19: archer) og skriver det; evnen
  melder "ikke flyttet". Det meste går til `common/objects.s` (2,7 KB): deles den
  efter objektart, bliver der plads på flere.
- **REU:** `$59000` skudbilleder, `$5A600` pc'ens `$38206` (vinkeltabellen, også
  til viften), `$5A800` rebenes punkter. `$53100`–`$5385A` er stangspringets.
- **Superlem og ballon (luft):** `free_shot`, `drop_shot`, `special_shot`,
  `shots` i `lib/shot.s`; `fly_straight` i `lib/aim.s`. `aim_lock` (lib/aim) skal
  `touch_object` ved klik se på.
- Hældte dråber og skud i samme trin kan komme i en anden rækkefølge end på
  pc'en (rækkefølgen i `.ovl.tick`); det er ikke set.
- **Ingen `jmp (vektor)` i overlayfiler:** ligger vektoren på `$xxFF`, læser
  6502'eren højbyten forkert (bane 102 resattede, da overlayet voksede 4 byte).
  Ret i stedet operanden: `.byte 0x4c` og så `vektor: .word ...`.
- **Prøver:** `stammer.sh` med `PARITET_MUS=1 CYCLES_PER_PASS=1500000`: 98/110.
  Uden mus 82/110, for dér har pc'en en mus og C64-prøven ingen, så sigte-evnerne
  (05, 2d) er et billede forskudt. Tilbage med mus: de 8 baner ovenfor, 14, 95
  og 108 (springeren lander forskelligt, objekterne afviger) og 69 (kun jorden).

#### 3. Fart, vægge og vand

Ikke begyndt.

#### 4. Luft og objekter

**Flyttet 28/12, objekter:** gynger (art 14, `common/swing.s`), kontakten (art 10,
`obj-kontakt.s`), kanoner med musen (art 0, 1, 3, 4, `cannon.s`) og objekternes
ændring af jorden (`redraw.s`). Alle 110 stammebaner stemmer i 2500 trin.

- `objects.s` har kun det fælles; arterne 2/5, 7, 9, 10, 11 og 12 ligger i hver sin
  `obj-*.s` med `kun:`, så en bane kun får sine egne.
- **Hælderen:** ingen af de 120 baner har en link af art 13, så pc'ens `run_pourer`
  kører aldrig. "Hælderen" på bane 115 er en kontakt (link-art 10).
- Kernen har `hook_pre` (før lemmingerne), `hook_draw` (efter stemplerne),
  `hook_catch` (i faldet og i `glide_on`) og billedudsnittet `kview_x/y`. Det sidste
  sættes til banens start; spillet skal sætte det, før animeret jord passer under
  scrolling.
- REU: `$7B200` gyngernes tabeller, `$7B600`-`$7CFFF` jordens animation
  (`image.rs`). Banebilleder og pakke skal laves forfra.
- **Mangler:** viftens vind på gyngerne (`swing_wide` i `swing.s` melder F1, når
  viften blæser). `paritet.c` sender ikke billedudsnittet til C64'en, så `--mus` og
  `mus`-linjer kan afvige i jorden, når pc'en scroller. Ved et krater i stål
  tegner pc'en også ventende celler uden for billedet; det gør C64'en ikke.

Flyttet: 04, 25, 2b, 28, 32, 31, 0e, og vinden i surferen (26) og twisteren
(2e). `lib/wind.s` (kraften i et punkt og `wind_push`), `lib/drift.s` (maal,
`height`, `drift`), `lib/move.s`; tabellerne paa REU `$53900`-`$53CB5`.
`KERN` er `$5800` (tabellen under "RAM"), for bane 96 loeb over. Programmet har
derefter ca. 1650 byte til stak og ny resident kode (`__heap_start` `$517E`).
Efter `plads.py` mangler der stadig plads paa fire baner, naar skud og reb
kommer: 96 (-1949), 70 (-443), 89 (-377) og 20 (-118). Bane 96 kraever baade et
delt `common/objects.s` og eventuelt mere (`KERN` `$5400`).

Paa stammebaner med `--mus` stemmer alle syv; surferen med et script, der
graver figurer i vandet. `stammer.sh` har 04, 2b, 28, 32, 31, 0e, men ikke 25:
uden mus staar pc'ens mus paa `scroll + 16` og C64'ens paa (0, 0), saa
superlemmen flyver forskellige steder hen (9 baner; med mus stemmer de).
Retningen er at skrive `scroll + 16` i `mouse.bin` i `c64-paritet.rs`, naar der
ingen mus er.

Mangler: pile og skud prikker ikke hul paa ballonen; superlemmen taeller ikke de
andres skud blandt de seks pladser; skaerm, ballon og roeg tegnes ikke; spillet
saetter stadig ikke `kmouse_*` og har ingen vifteknap. Gynger, kontakter og
kanoner: ikke i denne omgang.

**Flyttet 28/12, byggere:** 22, 1f, 03, 2f, 30, 27. `lib/pour.s` bruger REU `$5B000`-`$5BA00`. Hælderen (link-art 13) og tegning af faldende dråber mangler.

**Flyttet 28/12, fart og vægge:** 02, 20, 09, 2a, 29, 2c. `lib/run.s`, `lib/air.s`, `lib/column.s`, `lib/slide.s`; stangspringets punktbaner på REU `$53100`-`$5385A`, `xrec` byte 13-14. Stangen tegnes ikke.

**Flyttet 28/12, ødelæggere:** 07, 17, 24, 2e. `common/crater.s` deles med lunten. Twisterens vind venter på `lib/wind.s`; stråle, flamme og eksplosion tegnes ikke; laser, flamme og twister er langsomme ved 1 MHz.

**Flyttet 28/12, vand og resten:** 0c, 0b, 26, 23, 1e, 0d, 19, 06. `lib/water.s`, `lib/ride.s`; attractorens hørerum på REU `$53F00`. Surferens vind venter på `lib/wind.s`.

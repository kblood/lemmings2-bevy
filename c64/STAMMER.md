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

Alt i `common/` kommer med i alle stammers overlay (`ovl.sh`). Kontakten, lunten
og isen kalder overlayet gennem krogene `hook_object`, `hook_explode` og
`hook_ice`, som `.ovl.init` sætter.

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
3. **Kanoner, der flyttes med musen** (art 0, 1, 3, 4: `touch_object`), viften og
   alt andet, der følger musen. Paritetsprøven giver ingen museinput.
4. **Objektanimationens ændring af jorden** (`redraw`, kun i billedudsnittet).
5. **Spillet selv:** objekterne står stille på skærmen, `HIDDEN` skjuler ikke
   figuren, og menuen vælger kun Classic. `./build.sh script` åbner alle baner til
   `test/play.py`. Ingen af stammernes evner eller fælder er set i selve spillet.

## Opbygning

| Hvor | Hvad |
|---|---|
| `asm/tribe.s`, `asm/tribe.inc` | banestart, tabeller, kontakt, stammernes trin, hjælpere |
| `asm/walk.s`, `terrain.s`, `core.s` | gang/fald m.m., jord og stempler, Classics trin |
| `skills/XX-navn.s` | én evne (XX = tilstandsnummeret i hex) |
| `lib/navn.s` | kode, flere evner deler |
| `common/navn.s` | kode, der kommer med i alle stammers overlay |
| `asm/flight.s` | flugt: fælles for alle stammer, ligger i kernen |
| `tribes/<stamme>/parts` | evnerne i stammens baner, fra spildata |
| `tribes/<stamme>/*.s` | kode, kun den stamme har |
| `ovl/head.s`, `tail.s`, `ovl.sh`, `ovl.py` | bygger overlays |
| `link.ld`, `swap.S` | hukommelsesplanen og skiftet mellem kerne og menuer |

`ovl.sh` bygger ét overlay pr. stamme af filerne i `parts`, der findes. Alt
linkes i én omgang med kernen, så overlayet kalder kernens rutiner direkte.
`ovl.py` tager koden ud af `.elf`-filen og lægger den i hver banes REU-billede
på `$3C000` (16 KB). Ved banestart henter `tribe_init` den ind, i op til tre
dele (se "RAM").

Et overlay hører til netop den `.prg`, det blev bygget med (et id tjekkes, F0
ellers). **Efter `sh build.sh` skal pakken laves igen med `pack.py`.**

Classic (stamme 0) har sit eget trinforløb i `core.s`. Stammerne bruger
`tribe_ticks`. Rør ikke Classics forløb.

## Sådan flytter man en evne

1. Find tilstanden i `states_a.rs`/`states_b.rs` (trinnet) og i `enter.rs`
   `start_state` (indgangen). Læs også, hvilke andre tilstande den går til.
2. Lav `skills/XX-navn.s`. Navnet skal være det, `parts` bruger.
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

4. Kør `python3 c64/test/paritet.py circus:4 --skills 1d`.

Gode forbilleder: `skills/1d-stomper.s` (kortest), `08-scooper.s` (masker og
pc-tabeller), `0f-clubbasher.s` og `1c-fencer.s` (`lib/digstep.s`).

Regler:

- **Ingen `.bss`** i overlayfiler. Variable lægges i `.data` (kopieres ind ved
  banestart og er derfor nulstillet for hver bane). Data pr. lemming skal ligge
  i `xrec` (v26–v2e, hot_x, hot_y, stat), for rutinen deles af alle lemminger.
- Fælles kode: `/* needs: lib/navn */` i filen.
- Banestart: `.section ".ovl.init"` + `.word rutine`. Kode hvert trin efter
  lemmingerne, før stemplerne: `.ovl.tick`.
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
| `cell_fetch`, `liquid` | cellen og væsken i `t_x/t_y` |

Se kommentaren ved hver rutine for, hvad den ødelægger. Kræver en evne noget
nyt i kernen (nye stempler, der *bygger*, skud, objekter), så lav det i `asm/`
som en særskilt commit, ikke i et overlay. `queue_stamp` kan i dag kun slette.

## Paritet

```sh
export L2_DATA=... VICE_ROMS=...
python3 c64/test/paritet.py circus:4                    # banens evner på skift
python3 c64/test/paritet.py circus:4 --skills 08,0f     # kun disse
python3 c64/test/paritet.py 34 35 36 --passes 2000      # flere baner på én gang
python3 c64/test/paritet.py circus:4 --script fil       # linjer: trin evne [lemming]
```

Melder det første trin, der afviger, felterne for de lemminger, det gælder,
de seneste tildelinger og hvad C64'en mangler (`core_missing`). Efter sidste
trin sammenlignes den faste jord og de linkede objektposter også (hashen ser
ingen af dem). Filer:
`c64/build/paritet/bane<N>/`. Sæt `CYCLES_PER_PASS` op, hvis programmet ikke
når igennem. Kør ikke to `paritet.py` samtidig i samme worktree (fælles
byggemappe); giv den i stedet flere baner.

Før commit: `sh c64/build.sh test`, `c64/test/m3.sh all`, `c64/test/plan.sh`.
I et nyt worktree mangler den ignorerede mappe `c64/build` (spildata; må aldrig
i git). `plan.sh` skriver `reu0-9` om uden grafik: kør `c64-gfx` og `build.sh`
bagefter.

## RAM

Planen gælder under spillet. `link.ld` har en region til hvert område, så bygget
fejler, når et område løber fuldt eller rammer et andet (lld og `ASSERT`;
overlayenes assertions skrives af `ovl.sh`).

| Område | Under spillet | Uden for spillet |
|---|---|---|
| `$033C`–`$03FB` | kernens celletabel | |
| `$0400`–`$07FF` | lemmingbilledernes tabel, kernens rækketabeller | KERNAL-skærm (kun fejlbeskeder ved start) |
| `$0801`–`$5BFF` | program, data, bss og stak (ned fra `KERN` = `$5C00`) | samme |
| `$5C00`–`$7FFF` | **kernen** (`core`, `walk`, `terrain`, `tribe`, `flight`, `bob`) | **menuerne** (`front.c`, `$5C00`–`$87FF`) |
| `$8000`–`$87FF` | overlay, del 3: 2048 byte (`.ovl3.*`) | menuerne |
| `$8800`–`$887F` | sigtekorn | hånden |
| `$8880`–`$8BFF` | fremgangen, kernens blokeringstabeller | samme (fremgangen overlever spillet) |
| `$8C00`–`$8FFF` | skærm A | skærm A |
| `$9000`–`$9FFF` | overlay, del 1: 4096 byte | banekopien i VICE (`$9E00`), før overlayet hentes |
| `$A000`–`$BF3F` | bitmap A | bitmap A |
| `$C000`–`$C47F` | skærm B, sigtekorn | skærm B, hånden |
| `$C480`–`$CFFF` | overlay, del 2: 2944 byte (`.ovl2.*`) | kortets buffere (`$C500`–`$C7FF`) |
| `$D000`–`$DFFF` | RAM under I/O: `bob.s`' tabeller, musikkens ring | samme |
| `$E000`–`$FF3F` | bitmap B | bitmap B |

Hver stamme har **9088 byte** (heraf 2 byte fyld). Fylde nu: 4294–4613 byte, heraf ca. 3200 fælles.
Del 1 (4096) fyldes automatisk; del 2 har ca. 1490 byte fri og del 3 ca. 310
(`.ovl2.*`, `.ovl3.*`). Del kode i `lib/`, og læg tabeller i REU'en
(`prog_fetch`).

**Pladsen rækker ikke til de største stammer, som den er delt nu.** Der er ca.
4500 byte tilbage pr. stamme, og outdoor mangler 24 evner, beach 21; med ca.
200 byte pr. evne er det 4,2–4,8 KB plus delte biblioteker (skud, løb, vand).
En bane har højst otte evner, så den oplagte løsning er et overlay pr. bane i
stedet for pr. stamme (`ovl.sh`, `ovl.py`; prg'en og kernen er uændrede). Det bør
laves, før den første gruppe nærmer sig grænsen.

Fri plads (målt 28/12, `llvm-readelf -S build/l2c64.prg.elf`):

| | byte | til |
|---|---|---|
| program, bss og stak | ca. 3100, heraf stakken | ny resident kode og data |
| kernens område | ca. 500 | det, alle stammer bruger hvert trin |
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

Stammens fulde liste står i `tribes/<stamme>/parts`
(`cargo run -p l2-sim --example c64-survey` regner den ud igen).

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

En agent pr. stamme giver dobbeltarbejde, for næsten alle evner bruges af flere
stammer. Del efter evnefamilie. Hver gruppe ejer sine `skills/`-filer og sine
egne nye filer i `lib/` og `common/`, og ingen anden gruppe retter i dem.

| Gruppe | Evner | Egne fælles filer | Kræver |
|---|---|---|---|
| A. Byggere | 22 platformer, 1f stacker, 03 filler, 2f sandpourer, 30 gluepourer, 27 planter | `lib/pour.s`, `common/pourer.s` (link-art 13) | stempler, der tegner: **ejer `asm/terrain.s`** |
| B. Ødelæggere | 07 bomber, 17 laser, 24 flamethrower, 2e twister | `common/crater.s`, `lib/beam.s` | kun det, der findes |
| C. Skud og reb | 1a bazooker, 21 mortar, 05 archer, 1b spearer, 10 thrower, 2d roper | `lib/shot.s`, `lib/rope.s` | museinput i paritetsprøven; løbet fra D til 10/1b |
| D. Fart og vægge | 02 runner, 20 polevaulter, 09 hopper, 2a rockclimber, 29 slider, 2c shimmier | `lib/run.s` (`follow_ground`) | det, der findes |
| E. Luft | 04 ballooner, 28 parachute, 31 icaruswings, 32 hangglider, 0e carpet, 2b jetpack, 25 superlem | `lib/wind.s` | viften og musen (samme input som C) |
| F. Vand og resten | 0c swimmer, 0b kayaker, 26 surfer, 23 diver, 1e skier, 0d roller, 19 magnoboots, 06 attractor | `lib/water.s`, `lib/ride.s` | **Alle flyttet.** Surferen mangler viftens skub (`lib/wind.s`). 19 og 06 ligger i `.ovl2` (polar, space, sports: 12 byte fri dér). Kernen har fået `hook_music`, afvisningen af nye tilstande under magnoboots' vending og global `contact`/`enter_lo`/`enter_hi`; banebilledet har attractorens hørerum på REU `0x53f00` (**lav banebillederne forfra**) |
| G. Objekter (ingen evner) | gynger (art 14), kontakter (10), flytbare kanoner | `common/swing.s`, `common/objects.s` | ejer `common/objects.s` |

Filer, som flere får brug for, og hvem der retter dem:

| Fil | Regel |
|---|---|
| `asm/*.s`, `asm/*.inc` | én ændring ad gangen, i sin egen commit, som de andre henter med det samme. `terrain.s` ejes af A, `flight.s` ændres kun efter aftale |
| `test/paritet.py`, `examples/c64-paritet.rs` | museinput laves **først** og af én (C), derefter bruger E det |
| `ovl.sh`, `ovl.py`, `link.ld` | pladsløsningen ovenfor, af én, før grupperne starter |
| `tribes/<stamme>/parts` | skal ikke rettes; filnavnet `skills/XX-navn` står der allerede |
| `STAMMER.md` | hver gruppe retter kun sin egen række |

Rækkefølge: først overlay pr. bane og museinput (én agent), derefter A, B, D, F
og G samtidig, så C og E. Til sidst en agent pr. et par stammer, der spiller
stammens ti baner igennem med `paritet.py` og retter det, der kun findes der.

Hver agent i sit eget worktree (fælles byggemappe `c64/build`), og kun én
`paritet.py` eller `build.sh` ad gangen i det.

# Stammerne på C64: sådan flytter man en evne

Referencen er altid pc-reglerne i `crates/l2-sim`. Målet er samme tilstand
trin for trin, og samme faste jord.

## Status

- Alle evner er flyttet, og alle tolv stammer kan vælges i menuen.
- Kernen spiller alle banemål (22×84 til 82×24, 1–4 indgange).
- Classic: `sh c64/build.sh test` 10/10 vundet, `test/m3.sh all` 8/8,
  `test/plan.sh` 10/10, `test/blandet.sh` 10/10 (3000 trin, samme figurer og
  jord; det faste animationsord på bane 7 er rettet, se "Objekterne på
  skærmen", men kun bane 1, 6 og 7 er kørt om siden).
- `test/stammer.sh` (110 baner, 800 trin, alle evner på skift): 110/110 både
  uden og med `PARITET_MUS=1`.

## Mangler i spillet

- Effekterne tegnes (se "Effekter"), men ikke alle er set på skærmen, og
  intet er prøvet på rigtig maskine.
- Vifteknappen har ikke viftens egen markør som på pc.
- Pc'ens klik i panelet (lyd 5) høres ikke.
- Ved 1 MHz sakker tunge baner bagud (se "Hastighed").
- Uden Command Interface (VICE) har menuen kun Classic-banerne og den valgte.
- Ikke prøvet på rigtig maskine efter dette.

## Effekter

Alt det, der tegnes ved siden af figurerne og jorden, ligger i `fx.c`: skud
(spyd, pil, bold, bombe, snurretop, rebets krog), eksplosioner og Classic-stumper,
lunten, flamme, stråle, reb, stang, skiens kurve, ballon og dens knald,
faldskærm, raketrygsækkens røg, kølle, plask og dråber (lim, sand, sne m.m.).

**Sådan virker det.** `view_render` kalder `fx_draw` (i `swap.S`) efter jorden og
før figurerne, og kun hvis der kan være noget at tegne (`fx_fresh | fx_count |
fx_live | fx_want`). `fx.c` er oversat uden LTO og ligger i `.fxov`, der deler
adresser med kernen: stykket ender ved `$7800`, hvor kernens plads ender. Det består af
tre dele, og hvert billede henter kun det, der mangler:

| del | hvor | hentes |
|---|---|---|
| det, der ligger efter kernens slutning: variablerne og en del af koden | bliver i RAM hele banen | ved banestart (`swap_kernel`) |
| resten af den almindelige kode | oven i kernens sidste del | hvert billede med effekter, og kernen tilbage bagefter (2374 byte hver vej) |
| funktioner mærket `RARE` (skud, reb, dråber, stumper, kurver, `tool()`) | før den, også i kernen | kun når `more()` er kaldt i billedet (2506 byte hver vej) |

Derfor gælder:

- `fx.c` må intet kalde i kernen (`link.ld` fejler). `bob_put` ligger i programmet.
- Variabler huskes fra billede til billede (`fx_fresh` nulstiller dem ved banestart), undtagen
  `fx_buf`. Kernen må ikke nå dem: `link.ld` fejler, hvis den vokser forbi `__fx_vars` (`$7649`).
- Kald `more()`, før en `RARE` funktion bruges.
- Alt, der skriver i bitmappen uden om `bob_put`, `dot` og `paint`, skal mærke tegnrækken
  (`TOUCH`), ellers bliver det stående i næste billede.
- Figurerne tegnes oven på effekterne.

**Data.** `common/c64fx.rs` (kaldt fra `c64-gfx`) lægger billeder og tabeller på
`$76800`-`$7A3FF` i hvert banebillede (figurbillederne slutter derfor ved
`$76800`). Kun de billeder, banens evner kræver, kommer med; højst 168 felter a
64 byte pr. bane i dag. Stumperne ligger på `$77C00` i Classic.

**Tre slags effekter, og hvordan man tilføjer en ny:**

1. *Udledt af en figurs tilstand* (det normale). Tilføj en `case` i `tool()`
   i `fx.c` (tilstand `l[6]`, billede `l[8]`, retning `way`; `record(i)` henter
   figurens xrec til `xr`), sæt `gx`, `gy` og kald `draw(NR, billede, dx, dy)`
   eller `dot(x, y)`. Sæt også tilstandens bit i `bob_special` i `asm/bob.s`
   (byte `tilstand >> 3`, bit `tilstand & 7`), ellers bliver `fx.c` ikke hentet.
   `tool()` kører kun på stammebaner.
2. *Et nyt billede*. Tilføj animationens nummer i fællesbanken sidst i `IMAGES`
   i `common/c64fx.rs`, evnen i `wanted()`, og samme plads i `enum` i `fx.c`
   (der er plads til 16; 15 er brugt). Står det i `HOT`, får det egne
   skærmfarver i tomme celler. Kør `c64-gfx` og `build.sh` igen.
3. *En hændelse*, der ikke kan ses af tilstanden. Læg et nummer til `enum` i
   `fx.h`, sæt `t_x`, `t_y` og kald `fx_add` (A = nummeret; bruger A og X; højst
   4 mellem to billeder) fra overlayet, og tag imod det i `events()`. Skal det
   vare flere billeder, så brug `start()`, og giv levetiden i `events()`.

Et skud eller en kilde, der lever videre, sætter `fx_live`.

**Pris:** intet at tegne koster kun testene i `view.c`; ellers bytter `fx_draw` 4,7 KB kode
(9,8 KB med `more()`), 1 cyklus pr. byte, og et felt (24x21) koster ét `bob_put`. Målt i "Hastighed".

En ny effekt udledt af en tilstand koster skønsmæssigt 40-150 byte i REU-vinduet og
intet fast.

**Ikke set på skærmen:** rebet (punkterne kom aldrig i REU'en i de scriptede
afprøvninger; pariteten for rebkasteren holder), faldskærm, røg, kølle,
ballonens knald, snurretop og morter.

## Prøvet gennem styringen (VICE, 29/12)

Skjult VICE med rigtige tastetryk og musebevægelser (xdotool i Xvfb); fjernmonitoren
kun til aflæsning, hvor intet andet er nævnt.

- Alle 120 baner er åbnet gennem menuerne og spillet et stykke: rigtig evneliste,
  60 lemminger, ingen manglende overlay, stammens egen melodi, intet nedbrud.
- Alle 51 evner er givet ved klik, på nær svømmeren og surferen (0x0b, 0x26), som
  en gående figur på land ikke kan få.
- Medalje, næste bane, GEM, HENT, genstart, talisman og slutmelodi: antallet af
  reddede blev skrevet ind med monitoren, resten er klik. Ingen bane er vundet
  ved at spille den.
- Taster læses i afbrydelsen (irq.s). Før gik de fleste korte tryk tabt ved 1 MHz.

Kendt fra prøven:

- Efter laser, flammekaster, twister o.l. kan en omgang i hovedløkken tage 4-5 s
  ved 1 MHz. Tryk virker først, når omgangen er færdig, men gælder det sted og den
  figur, der blev set, og hvert tryk tæller ([LAGRING.md](LAGRING.md), "Styring").
- "g" ligner "s" eller "o" i forhåndsvisningen og på resultatsiden ("Disser",
  "Lemminos"); ikke sammenlignet med pc.
- Stammekortet er omkring 5 s om at blive tegnet ved 1 MHz.

## Det fælles grundlag

| Del | Hvor | pc |
|---|---|---|
| Flugt: `set_velocity`, `fly_on`, stød, landing, tilstand 0x41 | `asm/flight.s` (kernen) | `motion.rs`, `surface.rs`, `step.rs` |
| Fælder og objekter: link-art 2, 5, 6, 7, 8, 9, 11, 12, deres tilstande, `run_objects` og animationens billedtællere | `common/objects.s` | `contact.rs`, `objects.rs` |
| Eksplosionens krater og tryk | `common/crater.s` | `step.rs`, `projectile.rs` |
| Is (og skater) | `common/ice.s`, `skills/0a-skater.s` | `surface.rs` `slide` |
| Valget af figur under markøren | `pick.c` (tabellerne `$b104` og `$37dcc`) | `game.rs` `click`, `assign` |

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
5. **Spillet selv:** `./build.sh script` åbner alle baner til `test/play.py`.
   Ingen af stammernes evner er afprøvet i selve spillet.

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
| `lib/seg.s` | kodestykker fra REU'en under spillet ("Kodestykker") |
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
   `c64/test/stammer.sh`.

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

## Panelet og valget af figur

- **Tilstand** (`panel_mode`, `view.h`): normal, pause, atombombe, vifte eller fart, og kun én
  ad gangen, som pc'ens `Mode`. Alt går gennem `view_press`. Et klik på banen eller
  en ny evne slår den fra. En tom eller opbrugt plads kan ikke vælges.
- **Rammen** er hardwaresprite 2 (stregerne) og 3 (hele rammen) i dobbelt størrelse.
  Billederne ligger i `$BF40`–`$BFBF` og `$FF40`–`$FFBF` (pegerne `$FD`, `$FE` i begge
  banke). Den høje bit af x lægges i `$D010` gennem `spr_x8` (`irq.s`).
- **Fart** er tre trin pr. omgang (`turn` i `main.c`), og uret følger med. Er maskinen
  bagud, tages der to omgange pr. billede; billeder springes over, trin gør ikke.
  `ticks_left` siger, hvor mange trin omgangen har tilbage: som på pc prøves
  stangspringerens stang kun mod jorden i omgangens sidste trin.
- **Valget** (`pick.c`): pc'ens felt (x-5 til x+4, y-11 til y), rangtabellen `$37dcc`, +1
  med en blivende evne, og den sidste i listen vinder. Skjulte er ikke med. Figuren får
  evnen med det samme, mellem to trin (`core_give_now`). `ent_ok` er pc'ens `ok`: når
  tabellen siger nej, afgør den gamle værdi, om der prøves en figur mere.
- **Byttede farver**: har figuren en blivende evne, bytter `dye` (`asm/bob.s`) koderne 01 og 10,
  når billedet regnes om til en liste; de byttede lister ligger for sig i REU'en på `0x800000`.
- **Banens start** (`$30090`): kameraets celle, regnet ud af pc'ens `start_scroll`.
- **Melodien** begynder i trin 45 (pc'ens `$2c` talt fra 0); resultatet og forhåndsvisningen derfra
  er stille.

Prøven af valget kører `pick.c` selv i VICE med tilfældige klik i flokken og
sammenligner alle figurer med pc'en efter hvert trin:

```sh
python3 c64/test/klik.py 9 41 51 --trin 1200 --froe 3
```

200 trin før slut udløses atombomben. Ind imellem spilles der i hurtig fart, så også de tre trin pr. omgang prøves (udlukning, ur og
alle figurer). Baner, hvor musen også rammer objekter (art 0, 1, 3, 4, 10, 14), egner sig ikke. Kendte
afvigelser (29/12), som ikke er valget: en Classic-lemming, der sprænger i luften eller i vand,
kan på pc rammes i ét trin mere (bane 8), eller, når den falder i vand, slet ikke (bane 9), og en limhælder får en kilde, hvor pc'ens fire er optaget
(set én gang på bane 12, efter hundredvis af klik).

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

Atombomben udløses med `trin nuke` (pc'en får et rigtigt dobbeltklik på
panelet; tildelingerne i resten af filen, eller banens evner på skift, løber
videre). Kernen har den i `core_state[CORE_NUKE]` (`core.h`, `nuke_one` i `core.s`):
0, eller 1 + næste lemming, der skal have lunte. Spillet sætter den til 1 mellem to
trin; så lukkes ingen flere ud, og banen slutter, når ingen er tilbage.

Meld de evner, du har flyttet, i `SKILLS`. Melder det første trin, der afviger,
felterne for de lemminger, det gælder, de seneste tildelinger og hvad C64'en
mangler (`core_missing`). Efter sidste trin sammenlignes den faste jord og de
linkede objektposter også (hashen ser ingen af dem), og viftens styrke trin for
trin. Filer: `c64/build/paritet/bane<N>/`. Sæt `CYCLES_PER_PASS` op, hvis
programmet ikke når igennem. Kør ikke to `paritet.py`, `build.sh` eller `ovl.sh`
samtidig i samme worktree (fælles byggemappe); giv den i stedet flere baner.

Før commit: `sh c64/build.sh test`, `c64/test/m3.sh all`, `c64/test/plan.sh`,
`c64/test/blandet.sh`, `c64/test/stammer.sh`.

Eller det hele på én gang, side om side i hver sit træ, med én dom og slutkode:

```sh
c64/test/alt.sh                                  # --kun byg,test,m3,plan,blandet,stammer --baner 1-3,11-14
```

Med rigtig mus og rigtige taster (VICE uden vindue; monitoren læser kun):

```sh
cargo run --release -p l2-sim --example spil-loes -- c64/build/spil 60 21 22   # find løsninger (sekunder, baner)
python3 c64/test/loesninger.py 21 22             # samme løsninger, trin for trin mod kernen
python3 c64/test/spil.py --jobs 4 21 22          # gennem menuerne, klik, resultat, medalje, gemt fil
python3 c64/test/lang.py --runder 30 --jobs 2    # på må og få: baneskift, genstart, gem og hent
python3 c64/test/afvist.py                       # et klik, kernen afviser, koster ingen evne
python3 c64/test/styring.py 11                   # sigte, taster, kant og pause, målt ved 1 MHz
```

En evne, der sender figuren i luften, skal kalde `keep_ptr` (`tribe.s`) ved indgangen: den
gemmer pc'ens jordpeger i `xrec` 13/14, og en klatrer, der kom fra luften, bruger den, når
han falder ned igen (bane 31 og 106 faldt ellers gennem jorden).

Et nyt worktree mangler den ignorerede mappe `c64/build` (spildata; må aldrig i
git). Kopiér den fra hovedudtjekningen (uden at skrive i den), og lav så
banebillederne forfra: `cargo run --release -p l2-sim --example c64-reu -- 120`
og `cargo run --release -p l2-sim --example c64-gfx`. `plan.sh` skriver `reu0-9`
om uden grafik: kør `c64-gfx` og `build.sh` bagefter.

## Objekterne på skærmen

`asm/anim.s` tegner udgange, klapper, fælder, vand, ild, gyngeled,
kanonløb og katapulter. `view.c` kalder den (`call_view`, krogen `hook_view`),
når udsnittet er hentet ind i den skjulte skærm og før figurerne. Koden ligger i programmet;
overlayene, også Classics, har kun kaldene ved banestart og i hvert trin (`common/anim.s`).
Mangler overlayet på en Classic-bane, står objekterne bare stille.

`c64-gfx` (`examples/common/anim.rs`) regner alt ud på forhånd og lægger det
øverst i lemmingbillederne på REU (hoved på `0x30c00`, højst ca. 15 KB):

- **Celler** (næsten alt): hvert billede er 16 byte bitmap og 2 byte skærm-RAM
  pr. celle på 16×8 punkter. Farve-RAM vælges én gang pr. tegn ud fra alle
  billeder og står også i banebilledet, så den aldrig skal skrives igen. Faste
  sprites bliver liggende oven på.
- **Sprites, der animeres på stedet** (teleporter, kontakt): tegnet ind i banen
  pr. billede, som celler.
- **Sprites, der flytter sig** (gyngeled, kanoner, katapulter): tegnes med
  `bob_put` i lemmingernes tre farver (ikke pc'ens).

Ved banestart samler `strips()` i `start.c` cellerne i vandrette **striber** på op til 13 celler
med samme art og samme antal billeder (REU `0x540000`), så en stribe er to overførsler pr. billede
i stedet for ni pr. celle. Står en del på banens eget billede, gør den intet; ellers mærker den
sin række, så den hentes igen, når delen vender tilbage. Banestarten bliver op til 1,3 sekund
længere af det ved 1 MHz (bane 108; bane 13: 0,4).

Billedet står i objektposten (REU `$40000`) eller, for dele, der løber af sig
selv uden at være linket, som trin modulo antallet af billeder. Pc'en animerer
én gang før første trin, så tællerne begynder på 1. Klappen åbner fra trin 30.
I Classic tæller overlayet selv de linkede, løbende deles billedord (listen på
`0x30e00`, `image.rs`); det var det faste ord på bane 6 og 7.

Prisen pr. billede står under "Hastighed".

Ikke med: lunteflammen over en ventende kanon (pc'ens bob `$14`). Vender en
stillestående del tilbage til billede 0 oven på gravet jord, viser C64'en det
gravede, hvor pc'en har tegnet feltet.

## RAM

Planen gælder under spillet. `link.ld` har en region til hvert område, så bygget
fejler, når et område løber fuldt eller rammer et andet (lld og `ASSERT`;
overlayenes assertions skrives af `ovl.py`).

| Område | Under spillet | Uden for spillet |
|---|---|---|
| `$033C`–`$03FB` | kernens celletabel | |
| `$0400`–`$07FF` | kernens rækketabeller og rutinerne pr. tilstand | kortets buffere (`$0400`–`$067F`), udpakkerens side (`$0700`) |
| `$0801`–`$4FFF` | program, data, bss og stak (ned fra `$4F00`); `$4F00`–`$4FFF` er koden, der tegner figurer (`bob_run`) | samme |
| `$5000`–`$77FF` | **kernen** (`core`, `walk`, `terrain`, `tribe`, `flight`, figurløkken i `bob`), og fra dens slutning effekternes variable og en del af deres kode; resten af `fx.c`, mens den tegner | **menuerne** (`front.c`, `menu.c`, `$5000`–`$87FF`) |
| `$7800`–`$87FF` | overlay, del 3: 4096 byte | menuerne |
| `$8800`–`$887F` | sigtekorn | hånden |
| `$8880`–`$8BFF` | fremgangen, kernens blokeringstabeller | samme (fremgangen overlever spillet) |
| `$8C00`–`$8FFF` | skærm A | skærm A |
| `$9000`–`$9FFF` | overlay, del 1: 4096 byte | indlæseren, del 1 |
| `$A000`–`$BF3F` | bitmap A; ved banestart **startstykket** (`$A000`–`$B8FF`) | bitmap A; startstykket ved programstart |
| `$C000`–`$C47F` | skærm B, sigtekorn | skærm B, hånden |
| `$C480`–`$CFFF` | overlay, del 2: 2944 byte | indlæseren, del 2 (med `uci.c`) |
| `$BF40`–`$BFFF` | `bob.s`' liste, billede og rækkemærker (`.bss.bobuf`) | |
| `$D000`–`$DFFF` | RAM under I/O: musikkens ring (1 KB) | samme |
| `$E000`–`$FF3F` | bitmap B | bitmap B |
| `$FF40`–`$FFF9` | `anim.s`' variable, mens der tegnes (`.bss.highbuf`; læses med `$01` = `$35`) | |

Hver bane har ca. **11100 byte** til sit overlay; resten deles (se "Kodestykker").

**Plads tilbage** (29/12; `llvm-size -A build/l2c64.prg.elf` viser den aktuelle brug):

| Område | Sektion | Brugt | Fri |
|---|---|---|---|
| program, `$0801`–`$4EFF` | `.text`–`.noinit` | 15363 | **2812**, heraf 256 til stak |
| kernen, `$5000`–`$7649` | `.kern` | 8569 | **1233**, til den når effekternes variable |
| effekterne, `$5D9E`–`$77FF` | `.fxov`, `.fxvars` | 6060 + 694 | 3486 |
| menuerne, `$5000`–`$87FF` | `.frontov` | 10306 | 4030 |
| startstykket, `$A000`–`$B8FF` | `.startov` | 4871 | 1529 |
| indlæseren, del 1 og 2 | `.loadov`, `.highov` | 3346 + 2784 | 750 + 160 |
| `$033C`, `$0400` | `.tape`, `.screen0` | 168 + 1017 | 24 + 7 |
| `$8880`–`$8BFF` | `.gap` | 886 | 10 |
| `$D000`–`$DFFF` (kun data, `$01` = `$34`) | `.underio` | 1024 | 2944 (de sidste 128 er rammens sprites) |
| `$BFC0`–`$BFFF`, `$FF40`–`$FFF9` (det sidste læses med `$01` = `$34`/`$35`) | `.afterA`, `.afterB` | 64 + 186 | 0 (`$BF40` er rammens sprites) |

Før (samme dag) var der 535 fri i programmet med stak og ca. 80 i kernen.

**prg'en** er selv et loft: den ligger på `$0801`–`$CFFF`, og alle stykkerne er med i den,
ét sted hver (fri: ca. 1700 byte efter det sidste stykke og 2700 i hullet). Startstykket ligger i "hullet", hvor bss og stakken er
bagefter (`__hole` i `link.ld`), indlæserens 1. del også, når der er plads, og resten efter
kernen.

**Hvor hører ny kode til?** Det, der kører i et banetrin eller et billede, skal i kernen,
programmet eller overlayet. Alt andet skal ikke:

- **Kører kun ved program- eller banestart:** `start.c`, eller i kernens asm en sektion
  `.text.start.navn` / `.rodata.start.navn`. Stykket hentes ind i bitmap A af `start_in()`,
  mens skærmen er sort, og er væk, når første billede tegnes (`view_first`). Det må kalde
  kernen og programmet, men ingen må gemme en adresse herfra, og variablerne i `start.c` er
  friske hver gang. Kernen er inde i `start_core`, menuerne i `boot_first` og `boot_menu`.
- **Kører kun i menuerne:** `front.c` eller `menu.c`. Deres variable ligger i samme stykke;
  `swap_kernel()` gemmer det hele, så de er uændrede efter en bane. De kan ikke læses, mens
  kernen er inde: giv værdier med som argumenter, som `start_level` gør med `total`.
- **Filer og Command Interface:** `load.c` og `uci.c`. Kald `loader_in()` først, og kun uden
  for et banetrin. Indlæserens variable bliver i programmet, for bufferen er menuernes plads.
- **Kører sjældent under spillet:** gør som `fx.c`: et stykke, der hentes ind over kernen og
  lægger den tilbage (`fx_draw` i `swap.S`; hver vej koster 1 cyklus pr. byte). Et nyt stykke
  kræver en linje i `pieces` og i `saves` i `swap.S`, en sektion i `link.ld` og en plads i
  REU-bank `$5E` (kernen `$0000`, startstykket `$3000`, effekterne `$5000`, menuerne `$8000`,
  indlæseren `$C000` og `$D000`).
- **Én gang, før bss nulstilles** (REU-prøven, stykkerne gemmes): sektionen `BOOT` i `swap.S`.
- Stykkerne oversættes uden LTO (`build.sh`), ellers trækkes deres kode ind i programmet.
  Kaldte funktioner i `main.c`/`view.c` må ikke være `static`. `#include "start.h"`.

Stakken, målt med et fyldmønster i det rigtige spil (menuer, tre baner, effekter, gem og hent,
40 klik med evner på bane 1 og 96): den bløde stak (ned fra `__stack`) har brugt 119 byte, alle i
menuerne og indlæseren (de oversættes uden `-fnonreentrant`); hardwarestakken på `$0100` højst
112. `link.ld` kræver mindst 256 byte til den bløde.

Regler:

- **Kerne og menuer** ligger på samme adresser. Alle stykkerne gemmes i REU'en, før bss
  nulstilles; `main.c` kalder `swap_front()` og `swap_kernel()`, før den anden bruges. Intet i
  kernen må kaldes, mens menuerne ligger der (heller ikke `core_status`), og omvendt.
- **Indlæseren** (`load.c`, `uci.c`, `unpack.s`, `kio.s`) ligger dér, hvor banens overlay er
  under spillet; overlayet hentes først bagefter. Under hentning fra mappen låner den
  `$5800`–`$87FF` som buffer (gemt i REU `$5D0000` og lagt tilbage) og siden `$0700` til
  udpakningen. Introens afspiller bruger de samme områder: kald `loader_in()` efter den.
- Kernens kode skal stå i `.text.kern`; almindelig `.text` bliver i programmet.
- Vokser kernen forbi `$7800`, menuerne forbi `$8800`, eller mangler der plads i programmet:
  flyt `KERN` i `link.ld` (eller `OVL3` i `ovl.py` og `asm/tribe.inc`).
- `jmp (vektor)` må ikke have vektoren på `$xxFF` (6502'ens fejl): `.balign 2` i kernen, og i
  overlays et `jmp`, hvis adresse rettes (`common/redraw.s`), for deres data kan ligge hvor
  som helst. Det gav et nedbrud på bane 96, da områderne blev flyttet.
- `$01` er `$36` (BASIC væk): bitmap A kan både læses og køres.
- Efter en reset skal prg'en hentes igen; `RUN` alene virker ikke.
- Programmet linkes ikke længere med Rust-biblioteket (kun `memcpy`, `memcmp` og
  `strlen` blev brugt; llvm-mos' egne sparer ca. 1 KB). `build.sh` kræver derfor
  ikke docker.
- `python3 c64/test/gennem.py MAPPE [bane]` kører det rigtige spil skjult gennem menuer,
  banestart, resultat, gem, hent, næste bane og genstart, med skærmbilleder og stakmåling.

### Kodestykker fra REU'en

Alle evner er flyttet, og på 31 af de 110 baner kan banens kode ikke være i
RAM på en gang (bane 96 kræver ca. 15900 byte, og overlayet har ca. 10100).
`ovl.py` lader dér hele filer deles om et vindue i overlayet:

- Kun når banen ikke kan være der. Rækkefølgen står i `PAGE_FIRST` (kode, der
  sjældent kører) og `PAGE_LAST` (tages nødigst); højst 8 stykker på `$28000` +
  stykke · `$1000` i banens billede.
- Kald udefra går gennem en tre-linjers trampolin (`jsr seg_call`, stykke,
  adresse); `lib/seg.s` henter stykket med REU-DMA og kalder. A, X, Y og flagene
  går uændret begge veje. Det forrige stykke hentes kun tilbage, hvis kaldet kom,
  mens kode i vinduet var i gang.
- `.data` bliver altid i RAM. Kode, der skriver i sig selv, og tabeller, som
  andre filer læser, skal stå i `.data.navn`, ellers hentes de friske hver gang,
  eller de ligger der ikke. Kun absolutte adresser (ADDR16/LO/HI) omdirigeres;
  relative hop må ikke pege ind i en anden fil.
- `build/ovl/map` viser for hver bane, hvad der deles. `OVL_PAGE_ALL=1` tvinger
  så mange filer i vinduet, som der kan være (prisprøve).

Målt i VICE (1 MHz, 800 trin med mus, snit af cyklusser pr. trin): bane 13 (et
stykke, sjældent i brug) 60600, bane 101 98100, bane 12 (3 stykker) 103900, bane
46 (3) 100000, bane 96 (5) 113300. Tvinges mest muligt i vinduet, bliver det
62000–185000, mest på bane 37 (80200 → 184900). Ét trin ved 12,5 Hz er ca.
78800 cyklusser, så 1 MHz sakker bagud på de tunge baner, også uden deling.

## Hastighed: hvor tiden går (29/12)

Cyklustal fra `CYKLUS=1 paritet.py` er nu uden prøvens hash, som spillet ikke
regner (ca. 11 % på en bane med 60 lemminger). Ældre tal i dette dokument er med
hash og kan derfor ikke sammenlignes. Tallene er kun regelmotoren
(`core_pass`), ikke tegningen.

Jordstemplerne (`terrain.s`) skrev før ét punkt ad gangen (10-12
REU-overførsler pr. punkt) og skriver nu et 16-punkts ord ad gangen. VICE 1 MHz,
`--mus`, snit (største) cyklusser pr. trin:

| Bane | trin | før | efter | største før | efter |
|---|---|---|---|---|---|
| 12 (beach 2) | 2500 | 665.000 | 314.000 | 3,17 mio. | 1,76 mio. |
| 101 (space 1) | 2500 | 151.000 | 147.000 | 1,83 mio. | 0,70 mio. |
| 46 (egyptian 6) | 2500 | 203.000 | 198.000 | 1,12 mio. | 1,13 mio. |
| 96 (shadow 6) | 2500 | 207.000 | 204.000 | 1,09 mio. | 1,09 mio. |

Ét trin ved 12,5 Hz er ca. 78.800 cyklusser. Med 50-60 lemminger når tunge
baner det ikke: alene det faste pr. lemming (hent og gem post og xrec, celle,
jordprøve) er ca. 1.300 cyklusser. Profilen (VICE 3.9 `profile flat`) viser
ellers: hældte dråber (`lib/pour.s`, 30-45 % på bane 37 og 101), attractorens
hørertest (ca. 20 % på bane 46 og 96) og bytning af kodestykker.

`common/anim.s` lå før i overlayet; nu er kun kaldene der, og 23 baner bytter kodestykker mod 44 før.

### Tegningen

Målt med `test/tegn.py` (se nedenfor): VICE 1 MHz med skærm og afbrydelser, et billede pr. trin,
kameraet flytter sig en celle hvert 4. trin (6. i den anden halvdel). Cyklusser pr. billede,
snit og (største), uden ventetid:

| Bane | lemminger | før | efter | figurer før | efter | effekter før | efter | objekter før | efter | jorden før | efter |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 40 | 137.784 (400.520) | **51.698 (162.079)** | 80.511 | 26.730 | 30.055 | 12.215 | 3.148 | 1.945 | 22.946 | 10.142 |
| 13 | 44 | 151.135 (391.186) | **50.066 (167.885)** | 81.382 | 24.244 | 18.853 | 10.066 | 26.931 | 7.081 | 22.906 | 8.045 |
| 46 | 44 | 106.536 (200.772) | **50.374 (95.692)** | 56.079 | 27.212 | 20.730 | 10.753 | 5.843 | 2.677 | 22.912 | 9.148 |
| 96 | 44 | 79.996 (148.084) | **33.301 (75.505)** | 45.445 | 16.065 | 3.030 | 1.811 | 7.856 | 5.176 | 22.885 | 9.762 |
| 101 | 42 | 137.027 (295.188) | **57.456 (141.184)** | 71.727 | 22.856 | 36.497 | 20.798 | 5.121 | 3.570 | 22.902 | 9.737 |
| 27 | 14 | 71.280 (112.259) | **34.552 (59.830)** | 32.488 | 15.351 | 209 | 193 | 14.132 | 8.882 | 22.941 | 9.279 |
| 39 | 37 | 128.892 (262.252) | **64.905 (149.457)** | 38.236 | 14.507 | 56.830 | 33.545 | 7.938 | 4.990 | 22.892 | 10.327 |
| 47 | 33 | 170.090 (403.696) | **75.582 (180.221)** | 68.824 | 22.206 | 69.946 | 37.078 | 5.673 | 3.737 | 22.875 | 11.111 |
| 54 | 39 | 93.002 (154.735) | **39.108 (73.867)** | 28.965 | 9.988 | 38.878 | 20.587 | 1.599 | 1.074 | 22.908 | 7.029 |
| 56 | 36 | 93.419 (210.447) | **41.330 (125.973)** | 35.755 | 14.844 | 19.205 | 10.374 | 14.253 | 6.541 | 22.888 | 8.845 |
| 62 | 39 | 149.840 (295.750) | **66.081 (117.680)** | 83.224 | 26.170 | 35.409 | 19.929 | 1.538 | 1.374 | 22.898 | 15.240 |
| 69 | 18 | 90.539 (385.661) | **38.591 (175.430)** | 39.508 | 15.331 | 19.094 | 10.707 | 8.384 | 4.842 | 22.939 | 7.298 |
| 71 | 39 | 131.961 (257.592) | **55.023 (101.780)** | 83.332 | 26.211 | 16.047 | 8.637 | 3.114 | 1.939 | 22.890 | 14.955 |
| 84 | 20 | 97.330 (392.801) | **48.599 (183.147)** | 31.778 | 12.434 | 30.275 | 18.327 | 11.323 | 8.182 | 22.874 | 9.016 |
| 108 | 35 | 112.538 (284.523) | **56.016 (153.199)** | 48.972 | 17.395 | 13.822 | 8.304 | 25.119 | 20.636 | 22.909 | 8.742 |
| 111 | 12 | 89.795 (247.920) | **44.437 (138.278)** | 19.892 | 7.358 | 21.498 | 10.471 | 23.535 | 14.006 | 22.909 | 11.558 |

**Ventetiden** på strålen (før ca. 10.000 pr. billede) er væk: skærmen skifter i afbrydelsen ved linje
251 (`flip` i `irq.s`), og tegningen venter kun, hvis det forrige billede ikke er vist endnu, eller når
udsnittet er flyttet, for farve-RAM er fælles for de to skærme.

Vent aldrig på, at `$D012` netop er 251: afbrydelsen står på den linje og tager flere, så løkken kan
køre for evigt. Vent på kanten i stedet (`outside` i `front.c`).

Sådan er det blevet hurtigere:

- **Figurer** (`asm/bob.s`): hvert billede regnes én gang pr. forskydning (0-3 punkter) om til en
  liste af de byte, der ikke er tomme (plads, maske, punkter), som gemmes i REU'en på `0x600000`.
  Derefter er en figur én DMA på 88 byte og udrullet kode med 23 cyklusser pr. byte. Listerne gælder,
  når deres første byte er `bob_gen`, som tæller op ved hver bane. Ved udsnittets venstre og højre
  kant tages de byte, der er udenfor, ud af listen, før den tegnes. Tætte billeder (brikker i
  gyngerne, op til 60 byte) fortsætter i en ekstra side fra `0x7C0000`; uden den blev de regnet
  om hver gang (bane 36: objekterne 27.098 cyklusser mod 14.001 nu, 22.404 før striberne).
- **Jorden**: kun de tegnrækker, der blev tegnet i sidst (`bob_rows`, ét sæt pr. skærm), hentes igen.
  Flyttes udsnittet, eller graves der, hentes alt.
- **Objekter**: striber (se "Objekterne på skærmen").
- **Effekter**: kun den nødvendige del af `fx.c` hentes; prikker, stumper og søgningen efter figurer
  med effekter er i assembler.
- **`pick_find`** finder kandidaterne i assembler (`bob_near`) og prøver kun dem.

**Afbrydelser må ikke bruge REU'en**: de er slået til, mens der tegnes, og registrene er i brug.

**Tempoet.** Kan 1 MHz ikke nå et trin pr. fire skærmbilleder, tegnes kun hvert andet trin; når det
heller ikke rækker, falder tempoet jævnt, og uret går med (det tæller trin). `test/tempo.py` måler det i
det rigtige spil. Trin i sekundet (12,5 er fuld fart), hvor lemmingerne passer sig selv, 10 sekunder
ad gangen; på de tunge baner er det nu mest regelmotoren, der mangler:

| Bane | | 10 s | 20 | 30 | 40 | 50 | 60 | 70 | 80 | 90 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | før | 12,5 | 12,5 | 11,9 | 10,3 | 8,9 | 8,0 | 7,4 | 7,0 | 6,4 |
| 1 | efter | 12,5 | 12,5 | 12,6 | 12,5 | 12,4 | 12,5 | 12,4 | 11,5 | 10,6 |
| 13 | før | 11,8 | 9,7 | 8,3 | 7,4 | 6,7 | 6,2 | 5,8 | 5,5 | 5,1 |
| 13 | efter | 12,5 | 12,5 | 12,4 | 12,1 | 10,5 | 9,4 | 8,6 | 7,9 | 7,4 |
| 46 | før | 11,9 | 9,4 | 8,0 | 7,0 | 6,4 | 5,8 | 5,6 | 5,2 | 4,8 |
| 46 | efter | 12,5 | 12,3 | 11,1 | 9,6 | 8,5 | 7,8 | 7,3 | 6,7 | 6,4 |
| 96 | før | 11,8 | 11,0 | 11,0 | 10,6 | 10,3 | 10,1 | 9,9 | 9,9 | 9,4 |
| 96 | efter | 12,4 | 12,6 | 12,4 | 12,4 | 12,3 | 12,1 | 11,9 | 11,8 | 11,5 |
| 101 | før | 12,4 | 10,5 | 8,8 | 8,0 | 7,3 | 6,7 | 6,4 | 5,9 | 5,6 |
| 101 | efter | 12,5 | 12,4 | 12,2 | 10,9 | 9,8 | 8,9 | 8,3 | 7,7 | 7,3 |

Ringen med musik havde på intet tidspunkt under 50 skærmbilleder klar (af 64), så musikken hakker ikke.

**Rettet undervejs:** figurer i de højre 64 punkter af udsnittet blev ikke tegnet (stedet blev læst
med fortegn). "Før" er målt med den fejl rettet, så billederne kan sammenlignes.

**Prøven.** `sh build.sh tegn` bygger spillet, så det spiller en liste af tildelinger med ét billede pr.
trin og gemmer tider og billeder i REU'en; `python3 test/tegn.py MAPPE BANE ...` kører den, og
`--mod MAPPE` sammenligner bit for bit med en tidligere kørsel. Ændres tegningen, så kør den før og
efter. De 16 baner i tabellen er ens i alle gemte billeder (hvert andet trin), også 1, 13, 46 og 108
med 100 lemminger og stillestående kamera.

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
| `asm/tribe.s`, `tribe.inc`, `walk.s`, `core.s`, `flight.s`, `core.h` | kun tilføjelser, i en commit uden andet, så de andre kan hente den med det samme. Rør ikke Classics forløb. Pladsen står under "RAM" |
| `crates/l2-sim/examples/common/image.rs` | nye tabeller i banebilledet (skud, vind): en egen funktion pr. gruppe og én linje i `build()`. REU: agent 2 `$53100`–`$534FF`, agent 4 `$53500`–`$53BFF`, de andre `$53C00`–`$53FFF`. Lav banebillederne forfra bagefter |
| `test/paritet.*`, `examples/c64-paritet.rs`, `ovl.py`, `link.ld` | rettes ikke; meld, hvad der mangler |
| `test/stammer.sh` | hver agent føjer sine evner til `SKILLS`-listen som det sidste; ved konflikt tages foreningen |
| `STAMMER.md` | hver agent retter kun sit eget afsnit under "Status pr. agent" |

Fremgangsmåde for hver agent:

1. Eget worktree og egen gren fra denne gren; kopiér `c64/build` og lav
   banebillederne forfra (se "Paritet").
2. Én evne ad gangen: skriv den, kør `paritet.py` på en bane, der har den (søg i
   `c64/build/levels.skills`), med den og de allerede flyttede, og commit, når
   den stemmer. Brug `--mus` eller et script med `mus`-linjer til evner, der
   følger musen.
3. Før aflevering: prøverne under "Paritet". Grenene flettes
   én ad gangen, og prøverne køres efter hver fletning.

Til sidst en agent pr. et par stammer, der spiller stammens ti baner igennem med
`paritet.py` og retter det, der kun findes der.

### Status pr. agent

#### 1. Byg og hæld

Ikke begyndt.

#### 2. Skud og ødelæg

Flyttet 29/12: 21, 1a, 10, 1b, 05, 2d (før: 07, 17, 24, 2e). Skud i
flugten, det prikkede reb og sprøjt tegnes af `fx.c` (se "Effekter").

| Fil | Indhold |
|---|---|
| `lib/shot.s`, `shot.inc` | 6 skudposter, fri post, retning, fald, grænser, tegning i jorden |
| `lib/strike.s` | linjer og spidsen, der sætter sig |
| `lib/bomb.s` | granaten (1a, 21) |
| `lib/throws.s` | kastebevægelsen med tilløb (10, 1b) |
| `lib/aim.s` | sigte, museklik, lige skud (05, 2d) |
| `lib/rope.s` | rebene (2d) |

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
Paa stammebaner med `--mus` stemmer alle syv; surferen med et script, der
graver figurer i vandet. `stammer.sh` har 04, 2b, 28, 32, 31, 0e, men ikke 25:
uden mus staar pc'ens mus paa `scroll + 16` og C64'ens paa (0, 0), saa
superlemmen flyver forskellige steder hen (9 baner; med mus stemmer de).
Retningen er at skrive `scroll + 16` i `mouse.bin` i `c64-paritet.rs`, naar der
ingen mus er.

Mangler: pile og skud prikker ikke hul paa ballonen; superlemmen taeller ikke de
andres skud blandt de seks pladser; skaerm, ballon og roeg tegnes af `fx.c`; spillet
saetter stadig ikke `kmouse_*` og har ingen vifteknap. Gynger, kontakter og
kanoner: ikke i denne omgang.

**Flyttet 28/12, byggere:** 22, 1f, 03, 2f, 30, 27. `lib/pour.s` bruger REU `$5B000`-`$5BA00`. Hælderen (link-art 13) og tegning af faldende dråber mangler.

**Flyttet 28/12, fart og vægge:** 02, 20, 09, 2a, 29, 2c. `lib/run.s`, `lib/air.s`, `lib/column.s`, `lib/slide.s`; stangspringets punktbaner på REU `$53100`-`$5385A`, `xrec` byte 13-14. Stangen tegnes af `fx.c`.

**Flyttet 28/12, ødelæggere:** 07, 17, 24, 2e. `common/crater.s` deles med lunten. Twisterens vind venter på `lib/wind.s`; stråle, flamme og eksplosion tegnes af `fx.c`; laser, flamme og twister er langsomme ved 1 MHz.

**Flyttet 28/12, vand og resten:** 0c, 0b, 26, 23, 1e, 0d, 19, 06. `lib/water.s`, `lib/ride.s`; attractorens hørerum på REU `$53F00`. Surferens vind venter på `lib/wind.s`.

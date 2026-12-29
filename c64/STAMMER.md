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
- Ingen kendte regelafvigelser fra pc'en. `test/regler.sh` kører tilfældige
  forløb, hvor de sjældne regler kommer i brug (se "Paritet").

## Mangler i spillet

- Effekterne er set på skærmen i VICE (se "Effekter"), men
  intet er prøvet på rigtig maskine.
- Ved 1 MHz sakker de tungeste baner stadig bagud (se "Hastighed").
- Uden Command Interface (VICE) har menuen kun Classic-banerne og den valgte.
- Ikke prøvet på rigtig maskine efter dette.

## Effekter

Alt det, der tegnes ved siden af figurerne og jorden, ligger i `fx.c`: skud
(spyd, pil, bold, bombe, snurretop, rebets krog), også bolden og snurretoppen i
kasterens hånd, eksplosioner og Classic-stumper, lunten, kanonens lunte, flamme, stråle, reb, stang, skiens kurve, ballon og dens knald,
faldskærm, raketrygsækkens røg, kølle, plask og dråber (lim, sand, sne m.m.).

**Sådan virker det.** `view_render` kalder `fx_draw` (i `swap.S`) efter jorden og
før figurerne, og kun hvis der kan være noget at tegne (`fx_fresh | fx_count |
fx_live | fx_want`). `fx.c` er oversat uden LTO og ligger i `.fxov`, der deler
adresser med kernen. `fx_draw` henter den fra REU `$5E5000` til `$5000`, kører
`fx_main`, gemmer `.fxstate` igen og henter kernen tilbage. Derfor gælder:

- `fx.c` må intet kalde i kernen (`link.ld` fejler). `bob_draw` ligger i programmet.
- Det, der skal huskes fra billede til billede, skal stå i `STATE`
  (`.fxstate`). Alt andet i `fx.c` er friskt hver gang.
- Figurerne tegnes oven på effekterne.

**Data.** `common/c64fx.rs` (kaldt fra `c64-gfx`) lægger billeder og tabeller på
`$76800`-`$7A3FF` i hvert banebillede (figurbillederne slutter derfor ved
`$76800`). Kun de billeder, banens evner kræver, kommer med; højst 168 felter a
64 byte pr. bane i dag. Stumperne ligger på `$77C00` i Classic.

**Tre slags effekter, og hvordan man tilføjer en ny:**

1. *Udledt af en figurs tilstand* (det normale). Tilføj en `case` i `lemmings()`
   i `fx.c` (tilstand `l[6]`, billede `l[8]`, retning `way`; `record(i)` henter
   figurens xrec til `xr`), sæt `gx`, `gy` og kald `draw(NR, billede, dx, dy)`
   eller `dot(x, y)`. Sæt også tilstandens bit i `special[]` i `view.c`,
   `effects()` (byte `tilstand >> 3`, bit `tilstand & 7`), ellers bliver `fx.c` ikke hentet.
   `case` i `switch` kører kun på stammebaner (`if (!tribe) continue` før den).
2. *Et nyt billede*. Tilføj animationens nummer i fællesbanken sidst i `IMAGES`
   i `common/c64fx.rs`, evnen i `wanted()`, og samme plads i `enum` i `fx.c`
   (alle 16 pladser er brugt; en 17. kræver større `images` og plads fra `$76880`). Står det i `HOT`, får det egne
   skærmfarver i tomme celler. Kør `c64-gfx` og `build.sh` igen.
   En ny tilstand skal med, også hvis den kun er *på vej* til at sende noget af
   sted: `effects()` ser på figurerne, før effekterne tegnes, og derfor kommer
   effekten med i samme trin som på pc'en.
3. *En hændelse*, der ikke kan ses af tilstanden. Læg et nummer til `enum` i
   `fx.h`, sæt `t_x`, `t_y` og kald `fx_add` (A = nummeret; bruger A og X; højst
   4 mellem to billeder) fra overlayet, og tag imod det i `events()`. Skal det
   vare flere billeder, så brug `start()`, og giv levetiden i `events()`.

Et skud eller en kilde, der lever videre, sætter `fx_live`.

En overførsel på 0 byte er 64 KB for REU'en: spring over, når et antal er 0 (et
reb uden punkter væltede spillet, da `fx.c` blev hentet et trin tidligere).

**Pris** (byggene 29/12; cyklustallene er beregnet, ikke målt):

| Hvad | Pris |
|---|---|
| fast i program og kerne | mindre end før: tabellerne og sigtekornet laves nu i vinduet |
| `fx.c` i vinduet, med alt | 8056 byte; 763 byte fri op til `bob_draw` |
| `.fxstate` | 161 byte |
| intet at tegne | testene i `effects()`: et opslag pr. figur |
| et billede med effekter | ca. 17.000 cyklusser (ud og hjem med REU-DMA ved 1 MHz) plus tegning |
| et felt (24x21) | 64 byte DMA og ét `bob_draw`; med egne farver også et kald af `paint` pr. punkt |
| en prik | en adresseberegning og en skrivning |

**Set på skærmen** (`c64/test/billede.py`): alle effekter, alle 51 evners figurer og
objekterne, også de flyttelige, er sammenlignet med pc'ens billede af det samme trin.
Prøven spiller banen ens to steder, henter C64'ens skærm ud af REU'en og måler for hver
figur og effekt, hvor meget af pc'ens form C64'en dækker, og hvad den tegner udenfor:

    python3 c64/test/billede.py 11 56 --mus                 # trin 60-459
    python3 c64/test/billede.py 79 --skills 28 --trin 60-459@12   # kameraet på lemming 12
    python3 c64/test/billede.py 56/SCRIPT --ark "474@116,42"

`maal.png` har de dårligste billeder side om side. `JORD KUN PAA C64` er jord i
C64'ens billede, hvor pc'en intet har (hele felter, der løber, er et trin forud). Linjen `KUN PAA C64` er punkter, som
pc'en ikke har; et enkelt trin i enden af et skud er forskellen på ét trin (se Objekter).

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

- Efter laser, flammekaster, twister o.l. kunne en omgang i hovedløkken tage 4-5 s
  ved 1 MHz (før stemplerne og REU-kaldene blev hurtigere, se "Hastighed"; ikke
  målt i spillet igen). Tryk kommer frem, men sent; to tryk på samme tast i én omgang tælles
  som ét, og et museklik rammer der, hvor markøren og figuren er, når det læses.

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

Alle linkarter, banerne har, er flyttet. Den eneste, der melder F1, er
**hælderen** (art 13), og ingen af de 120 baner har den.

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
| `stamp_frame` | tegn et billede i jorden (skuddenes pæle, planter) |
| `xrec_need` | hent figurens `xrec`, hvis det ikke er sket (se "Hastighed") |
| `steel_up` (A = k) | stål i (`t_x`, py − k)? |
| `prog_fetch` (A/X = adresse, Y = antal) | programmets tabeller `$4000`–`$CFFF` til `prog_buf` (høj byte først) |
| `kmouse_*`, `fan` | musen og viften (nedenfor) |
| `snd` (A = pc'ens lydnummer) | lydeffekt i dette trin; bevarer X og Y. `snd_own` er evnens egen lyd ved tildeling ([MUSIK.md](MUSIK.md)) |
| `cell_fetch`, `liquid` | cellen og væsken i `t_x/t_y` |

Se kommentaren ved hver rutine for, hvad den ødelægger. Kræver en evne noget
nyt i kernen (nye stempler, der *bygger*, skud, objekter), så lav det i `asm/`
som en særskilt commit, ikke i et overlay. `queue_stamp` kan i dag kun slette.

## Musen

Kernen har musen som pc'en (`game.rs` `take_input`, uden panelet):

| Variabel (`tribe.s`) | Indhold | pc |
|---|---|---|
| `kmouse_x`, `kmouse_y` | musens sted i banens punkter, sat før `core_pass` | `mouse` |
| `kmouse_keys` | 1 venstre knap holdes, 2 viften er valgt, 4 trykket ramte en figur, sat før `core_pass` | `left`, `mode` |
| `kmouse_held`, `kmouse_click` | knappen; 1 i det trin, den går ned | `held`, `clicked` |
| `kmouse_px`, `kmouse_py` | stedet i forrige trin (cellen til `touch_object`) | `pointed` |
| `fan` | viftens styrke 0–8, gælder fra næste trin | `fan` |

Trinnene ser stedet og knappen fra samme trin. Holdes knappen på banen (og
viften ikke er valgt), kaldes rutinerne i `.ovl.input` efter trin og tildeling;
`kmouse_click` skiller klik fra hold. Et klik giver ikke en figur en evne; det
gør spillet med `core_give`. Flere filer kan stå på listen: hver ser selv, om
klikket er dens. Gynger og kanoner spørger `click_link` (`lib/click.s`), som
ikke ser et nyt tryk, når nogen sigter, sigtet er låst, eller tast 4 er sat;
holdes knappen, virker det i næste trin (pc'ens `click`). Classic har også
musen, viften og billedets sted: jorden animeres kun i billedet.

## Paritet

```sh
export L2_DATA=... VICE_ROMS=...
python3 c64/test/paritet.py circus:4                    # banens evner på skift
python3 c64/test/paritet.py circus:4 --skills 08,0f     # kun disse
python3 c64/test/paritet.py 34 35 36 --passes 2000      # flere baner på én gang
python3 c64/test/paritet.py circus:4 --script fil       # linjer: trin evne [lemming]
python3 c64/test/paritet.py circus:4 --mus              # en mus, der selv flytter sig
python3 c64/test/paritet.py 20 69 --seed 3 --passes 2500  # tilfældige tildelinger og mus
c64/test/stammer.sh                                     # alle 110 (SKILLS, PASSES)
c64/test/regler.sh                                      # de sjældne regler (36 forløb)
```

`--seed N` vælger evner, figurer, tider, mus, vifte og tryk tilfældigt; samme tal
giver samme forløb. Musen går efter figurer og objekter, og billedet følger den.
En tildeling kommer aldrig i samme trin som et nyt tryk (på pc'en giver trykket
selv evnen væk). Afviger noget, sammenlignes jorden og objekterne også lige før
det første trin, der afviger. `JOBS` er antallet af samtidige VICE (8), og
prøveprg'en bygges kun, når kilderne er ændret.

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
**Hurtigt uden VICE:** `test/profil.py` tager samme argumenter, kører prøven i
`test/emu.c` (en lille 6510 med REU; 13 baner a 2500 trin på under et minut) og
skriver også cyklusser pr. trin. `PROFIL=25` viser de dyreste rutiner, `TRIN=300:310`
eller `TRIN=max` kun de trin. Tallene er ca. 5 % lavere end VICE's, og emulatoren
kender kun det, prøven bruger: slut af med `paritet.py`. `JOBS=4` begrænser, hvor
mange der køres ad gangen.

Meld de evner, du har flyttet, i `SKILLS`. Melder det første trin, der afviger,
felterne for de lemminger, det gælder, de seneste tildelinger og hvad C64'en
mangler (`core_missing`). Efter sidste trin sammenlignes den faste jord og de
linkede objektposter også (hashen ser ingen af dem), og viftens styrke og lydene
trin for trin (`LYDE=1` tæller dem). Filer: `c64/build/paritet/bane<N>/`. Sæt `CYCLES_PER_PASS` op, hvis
programmet ikke når igennem. Kør ikke to `paritet.py`, `build.sh` eller `ovl.sh`
samtidig i samme worktree (fælles byggemappe); giv den i stedet flere baner.

Før commit: `sh c64/build.sh test`, `c64/test/m3.sh all`, `c64/test/plan.sh`,
`c64/test/blandet.sh`, `c64/test/stammer.sh`.

Et nyt worktree mangler den ignorerede mappe `c64/build` (spildata; må aldrig i
git). Kopiér den fra hovedudtjekningen (uden at skrive i den), og lav så
banebillederne forfra: `cargo run --release -p l2-sim --example c64-reu -- 120`
og `cargo run --release -p l2-sim --example c64-gfx`. `plan.sh` skriver `reu0-9`
om uden grafik: kør `c64-gfx` og `build.sh` bagefter.

## Objekterne på skærmen

`common/anim.s` tegner udgange, klapper, fælder, vand, ild, gyngeled,
kanonløb og katapulter. `view.c` kalder den (`call_view`, krogen `hook_view`),
når udsnittet er hentet ind i den skjulte skærm og før figurerne. Den kommer med
i alle stammebaners overlay, og **Classic har fået sit eget overlay** med kun
den og `common/redraw.s` (3,2 KB). Mangler overlayet på en Classic-bane, står objekterne bare stille.

`c64-gfx` (`examples/common/anim.rs`) regner alt ud på forhånd og lægger det
øverst i lemmingbillederne på REU (hoved på `0x30c00`, højst ca. 15 KB):

- **Celler** (næsten alt): hvert billede er 16 byte bitmap og 2 byte skærm-RAM
  pr. celle på 16×8 punkter. Farve-RAM vælges én gang pr. tegn ud fra alle
  billeder og står også i banebilledet, så den aldrig skal skrives igen. Faste
  sprites bliver liggende oven på.
- **Sprites, der animeres på stedet** (teleporter, kontakt): tegnet ind i banen
  pr. billede, som celler.
- **Sprites, der flytter sig** (gyngeled, kanoner, katapulter): tegnes med
  `bob_draw` i lemmingernes tre farver (ikke pc'ens).

Billedet står i objektposten (REU `$40000`) eller, for dele, der løber af sig
selv uden at være linket, som trin modulo antallet af billeder. Pc'en animerer
én gang før første trin, så tællerne begynder på 1. Klappen åbner fra trin 30.
I Classic tæller overlayet selv de linkede, løbende deles billedord (listen på
`0x30e00`, `image.rs`); det var det faste ord på bane 6 og 7.

Pris pr. tegnet billede, målt i VICE med en CIA-timer i startudsnittet:
Classic bane 1 ca. 6.000 cyklusser, syv stammebaner 26.000–44.000 (et trin er
ca. 78.800). Ved 1 MHz sakker de baner mere end før.

Lyse farver i de flyttelige sprites får figurernes lyseste farve, og på sort
baggrund bliver de mørke i kanoner og katapulter til huller, så formen kan ses.

Et stempel, der sletter, fjerner kun de punkter i billedet, hvor der er fast jord
(`erase_word`). Felter uden fast jord (`NOT_SOLID`: lugen, fælderne, kulisser) tegner
pc'en igen, også når en objektdel er tilbage på billede 0, så dér må intet blive væk.
Ingen bane har en felt-del, der kan graves i; kun teleporterne på bane 111 og 115
(sprites) står i jord, der kan. Mens de kører, viser C64'en jorden omkring dem ugravet
(billederne har den med); pc'en viser hullet.

Kendt forskel: graves en bro væk foran en kulisse, viser pc'en kulissen igen, C64'en
baggrundsfarven.

Kendt forskel: pc'en viser ændringer i jorden og dens animerede felter ét trin
senere end figurerne; C64'en viser dem i samme trin.

## RAM

Planen gælder under spillet. `link.ld` har en region til hvert område, så bygget
fejler, når et område løber fuldt eller rammer et andet (lld og `ASSERT`;
overlayenes assertions skrives af `ovl.py`).

| Område | Under spillet | Uden for spillet |
|---|---|---|
| `$033C`–`$03FB` | kernens celletabel | |
| `$0400`–`$07FF` | kernens rækketabeller og rutinerne pr. tilstand | kortets buffere (`$0400`–`$067F`), udpakkerens side (`$0700`) |
| `$0801`–`$4FFF` | program, data, bss og stak (ned fra `KERN` = `$5000`) | samme |
| `$5000`–`$77FF` | **kernen** (`core`, `walk`, `terrain`, `tribe`, `flight`, `bob`); effekterne (`fx.c`), mens de tegnes | **menuerne** (`front.c`, `menu.c`, `$5000`–`$87FF`) |
| `$7800`–`$87FF` | overlay, del 3: 4096 byte | menuerne |
| `$8800`–`$887F` | sigtekorn | hånden |
| `$8880`–`$8BFF` | fremgangen, kernens blokeringstabeller | samme (fremgangen overlever spillet) |
| `$8C00`–`$8FFF` | skærm A | skærm A |
| `$9000`–`$9FFF` | overlay, del 1: 4096 byte | indlæseren, del 1 |
| `$A000`–`$BF3F` | bitmap A; ved banestart **startstykket** (`$A000`–`$B8FF`) | bitmap A; startstykket ved programstart |
| `$C000`–`$C47F` | skærm B, sigtekorn | skærm B, hånden |
| `$C480`–`$CFFF` | overlay, del 2: 2944 byte | indlæseren, del 2 (med `uci.c`) |
| `$D000`–`$DFFF` | RAM under I/O: `bob.s`' tabeller, musikkens og effekternes ring | samme |
| `$E000`–`$FF3F` | bitmap B | bitmap B; **beskeden** (`besked.c`), når noget er galt |

Hver bane har ca. **11136 byte** til sit overlay; resten deles (se "Kodestykker").

**Plads tilbage** (29/12; `llvm-size -A build/l2c64.prg.elf` viser den aktuelle brug):

| Område | Sektion | Brugt | Fri |
|---|---|---|---|
| program, `$0801`–`$4FFF` | `.text`–`.noinit` | 14726 | **3705**, heraf 256 til stak |
| kernen, `$5000`–`$77FF` | `.kern` | 8352 | **1888** |
| effekterne, samme sted | `.fxov` | 6976 | 3264 |
| menuerne, `$5000`–`$87FF` | `.frontov` | 10510 | 3826 |
| startstykket, `$A000`–`$B8FF` | `.startov` | 4241 | 2159 |
| indlæseren, del 1 og 2 | `.loadov`, `.highov` | 3346 + 2784 | 750 + 160 |
| `$033C`, `$0400` | `.tape`, `.screen0` | 168 + 944 | 24 + 80 |
| `$8880`–`$8BFF` | `.gap` | 890 | 6 |
| `$D000`–`$DFFF` (kun data, `$01` = `$34`) | `.underio` | 4096 | 0 |
| `$BF40`–`$BFFF`, `$FF40`–`$FFF9` (det sidste læses med `$01` = `$34`/`$35`) | ingen | 0 | 192 + 186 |

Før (samme dag) var der 535 fri i programmet med stak og ca. 80 i kernen.

**prg'en** er selv et loft: den ligger på `$0801`–`$CFFF`, og alle stykkerne er med i den,
ét sted hver (fri i alt: ca. 950 byte, i to huller, ca. 600 under kernen og 350 før `$D000`: et stykke
skal passe i ét af dem). Startstykket ligger i "hullet", hvor bss og stakken er
bagefter (`__hole` i `link.ld`), indlæserens 1. del også, når der er plads, og resten efter
kernen.

**Hvor hører ny kode til?** Det, der kører i et banetrin eller et billede, skal i kernen,
programmet eller overlayet. Alt andet skal ikke:

- **Kører kun ved program- eller banestart:** `start.c`, eller i kernens asm en sektion
  `.text.start.navn` / `.rodata.start.navn`. Stykket hentes ind i bitmap A af `start_in()`,
  mens skærmen er sort, og er væk, når første billede tegnes (`view_first`). Det må kalde
  kernen og programmet, men ingen må gemme en adresse herfra, og variablerne i `start.c` er
  friske hver gang. Kernen er inde i `start_core`, menuerne i `boot_first` og `boot_menu`.
- **Kører kun i menuerne:** `front.c` eller `menu.c` (`-fnonreentrant`: ingen funktion må kalde sig selv). Deres variable ligger i samme stykke;
  `swap_kernel()` gemmer det hele, så de er uændrede efter en bane. De kan ikke læses, mens
  kernen er inde: giv værdier med som argumenter, som `start_level` gør med `total`.
- **Filer og Command Interface:** `load.c` og `uci.c`. Kald `loader_in()` først, og kun uden
  for et banetrin. Indlæserens variable bliver i programmet, for bufferen er menuernes plads.
- **Kører sjældent under spillet:** gør som `fx.c`: et stykke, der hentes ind over kernen og
  lægger den tilbage (`fx_draw` i `swap.S`; hver vej koster 1 cyklus pr. byte). Et nyt stykke
  kræver en linje i `pieces` og i `saves` i `swap.S`, en sektion i `link.ld` og en plads i
  REU-bank `$5E` (kernen `$0000`, startstykket `$3000`, effekterne `$5000`, menuerne `$8000`,
  indlæseren `$C000` og `$D000`, beskeden `$E000`).
- **Beskeder til spilleren** (`besked.c`, `.msgov`): hentes ind i bitmap B, som gemmes og lægges
  tilbage. Kaldes gennem `load_failed(grund, opgiv)` i indlæseren, så teksterne ikke fylder andre
  steder.
- **Én gang, før bss nulstilles** (REU-prøven, stykkerne gemmes): sektionen `BOOT` i `swap.S`.
- Stykkerne oversættes uden LTO (`build.sh`), ellers trækkes deres kode ind i programmet.
  Kaldte funktioner i `main.c`/`view.c` må ikke være `static`. `#include "start.h"`.

Stakken, målt med et fyldmønster i det rigtige spil (menuer, tre baner, effekter, gem og hent,
40 klik med evner på bane 1 og 96): den bløde stak (ned fra `KERN`) har brugt 36 byte, siden menuerne
også oversættes med `-fnonreentrant` (før 119); hardwarestakken på `$0100` højst 112. `link.ld` kræver mindst 256 byte til den bløde.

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

Alle evner er flyttet, og på 53 af de 110 stammebaner kan banens kode ikke være i
RAM på en gang (bane 96 kræver ca. 15900 byte, og overlayet har 11136).
`ovl.py` lader dér stykker af koden deles om et vindue i overlayet:

- Kun når banen ikke kan være der. Højst 8 stykker på `$28000` + stykke · `$1000`
  i banens billede.
- Kald udefra går gennem en tre-linjers trampolin (`jsr seg_call`, stykke,
  adresse); `lib/seg.s` henter stykket med REU-DMA og kalder. A, X, Y og flagene
  går uændret begge veje. Det forrige stykke hentes kun tilbage, hvis kaldet kom,
  mens kode i vinduet var i gang.
- `.data` bliver altid i RAM. Kode, der skriver i sig selv, og tabeller, som
  andre filer læser, skal stå i `.data.navn`, ellers hentes de friske hver gang,
  eller de ligger der ikke. Kun absolutte adresser (ADDR16/LO/HI) omdirigeres;
  relative hop må ikke pege ind i en anden fil.
- Et stykke er normalt en hel fil, men sektioner med navnet `.text.g.<gruppe>.*`
  samles på tværs af filer (`skud`: skuddene, `sigt`: sigtning og reb), så kode, der
  kalder hinanden tæt, hentes på én gang. `.text.res*` bliver altid i RAM: brug den
  til de få linjer, der hvert trin ser, om der er noget at lave.
- `ovl.py` vælger den kombination, der ventes at koste mindst DMA pr. trin;
  `LOADS` er skønnet over, hvor tit hvert stykke hentes. Bliver en evne langsom,
  så se på `seg_load` i profilen og ret tallet.
- Brug ikke `.balign` i overlaykode: pakningen regner ikke med hullet. En vektor i
  overlayet må derfor ikke læses med `jmp (vektor)`; ret operanden (`.byte 0x4c`).
- Et kald til et andet stykke bruger REU'ens registre: sæt dem alle, efter kaldet
  og ikke før.
- `build/ovl/map` viser for hver bane, hvad der deles. `OVL_PAGE_ALL=1` tvinger
  så mange filer i vinduet, som der kan være (prisprøve).

**Øvebanerne** (121-124, overlay `b121`-`b124`): spilleren vælger selv, så overlayet har alle 50
evner. Næsten alt ligger i stykker, tæt pakket fra `$60000` i banens billede (tabellen `seg_at`);
filerne i `OEVE_RAM` bliver i RAM, så mange der er plads til. Figurbillederne ligger i en fælles bank
på REU `$C0000`, `oeve/clock.s` holder tiden stille, og de sidste effektfelter ligger på `$7C000`.
Prøves med `paritet.py 121 --skills 08,0f,...` (de højst otte valgte evner).

Målt i VICE (1 MHz, 800 trin med mus, snit af cyklusser pr. trin): bane 13 (et
stykke, sjældent i brug) 60600, bane 101 98100, bane 12 (3 stykker) 103900, bane
46 (3) 100000, bane 96 (5) 113300. Tvinges mest muligt i vinduet, bliver det
62000–185000, mest på bane 37 (80200 → 184900). Ét trin ved 12,5 Hz er ca.
78800 cyklusser, så 1 MHz sakker bagud på de tunge baner, også uden deling.

## Hastighed: hvor tiden går (29/12)

Kun regelmotoren (`core_pass`), ikke tegningen, og uden prøvens hash. Ét trin ved
12,5 Hz er ca. 78.800 cyklusser. Samme kommando før og efter,
`CYKLUS=1 python3 c64/test/paritet.py <baner> --passes 2500 --mus`, VICE, 1 MHz:

| Bane | snit før | snit efter | største før | største efter |
|---|---|---|---|---|
| 1 (classic 1) | 31.000 | 23.000 | 249.000 | 109.000 |
| 12 (beach 2) | 314.000 | 83.000 | 1.755.000 | 256.000 |
| 13 (beach 3) | 139.000 | 48.000 | 1.172.000 | 280.000 |
| 37 (circus 7) | 81.000 | 32.000 | 602.000 | 184.000 |
| 46 (egyptian 6) | 198.000 | 83.000 | 1.127.000 | 230.000 |
| 96 (shadow 6) | 204.000 | 88.000 | 1.087.000 | 222.000 |
| 101 (space 1) | 147.000 | 73.000 | 701.000 | 314.000 |
| 34 (circus 4) | 346.000 | 55.000 | 759.000 | 126.000 |
| 62 (medieval 2) | 307.000 | 75.000 | 700.000 | 253.000 |
| 71 (outdoor 1) | 441.000\* | 116.000 | 877.000\* | 281.000 |
| 82 (polar 2) | 206.000 | 82.000 | 995.000 | 224.000 |
| 99 (shadow 9) | 601.000\* | 122.000 | 1.800.000\* | 365.000 |
| 112 (sports 2) | 303.000 | 44.000 | 1.365.000 | 184.000 |

\* fra emulatoren (`test/profil.py`, ca. 5 % lavt): VICE nåede ikke igennem før.
Med effekterne, lydene og de sidste regler flettet ind er snittet det samme inden for
4 % (målt igen i VICE og emulatoren).
Snittet er nu under eller tæt på ét trin ved 12,5 Hz på 11 af de 13 baner; bane 71 og
99 er det ikke, og de største trin varer stadig 2-5 trin.

Hvad der gjorde det:

- **REU'ens registre er parametrene.** `reu_c64`, `reu_addr` og `reu_len` er
  `$DF02`-`$DF08`; autoload-bitten bevarer dem. Før blev
  hvert felt skrevet to gange (variabel og register) bag et `php`/`sei`.
- **Stemplerne** tager en cellelinje ad gangen (flag, billede og jord hentes og
  gemmes samlet), og et sletstempel, der er magen til et af de seneste, springes over
  (laser, flamme og twister lægger det samme hul mange gange).
- **Posterne:** væk-figurer springes over, før noget hentes; `xrec` hentes kun, når
  den bruges, og gemmes ikke, hvis den kun er læst; en figur i samme tomme celle som
  sidst skal ikke slås op igen.
- **Dråber** hentes og gemmes otte ad gangen. **Attraktorerne** står på en liste, der
  kun samles, når der er kommet en ny. **Vindens** rod, gange og division regnes i
  nulsiden. `load_anim` ganger i stedet for at tælle op.
- **Kodestykker** hentes sjældnere (grupper, `.text.res`, `LOADS`).

Det, der er tilbage (profil i `test/profil.py`): jordprøver (`solid_at`) 12-18 %,
hent og gem af poster 17-20 %, attraktorens test ca. 13 % på bane 46 og 96. De
største trin er mange figurer i luften på én gang (bane 101), en bombe, der kaster
dem alle (13), og flere twistere i vind (71, 99; ca. 7.000 cyklusser pr. nyt stempel).

Regler, der følger med:

- Skriv REU'ens registre kun, mens I/O er koblet ind (`$01` = `$35`-`$37`), og læs
  ikke `reu_addr+2` tilbage. En afbrydelse må aldrig bruge REU'en. Den, der ændrer
  `$DF0A`, sætter den til 0 igen.
- Kode, der kører i en **gåendes** trin (tilstand 0) og rører `xrec` uden om
  `enter_state`, `enter_walk` og `load_anim`, kalder `xrec_need` først. Krogene
  for is, objekter og eksplosion kaldes med `xrec` hentet. Et trin, der kun læser
  `xrec`, kan sætte `xrec_in` til 2 til sidst, så gemmes den ikke.
  `test/profil.py` stopper med fejl, hvis et trin bryder reglen.
- Kode, der skriver i jordplanet uden om `terrain.s`, sætter `dig_past` til 0 og
  lav byte af `so_cache_at` til noget ulige (`$FF`).
- Stemplerne ligger i en **ring** (`DIG_RING`). Efter `flush_digs` er de `dig_last`
  sidste før `dig_head` dem, der blev skrevet; de kan læses (`steel_scan`), eller
  skrives igen ved at sætte `dig_count` (`lib/shot.s` `again`).
- Jordens animation (`redraw.s`) går kun de stille dele igennem, når en af deres celler
  venter (`still_wait`); ellers kostede hvert stempel ved en baggrund ca. 30.000.
- **Jordpegeren:** `load_anim` husker, hvor en figur sidst gik, løb eller faldt
  (`keep_ptr` i `walk.s`: `ptr_x`, `ptr_odd` i `xrec` 13 og 15, `climb_y`). Klatreren og
  klippeklatreren falder med den (`drop_ptr`), når der intet er under dem.
- Der er plads til 100 lemminger (`MAX_LEMS` i `layout.inc`, `CORE_LEMS` i `core.h`). En
  stamme er 60; de 100 kommer fra startprogrammets valg eller REU `$7F052`. Prøv dem med
  `--antal 100` (`paritet.py`, `profil.py` og `gennem.py`).
- Kun det faste plan (plan 4) holdes ved lige i `$00000`-`$266FF`; farveplanerne
  0-3 ændres ikke længere, og intet på C64'en læser dem.
- `__rc6`-`__rc11` er frie i kode, der kun kaldes fra `core_pass`.

Tegningen er ikke gjort billigere. Effekterne koster mest DMA af selve `fx.c`
ud og hjem (vokser med dens størrelse). Objekterne tegnes hvert billede oven på
en frisk hentet baggrund.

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

- **REU:** `$59000` skudbilleder, `$5A800` rebenes punkter, `$5AC00` pc'ens `$38206`
  (vinkeltabellen, 1024 byte: hældningen kan blive 813, når musen er langt over figuren). `$53100`–`$5385A` er stangspringets.
- **Superlem og ballon (luft):** `free_shot`, `drop_shot`, `special_shot`,
  `shots` i `lib/shot.s`; `fly_straight` i `lib/aim.s`. `aim_lock` (lib/aim) skal
  `touch_object` ved klik se på.
- Hvem holder en post: figuren har mærket 8 i `stat` og postens nummer i `v26`.
  `hook_leave` (`leave_shot`) slipper den, når figuren får en ny tilstand eller
  forsvinder, og ellers sigtet (`leave_aim`). Superlemmen tager også en plads.
- Hældte dråber kommer før skud i samme trin som på pc'en; `.ovl.tick` kører i
  filernes rækkefølge, og `ovl.py` standser, hvis den er forkert.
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
  `hook_catch` (i faldet og i `glide_on`) og billedudsnittet `kview_x/y`, som
  spillet (`main.c` `pointer`) og prøven sætter før hvert trin.
- REU: `$7B200` gyngernes tabeller, `$7B600`-`$7CFFF` jordens animation
  (`image.rs`). Banebilleder og pakke skal laves forfra.
- **Krater i stål** (`redraw.s` `steel_scan`): rammer et stempel, der sletter,
  stål eller baggrund, tegnes alle ventende celler i hele banen i samme trin.
  Stålceller med huller i billedet (17 baner, højst 8 pr. bane) får deres billede
  igen; andet stål graver kernen aldrig i. Feltflagene står i anden halvdel af
  hver række i `REU_TILES` (`examples/common/skills.rs`): 0 ingen, 1 stål eller
  baggrund, 2 stål med huller. Classic har også `redraw.s` i sit overlay.
  Pris for hele regelrunden, målt mod udgaven før den (`CYKLUS=1`, `--mus`, 1500
  trin, snit af cyklusser): bane 1 +2 %, 7 +14 %, 12 +4 %, 58 +5 %, 101 +6 %
  (største trin 604.000 → 855.000), 116 uændret. Det var før fletningen med de
  hurtigere stempler og `still_wait`; nu koster den under 4 % (se "Hastighed").

Flyttet: 04, 25, 2b, 28, 32, 31, 0e, og vinden i surferen (26) og twisteren
(2e). `lib/wind.s` (kraften i et punkt og `wind_push`), `lib/drift.s` (maal,
`height`, `drift`), `lib/move.s`; tabellerne paa REU `$53900`-`$53CB5`.
Paa stammebaner med `--mus` stemmer alle syv; surferen med et script, der
graver figurer i vandet. `stammer.sh` har dem alle, ogsaa 25: uden mus staar
begge musene paa billedets sted + 16. Pile, skud og superlemmens arm prikker hul
paa ballonen. Skaerm, ballon og roeg tegnes af `fx.c`.

**Flyttet 28/12, byggere:** 22, 1f, 03, 2f, 30, 27. `lib/pour.s` bruger REU `$5B000`-`$5BA00`. Hælderen (link-art 13) findes ikke på nogen bane.

**Flyttet 28/12, fart og vægge:** 02, 20, 09, 2a, 29, 2c. `lib/run.s`, `lib/air.s`, `lib/column.s`, `lib/slide.s`; stangspringets punktbaner på REU `$53100`-`$5385A`. Stangen tegnes af `fx.c`.

**Flyttet 28/12, ødelæggere:** 07, 17, 24, 2e. `common/crater.s` deles med lunten. Twisterens vind venter på `lib/wind.s`; stråle, flamme og eksplosion tegnes af `fx.c`; laser, flamme og twister er langsomme ved 1 MHz.

**Flyttet 28/12, vand og resten:** 0c, 0b, 26, 23, 1e, 0d, 19, 06. `lib/water.s`, `lib/ride.s`; attractorens hørerum på REU `$53F00`. Surferens vind venter på `lib/wind.s`.

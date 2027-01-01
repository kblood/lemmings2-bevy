# C64-programmet: kernen, evnerne, hukommelsen og prøverne

Referencen er altid pc-reglerne i `crates/l2-sim`. Målet er samme tilstand
trin for trin, og samme faste jord. Dette er beskrivelsen til den, der vil ændre
programmet; spillerens vejledning er [README.md](README.md). De andre emner:
[LAGRING.md](LAGRING.md) (data, REU, menuer, styring), [PLATFORME.md](PLATFORME.md) (maskinerne),
[MUSIK.md](MUSIK.md), [GRAFIK.md](GRAFIK.md) (farver) og [INTRO.md](INTRO.md) (scenerne).

## Status (29/12 2026)

- Hele spillet er der: 120 baner, fire øvebaner, alle 51 evner, menu, kort, fremgang,
  intro, talisman, slutning, musik og lydeffekter.
- **Alt er prøvet i VICE og på pc'en. Intet er prøvet på en rigtig maskine**, siden grenene
  blev samlet; ældre udgaver er kørt på en C64 Ultimate ([LAGRING.md](LAGRING.md)).
- Paritet: alle 110 stammebaner stemte i 800 trin i de grene, der er samlet her
  (`test/stammer.sh`). Efter samlingen er kun et udvalg af baner kørt igen.

## Kendte mangler

Kendt og ikke rettet. Fundet noget nyt? Så skriv det her og ingen andre steder.

- **Rigtig maskine:** på C64 Ultimate (firmware 1.2.1, PAL) er set 30/12: hentning fra pakken på USB,
  introens start, hovedmenuen, en banes side og bane 11 i eget farvesæt, hvor uret gik 44 s på 45 s.
  Set gennem videostrømmen, som kun giver farvenumre: at skærmen har spillets palet, er ikke set.
  Mus, lyd, gem, tunge baner og resten af banerne er ikke prøvet dér, og intet på Ultimate 64,
  Ultimate-II+ eller MiSTer. Ingen har lyttet til musikken i spillet.
- **Fart ved 1 MHz:** med over ca. 40 lemminger ude falder tempoet fra 12,5 til 9-10 trin i sekundet, og
  mere, når mange evner er i gang (se "Hastighed"). Uret sakker med, så reglerne er de samme.
- **Hurtig fart (tre trin pr. omgang):** pc'en animerer objekterne samlet efter de tre trin, C64'en
  i hvert trin. En fælde, trampolin eller lignende kan derfor være op til to trin forskudt, og en
  figur kan blive ramt anderledes (set på bane 63 med `klik.py`). I normal fart er de ens.
- **Vifteknappen** har ikke viftens egen markør som på pc.
- **Klik:** en Classic-lemming, der sprænger i luften eller i vand, kan på pc rammes i ét trin mere
  (bane 8), eller, når den falder i vand, slet ikke (bane 9). En limhælder får en kilde, hvor pc'ens
  fire er optaget (set én gang på bane 12, efter hundredvis af klik).
- **Billedet:** graves en bro væk foran en kulisse, viser pc'en kulissen igen, C64'en baggrundsfarven.
  Pc'en viser ændringer i jorden ét trin senere end figurerne; C64'en i samme trin. Flyttelige
  objekter tegnes i lemmingernes tre farver.
- **Siderne** toner ikke ind og ud, og lemmingen på skamlen spiller fra sidens start.
- **Lyd:** effekten `$36` klinger 0,2 s kortere ud end originalens; på NTSC ligger alle toner 0,65
  halvtone højere ([MUSIK.md](MUSIK.md)).
- Der er kun ca. 370 byte fri i prg'en, 713 i programmet og 38 i kernen (se "RAM").

## Opbygning

| Hvor | Hvad |
|---|---|
| `asm/tribe.s`, `asm/tribe.inc` | banestart, tabeller, kontakt, stammernes trin, hjælpere |
| `asm/walk.s`, `terrain.s`, `core.s` | gang/fald m.m., jord og stempler, Classics trin |
| `skills/XX-navn.s` | én evne (XX = tilstandsnummeret i hex) |
| `lib/navn.s` | kode, flere evner deler |
| `common/navn.s` | kode, der kommer med i alle overlays (eller efter `kun:`) |
| `asm/flight.s` | flugt: fælles for alle stammer, ligger i kernen |
| `tribes/<stamme>/*.s` | kode, kun den stamme har (ingen; vejen findes) |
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

Banebilledet har nogle tabeller, som C64'en ikke kan regne ud (`crates/l2-sim/examples/common/`):

| REU | indhold |
|---|---|
| `0x53000` | de færdige kast (`$2a8c`, under tabellerne `$4000`–`$CFFF`) |
| `0x53100`-`0x5385A` | stangspringets punktbaner |
| `0x53900`-`0x53CB5` | vindens og flugtens tabeller |
| `0x53F00` | attraktorens hørerum |
| `0x54800` | antal billeder i hver objektdel, på pladsen (adresse − OBJECTS) / 2 |
| `0x59000`, `0x5A800`, `0x5AC00` | skudbilleder, rebenes punkter, pc'ens vinkeltabel `$38206` (1024 byte) |
| `0x5B000`-`0x5BA00` | hældte dråber (`lib/pour.s`) |
| `0x7A600` | animationerne for alle `$90` tilstande |
| `0x7B200`, `0x7B600`-`0x7CFFF` | gyngernes tabeller; jordens animation |

Objektposterne og linkene læses og ændres i `0x40000` og `0x41000`. Ændres tabellerne, skal
banebillederne og pakken laves forfra (`sh c64/alt.sh`).

Alle linkarter, banerne har, er flyttet. Den eneste, der melder F1, er
**hælderen** (art 13), og ingen af de 120 baner har den.

Fælles kode i `lib/`: `run`, `air`, `column`, `slide` (løb, fald, vægge), `water`, `ride` (vand og ski),
`wind`, `drift`, `move` (vind og flugt), `pour` (hældning), `shot`, `strike`, `bomb`, `throws`, `aim`, `rope`
(skud, kast, sigte, reb).

- **Skud:** seks poster. Figuren har mærket 8 i `stat` og postens nummer i `v26`. `hook_leave`
  (`leave_shot`) slipper den, når figuren får en ny tilstand eller forsvinder, og ellers sigtet
  (`leave_aim`). Superlemmen tager også en plads.
- **Rækkefølge:** hældte dråber kommer før skud i samme trin som på pc'en. `.ovl.tick` kører i filernes
  rækkefølge, og `ovl.py` standser, hvis den er forkert.
- **Kroge:** `hook_pre` (før lemmingerne), `hook_draw` (efter stemplerne), `hook_catch` (i faldet og i
  `glide_on`). Billedudsnittet `kview_x/y` sætter spillet (`main.c` `look`, også i demoen) og prøven før hvert trin.
- **Krater i stål** (`redraw.s` `steel_scan`): rammer et stempel, der sletter, stål eller baggrund, tegnes
  alle ventende celler i hele banen i samme trin. Stålceller med huller i billedet får deres billede igen;
  andet stål graver kernen aldrig i. Feltflagene står i anden halvdel af hver række i `REU_TILES`
  (`examples/common/skills.rs`): 0 ingen, 1 stål eller baggrund, 2 stål med huller.

## Sådan laver eller ændrer man en evne

1. Find tilstanden i `states_a.rs`/`states_b.rs` (trinnet) og i `enter.rs`
   `start_state` (indgangen). Læs også, hvilke andre tilstande den går til.
2. Lav `skills/XX-navn.s` (XX = evnens nummer i hex; se `build/levels.skills`).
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

## Panelet og valget af figur

- **Tilstand** (`panel_mode`, `view.h`): normal, pause, atombombe, vifte eller fart, og kun én
  ad gangen, som pc'ens `Mode`. Alt går gennem `view_press`. Et klik på banen eller
  en ny evne slår den fra. En tom eller opbrugt plads kan ikke vælges.
- **Rammen** er hardwaresprite 2 (stregerne) og 3 (hele rammen) i dobbelt størrelse.
  Billederne ligger i `$BF40`–`$BFBF` og `$DF80`–`$DFFF` (`view.h`, `frame_shape`). Den høje bit af x lægges i `$D010` gennem `spr_x8` (`irq.s`).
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
afvigelser står øverst i filen.

## Effekter

Alt det, der tegnes ved siden af figurerne og jorden, ligger i `fx.c`: skud
(spyd, pil, bold, bombe, snurretop, rebets krog), også bolden og snurretoppen i
kasterens hånd, eksplosioner og Classic-stumper, lunten, kanonens lunte, flamme, stråle, reb, stang, skiens kurve, ballon og dens knald,
faldskærm, raketrygsækkens røg, kølle, plask og dråber (lim, sand, sne m.m.).

**Sådan virker det.** `view_render` kalder `fx_draw` (i `swap.S`) efter jorden og
før figurerne, og kun hvis der kan være noget at tegne (`fx_fresh | fx_count |
fx_live | fx_want`). `fx.c` er oversat uden LTO og ligger i `.fxov`, der deler
adresser med kernen (stykkerne og deres plads: "RAM"): det ender ved `$7800`, hvor kernens plads ender. Det består af
tre dele, og hvert billede henter kun det, der mangler:

| del | hvor | hentes |
|---|---|---|
| det, der ligger efter kernens slutning: variablerne og en del af koden | bliver i RAM hele banen | ved banestart (`swap_kernel`) |
| resten af den almindelige kode | oven i kernens sidste del | hvert billede med effekter, og kernen tilbage bagefter (3235 byte hver vej) |
| funktioner mærket `RARE` (skud, reb, dråber, stumper, kurver, `tool()`) | før den, også i kernen | kun når `more()` er kaldt i billedet (3218 byte hver vej) |

Derfor gælder:

- `fx.c` må intet kalde i kernen (`link.ld` fejler). `bob_put` ligger i programmet.
- Variabler huskes fra billede til billede (`fx_fresh` nulstiller dem ved banestart), undtagen
  `fx_buf`. Kernen må ikke nå dem: `link.ld` fejler, hvis den vokser forbi `__fx_vars` (`$7626`).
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
reb uden punkter væltede spillet en gang).

**Pris:** intet at tegne koster kun `bob_effects` (et opslag pr. figur); ellers bytter `fx_draw` 6,5 KB
(hver vej 3235 byte, 1 cyklus pr. byte) og 6,4 KB mere med `more()`, og et felt (24x21) koster ét `bob_put`.
Målt i "Hastighed".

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

## Objekterne på skærmen

`asm/anim.s` tegner udgange, klapper, fælder, vand, ild, gyngeled,
kanonløb og katapulter. `view.c` kalder den (`call_view`, krogen `hook_view`),
når udsnittet er hentet ind i den skjulte skærm og før figurerne. Koden ligger i kernen; overlayene,
også Classics, har kun kaldene ved banestart og i hvert trin (`common/anim.s`).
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

Lyse farver i de flyttelige sprites får figurernes lyseste farve, og på sort
baggrund bliver de mørke i kanoner og katapulter til huller, så formen kan ses.

Et stempel, der sletter, fjerner kun de punkter i billedet, hvor der er fast jord
(`erase_word`). Felter uden fast jord (`NOT_SOLID`: lugen, fælderne, kulisser) tegner
pc'en igen, også når en objektdel er tilbage på billede 0, så dér må intet blive væk.
Ingen bane har en felt-del, der kan graves i; kun teleporterne på bane 111 og 115
(sprites) står i jord, der kan. Mens de kører, viser C64'en jorden omkring dem ugravet
(billederne har den med); pc'en viser hullet.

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
| `$BF40`–`$BFFF` | rammens sprites (bank 2), `bob.s`' billede (`.bss.bobuf`) | |
| `$D000`–`$DF7F` | RAM under I/O: musikkens og effekternes ring | samme |
| `$DF80`–`$DFFF` | rammens sprites (bank 3) | |
| `$E000`–`$FF3F` | bitmap B | bitmap B; **beskeden** (`besked.c`), når noget er galt |
| `$FF40`–`$FFF9` | `anim.s`' variable, mens der tegnes (`.bss.highbuf`; læses med `$01` = `$35`) | |

Hver bane har ca. **11136 byte** til sit overlay; resten deles (se "Kodestykker").

**Plads tilbage** (1/1; `llvm-size -A build/l2c64.prg.elf` viser den aktuelle brug):

| Område | Sektion | Brugt | Fri |
|---|---|---|---|
| program, `$0801`–`$4EFF` | `.text`–`.noinit` | 17206 | **969**, heraf 256 til stak |
| kernen, `$5000`–`$7625`, med demoens trin (`main.c`, `demo_step`) | `.kern` | 9728 | **38**, til den når effekternes variable |
| effekterne, `$5A6C`–`$77FF` | `.fxov`, `.fxvars` | 6842 + 730 | 2668 |
| menuerne, `$5000`–`$87FF` | `.frontov` | 12038 | 2298 |
| startstykket, `$A000`–`$B8FF` | `.startov` | 6230 | 170 |
| indlæseren, del 1 og 2 | `.loadov`, `.highov` | 4033 + 2505 | 63 + 439 |
| beskeden, `$E000` | `.msgov` | 2442 | 1654 |
| `$033C`, `$0400` | `.tape`, `.screen0` | 168 + 1017 | 24 + 7 |
| `$8880`–`$8BFF` | `.gap` | 890 | 6 |
| `$D000`–`$DF7F` (kun data, `$01` = `$34`) | `.underio` | 1280 | 2688 |
| `$BFC0`–`$BFFF`, `$FF40`–`$FFF9` (det sidste læses med `$01` = `$34`/`$35`) | `.afterA`, `.afterB` | 64 + 186 | 0 |

**prg'en** er selv et loft: den ligger på `$0801`–`$CEFF`. Alle stykkerne (kernen, effekterne,
menuerne, startstykket, indlæseren, beskeden) ligger pakket efter programmet (`prg.py`, 43,8 KB bliver til
36,8), hvor bss og stakken er bagefter. `swap.S` pakker dem ud til REU-bank `$5E`, før bss nulstilles; det
tager under et sekund ved 1 MHz. Fri: ca. 370 byte. `prg.py` skriver tallet og fejler, når der ikke er plads. Det søger selv den korteste
pakning (ca. 900 byte mindre end `pack.py`s). Prøveudgaven `script` er uden demoen: dér er der ikke plads.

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
  kræver en linje i `pieces` i `swap.S`, en i `prg.py`, en sektion i `link.ld` og en plads i
  REU-bank `$5E` (kernen `$0000`, startstykket `$3000`, effekterne `$5000`, menuerne `$8000`,
  indlæseren `$C000` og `$D000`, beskeden `$E000`).
- **Beskeder til spilleren** (`besked.c`, `.msgov`): hentes ind i bitmap B, som gemmes og lægges
  tilbage. Kaldes gennem `load_failed(grund, opgiv)` i indlæseren, så teksterne ikke fylder andre
  steder.
- **Én gang, før bss nulstilles** (REU-prøven, stykkerne gemmes): sektionen `BOOT` i `swap.S`.
- Stykkerne oversættes uden LTO (`build.sh`), ellers trækkes deres kode ind i programmet.
  Kaldte funktioner i `main.c`/`view.c` må ikke være `static`. `#include "start.h"`.

Stakken, målt med et fyldmønster i det rigtige spil (menuer, tre baner, effekter, gem og hent,
40 klik med evner på bane 1 og 96): den bløde stak (ned fra `__stack`) har brugt 36 byte; hardwarestakken
på `$0100` højst 112 (målt igen på den samlede udgave: 17 og 112). `link.ld` kræver mindst 256 byte til den bløde.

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
- `python3 c64/test/gennem.py MAPPE [bane]` kører det rigtige spil skjult gennem menuer,
  banestart, resultat, gem, hent, næste bane og genstart, med skærmbilleder og stakmåling.

### Kodestykker fra REU'en

På 30 af de 110 stammebaner kan banens kode ikke være i RAM på en gang (bane 96 kræver ca. 15900 byte, og overlayet har 11136).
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

## Hastighed

Målt, før grenene blev samlet, og stikprøver er målt igen bagefter; tabellerne er altså et billede af
størrelsen, ikke af den sidste byte. Ét trin ved 12,5 Hz er ca. 78.800 cyklusser.

### Regelmotoren

Kun `core_pass`, ikke tegningen, og uden prøvens hash:
`CYKLUS=1 python3 c64/test/paritet.py <baner> --passes 2500 --mus`, VICE, 1 MHz:

| Bane | snit | største |
|---|---|---|
| 1 (classic 1) | 23.000 | 109.000 |
| 12 (beach 2) | 83.000 | 256.000 |
| 13 (beach 3) | 48.000 | 280.000 |
| 34 (circus 4) | 55.000 | 126.000 |
| 37 (circus 7) | 32.000 | 184.000 |
| 46 (egyptian 6) | 83.000 | 230.000 |
| 62 (medieval 2) | 75.000 | 253.000 |
| 71 (outdoor 1) | 116.000 | 281.000 |
| 82 (polar 2) | 82.000 | 224.000 |
| 96 (shadow 6) | 88.000 | 222.000 |
| 99 (shadow 9) | 122.000 | 365.000 |
| 101 (space 1) | 73.000 | 314.000 |
| 112 (sports 2) | 44.000 | 184.000 |

Snittet er under eller tæt på ét trin ved 12,5 Hz på 11 af de 13 baner; bane 71 og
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

### Tegningen

Målt med `test/tegn.py` (se nedenfor): VICE 1 MHz med skærm og afbrydelser, et billede pr. trin,
kameraet flytter sig en celle hvert 4. trin (6. i den anden halvdel). Cyklusser pr. billede,
snit og (største), uden ventetid:

| Bane | lemminger | i alt (største) | figurer | effekter | objekter | jorden |
|---|---|---|---|---|---|---|
| 1 | 40 | 51.698 (162.079) | 26.730 | 12.215 | 1.945 | 10.142 |
| 13 | 44 | 50.066 (167.885) | 24.244 | 10.066 | 7.081 | 8.045 |
| 46 | 44 | 50.374 (95.692) | 27.212 | 10.753 | 2.677 | 9.148 |
| 96 | 44 | 33.301 (75.505) | 16.065 | 1.811 | 5.176 | 9.762 |
| 101 | 42 | 57.456 (141.184) | 22.856 | 20.798 | 3.570 | 9.737 |
| 27 | 14 | 34.552 (59.830) | 15.351 | 193 | 8.882 | 9.279 |
| 39 | 37 | 64.905 (149.457) | 14.507 | 33.545 | 4.990 | 10.327 |
| 47 | 33 | 75.582 (180.221) | 22.206 | 37.078 | 3.737 | 11.111 |
| 54 | 39 | 39.108 (73.867) | 9.988 | 20.587 | 1.074 | 7.029 |
| 56 | 36 | 41.330 (125.973) | 14.844 | 10.374 | 6.541 | 8.845 |
| 62 | 39 | 66.081 (117.680) | 26.170 | 19.929 | 1.374 | 15.240 |
| 69 | 18 | 38.591 (175.430) | 15.331 | 10.707 | 4.842 | 7.298 |
| 71 | 39 | 55.023 (101.780) | 26.211 | 8.637 | 1.939 | 14.955 |
| 84 | 20 | 48.599 (183.147) | 12.434 | 18.327 | 8.182 | 9.016 |
| 108 | 35 | 56.016 (153.199) | 17.395 | 8.304 | 20.636 | 8.742 |
| 111 | 12 | 44.437 (138.278) | 7.358 | 10.471 | 14.006 | 11.558 |

Tegningen venter ikke på strålen: skærmen skifter i afbrydelsen ved linje
251 (`flip` i `irq.s`), og tegningen venter kun, hvis det forrige billede ikke er vist endnu, eller når
udsnittet er flyttet, for farve-RAM er fælles for de to skærme.

Vent aldrig på, at `$D012` netop er 251: afbrydelsen står på den linje og tager flere, så løkken kan
køre for evigt. Vent på kanten i stedet (`outside` i `front.c`).

Sådan er den hurtig:

- **Figurer** (`asm/bob.s`): hvert billede regnes én gang pr. forskydning (0-3 punkter) om til en
  liste af de byte, der ikke er tomme (plads, maske, punkter), som gemmes i REU'en på `0x600000`.
  Derefter er en figur én DMA på 88 byte og udrullet kode med 23 cyklusser pr. byte. Listerne gælder,
  når deres første byte er `bob_gen`, som tæller op ved hver bane. Ved udsnittets venstre og højre
  kant tages de byte, der er udenfor, ud af listen, før den tegnes. Tætte billeder (brikker i
  gyngerne, op til 60 byte) fortsætter i en ekstra side.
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
ad gangen, målt på den samlede udgave (29/12):

| Bane | 10 s | 20 | 30 | 40 | 50 | 60 | 70 | 80 | 90 |
|---|---|---|---|---|---|---|---|---|---|
| 1 | 12,5 | 12,5 | 12,5 | 12,5 | 12,4 | 12,5 | 12,5 | 11,6 | 10,5 |
| 13 | 12,5 | 12,5 | 12,5 | 12,5 | 12,5 | 12,5 | 12,4 | 11,4 | 10,4 |
| 46 | 12,5 | 12,5 | 12,5 | 12,4 | 12,5 | 11,8 | 10,6 | 9,8 | 9,0 |
| 71 | 12,5 | 12,5 | 12,5 | 12,5 | 12,5 | 12,3 | 11,4 | 10,4 | 9,4 |
| 96 | 12,5 | 12,5 | 12,5 | 12,5 | 12,5 | 12,4 | 12,5 | 12,5 | 12,5 |
| 99 | 12,5 | 12,5 | 12,4 | 12,5 | 12,5 | 11,7 | 10,8 | 9,9 | 9,3 |
| 101 | 12,5 | 12,5 | 12,4 | 12,5 | 12,5 | 12,1 | 11,2 | 10,4 | 9,9 |

Ringen med musik havde på intet tidspunkt under 50 skærmbilleder klar (af 64), så musikken hakker ikke.

**Prøven.** `sh build.sh tegn` bygger spillet, så det spiller en liste af tildelinger med ét billede pr.
trin og gemmer tider og billeder i REU'en; `python3 test/tegn.py MAPPE BANE ...` kører den, og
`--mod MAPPE` sammenligner bit for bit med en tidligere kørsel. Ændres tegningen, så kør den før og
efter.

## Prøverne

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
0, eller 1 + næste lemming, der skal have lunte. Spillet kalder `core_nuke` mellem to
trin; så lukkes ingen flere ud, og banen slutter, når ingen er tilbage.
**Hurtigt uden VICE:** `test/profil.py` tager samme argumenter, kører prøven i
`test/emu.c` (en lille 6510 med REU; 13 baner a 2500 trin på under et minut) og
skriver også cyklusser pr. trin. `PROFIL=25` viser de dyreste rutiner, `TRIN=300:310`
eller `TRIN=max` kun de trin. Tallene er ca. 5 % lavere end VICE's, og emulatoren
kender kun det, prøven bruger: slut af med `paritet.py`. `JOBS=4` begrænser, hvor
mange der køres ad gangen.

Prøven melder det første trin, der afviger,
felterne for de lemminger, det gælder, de seneste tildelinger og hvad C64'en
mangler (`core_missing`). Efter sidste trin sammenlignes den faste jord og de
linkede objektposter også (hashen ser ingen af dem), og viftens styrke og lydene
trin for trin (`LYDE=1` tæller dem). Filer: `c64/build/paritet/bane<N>/`. Sæt `CYCLES_PER_PASS` op, hvis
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
cargo run --release -p l2-sim --example spil-loes -- --klik c64/build/spil 60 21 22   # find løsninger, et klik kan give (sekunder, baner)
python3 c64/test/loesninger.py 21 22             # samme løsninger, trin for trin mod kernen
python3 c64/test/spil.py --jobs 4 21 22          # gennem menuerne, klik, resultat, medalje, gemt fil
python3 c64/test/demo.py                         # alle demoer i spillet mod pc'en; --samlet, --taster
python3 c64/test/lang.py --runder 30 --jobs 2    # på må og få: baneskift, genstart, gem og hent
python3 c64/test/afvist.py                       # et klik, kernen afviser, koster ingen evne
python3 c64/test/styring.py 11                   # sigte, taster, kant og pause, målt ved 1 MHz
```

Uden `--klik` leder `spil-loes` efter planer til demoen (`demo/`): de redder flest, men bruger også evner, et
rigtigt klik ikke kan ramme, og dur derfor ikke til `spil.py`.

Et nyt worktree mangler den ignorerede mappe `c64/build` (spildata; må aldrig i
git): lav den med `sh c64/alt.sh`.

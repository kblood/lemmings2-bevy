# M2/M3-spec: grafik, scrolling, evner og lyd paa C64

PLAN-C64 runde 76. Milepael M1 (walk-core med paritet) ligger i
c64/asm/ via worktree-gren t3/c64-walk-parity-m1. Næste milepæle:

## M2: skærm, scrolling og baner

1. **Grafik-kanal**: `crates/l2-data/examples/c64-art.rs` + `c64/gen.py`
   producerer alt tile-/sprite-materiale som .h/-data; 16 farvers
   reduktion sker i gen.py (VIC-article §3.7.3.4, OKLab-kvadreret
   afstand + pixel-frekvens-vægtning).
2. **Skærm**: 160×200 multicolour (4 farver pr. 8-pixels-celle, 16
   farver pr. frame dækket); enkelt bitmap-buffer + screen matrix;
   vandret scrolling i trin af 16 pixels (cellesteg, PLAN runde 19).
   Krav 63-ordlyg afventer brugerbekræftelse (160×200 multicolour).
3. **Scroll-mikrottest** (`c64/scroll.c`, parkeret): hang mellem
   reu_ok() og video_init()'s memsets skal diagnosticeres; mistanke:
   REU-timing eller crash paa $A000/BITMAP_B writes med BASIC ROM i.
   Genopliv naar M2 grafik lander.
4. **Baner 1-10**: Classic-stammen (style 0); levelblob via LZ77
   (crates/l2-data/src/lz.rs) og chunks.d64-transport er parkeret;
   produktion bruger den indlebede levelblob i REU (REU_BLOB).

## M3: evner og input

1. **Evner**: de otte classic-ids 0x11-0x16, 0x18, 0x33 gives een ad
   gangen med separat paritetstest (M1-kernen spejler kun walk/fald;
   skill-armene kommer i states_b-agtige grene i c64/asm/).
2. **Input**: tastatur + joystick port 2 med debounce (4 ens læsninger,
   PLAN runde 41); valg og tildeling af evner i pause/panel-UI.
3. **Verifikation**: kriterie 66/67 kan ikke køres headless i VICE;
   vejen er c64/ultimate-test.md (c64u machine input tap:joy2:...,
   press/release-all) paa den fysiske C64U.

## Lyd (kriterie 68)

- Egen SID-syntetiserer i c64/sound.s; trigger-punkterne i main.c
   (PLAN runde 35). Optagelse kan ikke køres headless i VICE;
   vejen er c64u streams paa Ultimate.

## Byggerækker

- c64/build.sh: assemblerer c64/asm/*.s (-Iasm) og linker dem;
  budget 57344 byte PRG haandhæves af build.sh.
- Fusion af Astra-worktree-grenen skeer naar M1-accept er opfyldt
  (grøn build.sh + gulv-paritet linje for linje).
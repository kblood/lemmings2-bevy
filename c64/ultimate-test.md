# Ultimate-test for kriterie 66/67/68 (PLAN-C64 runde 64)

Kilder: cybersorcerer/c64u README + skills/c64u-cli/references/commands.md
og ultimate64.com/Firmware (3.15+). Krav: C64 Ultimate/U64 med
firmware 1.2.0+ (C64U) hhv. 3.15+ (U64), network service aktiv.

## Input-injektion (kriterie 66/67)

Spillet læser tastaturmatrix og joystick port 2 ($DC00/$DC01), ikke
KERNAL-tastaturbufferen - derfor skal `machine input` bruges, ikke
`sendkey` (sendkey skriver PETSCII ind i $0277 og virker ikke på
matrix-læsning):

    c64u machine input tap:joy2:right          # et tryk
    c64u machine input press:joy2:up+fire      # holdt til release-all
    c64u machine input release-all
    c64u machine input tap:commodore+o         # taster som keystroke
    c64u machine input tap:run_stop            # bryder kørende BASIC

`press:joy2:...` skifter $DC00 fra $7F til fx $6E indtil
`release-all` - præcis den mekanisme spillet's debounce (4 ens læsninger)
ser som et rigtigt joysticktryk.

## Testsekvens for kriterie 66/67

1. `c64u runners run-prg build/l2c64.prg` (eller mount d64 + load).
2. Verificér title via video-tekst: `c64u machine read-mem` eller
   skærmlæsning over DMA (c64u kan læse skærmen som tekst).
3. `c64u machine input tap:joy2:fire` (START på port 2) -> vent ->
   læs skærmtekst: banelisten skal vises.
4. `tap:joy2:right`, `tap:joy2:fire`, `tap:joy2:up` (pause),
   `tap:joy2:down` (rest) -> verificér tilstandsskift via skærmtekst.
5. Tastatur: `c64u machine input tap:a` etc. skal give samme
   tilstandsskift som joystick (spillet mapper begge).

## Lyd (kriterie 68)

`c64u streams` (live audio stream) kan optage lyden som den spilles:
signal-testen af de fire lydeffekter og musikken kan derfor_gøres på
maskinen i stedet for i VICE (VICE-headless kan ikke optage lyd her).

## Config (l2c64.cfg)

Per-title .cfg er en menu-ekспорт på enheden (F1 -> Configuration ->
Save to File); `c64u config export/restore/import` er backup af hele
enhedsconfigen, ikke per-title-filen. procedurer i c64/l2c64.cfg.
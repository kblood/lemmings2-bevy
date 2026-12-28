# Mål for C64-udgaven

Ønsket 28/12 2026, i denne rækkefølge.

1. **Få det igangværende til at virke:** Lemmings 2's musik i rigtigt tempo, mus, og på C64
   Ultimate ét sted at starte, som selv sætter REU, Command Interface og turbo og henter filerne.
2. **Menuen og kortet fra Lemmings 2: The Tribes**, med medaljerne/talismanen, der samles på tværs
   af alle stammerne. PC-udgaven har dem (`crates/l2-app`: `front.rs`, `menus.rs`, `save.rs`);
   Lavet 28/12 2026 i VICE (se LAGRING.md, "Menuerne"); ikke prøvet på en C64 Ultimate.
3. **Alle de andre stammer** kan spilles, med deres musik. Gerne fordelt på en agent pr. stamme.
4. **Introen**, helst også, men til sidst. PC-udgaven har den heller ikke.

## Før stammerne kan deles ud på agenter

Kernen i `asm/` kan kun de otte Classic-evner og banebredden 82. Uden fælles grundlag retter alle
agenter i de samme filer. Først skal der derfor laves: evner slået op i en tabel, hver stammes evner
i egne filer (sandsynligvis hentet fra REU'en ved banestart, for der er ikke plads til alle 51),
vilkårlig banebredde, og paritetsprøven mod PC-udgaven pr. stamme.

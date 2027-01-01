# Løsninger til demoen

`<bane>.plan` (1-120) er vores egne løsninger, fundet af `crates/l2-sim/examples/spil-loes.rs`. De spilles af
spillets demo på pc og C64 og gælder for en bane med 60 lemminger, normal fart og ingen mus.

    # bane 11: 15/60 reddet, Bronze       kommentar
    #slut 1605                            trinnet, demoen kan slutte i (lidt efter den sidste reddede)
    222 14 0                              trin, evne (hex), lemmingens nummer (fra 0)

Højst 60 linjer, i stigende trin. Trinnene tælles fra 0, og evnen gives, lige efter at trinnet er regnet,
som i `play` i spil-loes.rs. En bane uden fil har ingen demo endnu.

Prøv en: `cargo run --release --example spil-loes -- --tjek 11 demo/11.plan`, med en figur (fx 3) som billedet følger: `--tjek 11 demo/11.plan 60 3`, eller dem alle, også formen:
`cargo run --release --example spil-loes -- --tjek-alle demo`.

Led efter bedre: `TRAADE=14 cargo run --release --example spil-loes -- demo 120 34 44 51` bruger 120 sekunder på hver
bane og 14 kerner i alt. En plan skiftes kun ud med en, der redder flere, eller lige så mange med færre evner eller
hurtigere. Et andet FROE (et tal) giver en anden søgning.

Til C64 lægges de i banernes filer: kør `c64/build.sh` og `c64/pack.py` igen efter en ændring, og prøv dem med
`python3 c64/test/demo.py BANE`.

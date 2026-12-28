# Opgave: hovedmenuen til Commodore 64

Mappen `c64/build/kunstpakke/` (ikke i git: originalgrafik) har `original.png` (pc'ens menu, maalet),
`nuvaerende.png` (vores automatiske omregning, udgangspunktet) og `palette.txt` (de 16 farver).
Lav `forslag.png`, som ser saa godt ud som muligt inden for reglerne.

## Hardwaren (multicolour-bitmap)
- 160x200 **brede** punkter. Filen er 320x200, hvor punkterne er to og to ens vandret.
- Kun de 16 farver i `palette.txt`, praecist de vaerdier. Ingen udjaevning eller mellemtoner.
- Billedet deles i 40x25 celler. En celle er 4 brede punkter x 8 linjer (8x8 i filen).
- Een baggrundsfarve er faelles for **hele** billedet. Hver celle maa derudover bruge 3 farver.
  En fjerde farve i en celle er umulig, ikke bare grim.

## Saadan arbejdes der
- Ret i punkterne med et program (fx Python med Pillow), startende fra `nuvaerende.png`.
  En billedgenerator kan ikke holde reglerne; brug den hoejst som forlaeg.
- Celle for celle: vaelg de 3 farver efter, hvad der baerer formen (omrids og bogstaver foer
  skygger). Lad nabooceller dele farver, saa overgange ikke bliver til firkanter.
- Skakbraetsmoenster kun i store rolige flader, aldrig i bogstaver eller omrids.
- Halv vandret oploesning: tynde lodrette streger skal vaere mindst eet bredt punkt.
- Knapperne (MAP, PLAY, LOAD, XXXX, PRACTICE, SAVE) skal blive, hvor de er: klik regnes efter stedet.
- Kontrollér hver runde med `python3 c64/tjek-kunst.py c64/build/kunstpakke/forslag.png
  c64/build/kunstpakke/palette.txt` (0 fejl), og se selv paa billedet ved siden af originalen.

Aflevér `forslag.png`, scriptet og tre linjer om, hvad der blev bedre og hvad ikke.

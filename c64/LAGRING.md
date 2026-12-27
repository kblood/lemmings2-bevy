# Lagring på C64 Ultimate: mulighederne

Slået op i dokumentationen 27/12 2026. Intet af det med Command Interface er prøvet på vores maskine
(firmware 1.2.1; dokumentationen siger ikke, hvilken version kommandoerne kræver).

## Datamængde (målt)

100 eksporterede banebilleder (`c64/build/reu0..99.reu`, hvert 512 KB med huller):

| | Størrelse |
|---|---|
| Brugte 1 KB-blokke i alt | 12,5 MB |
| Pr. bane, forskelligt fra bane til bane | ca. 150 KB |
| Hele billeder RLE-pakket (gen-rle.py) | 6,6 MB |
| Hele billeder, zlib / LZMA (målestok på pc) | 2,4 / 1,7 MB |

Den tidligere disk-loader er fjernet 27/12: den hentede kun 85 KB pr. bane, og ved banestart ødelagde
den banedata i REU'en (alle 10 baner tabte i den automatiske gennemspilning).

## Muligheder

| Mulighed | Plads | For | Imod |
|---|---|---|---|
| REU-fil på SD/USB, hentet af spillet (Command Interface) | 16 MB REU | Hurtig, uden om seriel bus, ingen disk | Kun Ultimate; ikke i VICE; ikke prøvet |
| REU-fil lagt ind fra menuen (REU Preload) | 16 MB REU | Ingen load-kode | Manuelt; hvornår den anvendes er ikke dokumenteret |
| Filer på FAT via Software IEC | hele kortet (mange GB) | Almindelig LOAD; har også DMA-load via Command Interface | Kun Ultimate; fart ikke oplyst |
| D64 (170 KB) / D71 (340 KB) / D81 (800 KB) | lille | Virker på rigtig C64 og i VICE | Ca. 400 byte/s; rummer ikke 100 baner |
| DNP (CMD native, op til 16 MB) | stor | Stor mappe-struktur | Ultimate emulerer kun 1541/1571/1581 som drev. DNP kan læses som filsystem; om Software IEC kan bruge den, står ikke |
| Cartridge `.crt` | op til 4 MB (fra 1.2.0; EasyFlash 1 MB) | Selvstartende; pakkede baner kan formentlig være der | Uafprøvet hvilke typer der når 4 MB; kræver udpakker på 6502; type 85 afvist på 1.2.1 |

## Anbefaling: REU + FAT

1. Én pakkefil på SD/USB med fælles data og alle baner, tæt pakket.
2. Spillet åbner den og lader Ultimate hente den ind i REU'en (`$01 $02` åbn, `$01 $21` load til REU,
   med REU-adresse og længde). Alternativ for en hel REU-fil: `$04 $08 <filnavn>`.
3. Ved banestart kopieres banens ca. 150 KB på plads via C64-RAM (REU kan ikke kopiere internt);
   anslået 0,3 sekunder.
4. Senere: gemte spil skrives til samme SD/USB.

## Kilder

- https://1541u-documentation.readthedocs.io/en/latest/uci/ultimate_dos_target.html
- https://1541u-documentation.readthedocs.io/en/latest/uci/control_target.html
- https://1541u-documentation.readthedocs.io/en/latest/uci/software_iec_target.html
- https://1541u-documentation.readthedocs.io/en/latest/howto/mm_drive.html
- https://1541u-documentation.readthedocs.io/en/latest/howto/cartridges.html
- https://1541u-documentation.readthedocs.io/en/latest/quick_guide.html
- https://downloads.commodore-international.com/documentation/changelog-1.2.1.txt

Det samme i bredere form til andre spil: `bevy-retro/docs/C64-STORAGE.md`.

# Interface font

Relay's interface text is set in **IBM Plex Sans** (Regular and SemiBold), copyright 2017 IBM Corp. with Reserved Font Name "Plex", licensed under the SIL Open Font License 1.1. Full license: `LICENSE-IBM-Plex.txt`.

The two files are the unmodified `IBMPlexSans-Regular.ttf` and `IBMPlexSans-SemiBold.ttf` (version 3.006) from https://github.com/IBM/plex , `packages/plex-sans/fonts/complete/ttf`.

It is the typeface Fluxer ships as "Fluxer Sans". Segoe UI from Windows stays as the fallback for characters Plex Sans does not have.

# Interface icons

The icons in buttons and lists are glyphs from **Phosphor Icons** (regular weight), copyright 2020-2021 Phosphor Icons, MIT. Full license: `LICENSE-Phosphor.txt`.

`Phosphor.ttf` is the unmodified `src/regular/Phosphor.ttf` from the npm package `@phosphor-icons/web` 2.1.2 (https://github.com/phosphor-icons/web). Fluxer uses the same icon set. The code points Relay uses are listed in `icon_glyph` in `src/app.rs`.

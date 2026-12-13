---
type: Data Source
title: Name sources and merge rules
description: Where Colorpedia's color names come from and how tools/colorpedia.py import merges them into colors.json.
resource: https://github.com/fhkit/colorpedia.org/tree/main/data/sources
tags: [data, sources, provenance, import]
generated: { by: "claude-code/agent", at: "2026-09-29T21:00:00Z" }
status: stable
sources:
  - id: en-wiki
    resource: https://en.wikipedia.org/wiki/List_of_colors:_A%E2%80%93F
    title: "Wikipedia: List of colors (A–F, G–M, N–Z)"
  - id: ja-wiki
    resource: https://en.wikipedia.org/wiki/Traditional_colors_of_Japan
    title: "Wikipedia: Traditional colors of Japan"
  - id: ral-wiki
    resource: https://de.wikipedia.org/wiki/RAL-Farbe
    title: "Wikipedia (de): RAL-Farbe"
  - id: crayola
    resource: https://en.wikipedia.org/wiki/List_of_Crayola_crayon_colors
    title: "Wikipedia: List of Crayola crayon colors"
  - id: xkcd
    resource: https://xkcd.com/color/rgb.txt
    title: "xkcd color survey (CC0)"
  - id: jis
    resource: https://ja.wikipedia.org/wiki/JIS慣用色名
    title: "Wikipedia (ja): JIS慣用色名 (JIS Z 8102)"
  - id: ja-list
    resource: https://ja.wikipedia.org/wiki/日本の色の一覧
    title: "Wikipedia (ja): 日本の色の一覧"
  - id: de-articles
    resource: https://de.wikipedia.org/wiki/Vorlage:Farben_im_Farbkreis
    title: "Wikipedia (de): color articles and Farben im Farbkreis"
  - id: css4
    resource: https://www.w3.org/TR/css-color-4/#named-colors
    title: "W3C: CSS Color Module Level 4, named colors"
  - id: x11
    resource: https://gitlab.freedesktop.org/xorg/app/rgb/-/raw/master/rgb.txt
    title: "X.Org: rgb.txt"
  - id: kelly1958
    resource: https://nvlpubs.nist.gov/nistpubs/jres/61/jresv61n5p427_A1b.pdf
    title: "Kelly (1958): Central notations for the revised ISCC-NBS color-name blocks"
  - id: pantone-coty
    resource: https://en.wikipedia.org/wiki/Pantone#Color_of_the_Year
    title: "Wikipedia: Pantone Color of the Year"
  - id: en-shades
    resource: https://en.wikipedia.org/wiki/Shades_of_red
    title: "Wikipedia: Shades of … and single-color articles"
---
# Sources in the original data (before 2026-09)
The provenance of the original 971 colors is not recorded. From their shape they are:
* **English**: CamelCase keys of an older Wikipedia-derived color list plus CSS/X11 names (`MintCream`, `KUCrimson`).
* **German**: CSS names translated into German (`Blütenweiß`), RAL Classic names (`Currygelb`, `Weißaluminium`),
  paint marketing names (`Stilles Wasser`, `Wanderlust`) and many automatic translations of the English names
  (see [/data/known-issues.md](/data/known-issues.md)).
* **Brand**: hand-collected brand colors (Google, Microsoft, Spotify, Visa, …) and EN 12368 traffic-light colors.

# Sources added in 2026-09 (`data/sources/*.json`)
| File | Language | Entries | Content |
|---|---|---|---|
| `en_wikipedia_list_of_colors.json` | en | 913 | Every row of the three "List of colors" pages[^en-wiki] (plus Moccasin, whose row has no hex template). |
| `ja_wikipedia_traditional_colors.json` | ja | 228 | Kanji name, romaji, English meaning and hex of the traditional colors of Japan[^ja-wiki]. |
| `de_wikipedia_ral_classic.json` | de | 213 | RAL Classic number, German name and sRGB approximation[^ral-wiki]. |
| `de_wikipedia_color_articles.json` | de | 87 | Hand-curated `{{Farbmuster}}`/`{{Coltit}}` samples from German color articles (Rot, Grün, Blau, Braun, Violett, Türkis, Umbra, …) and the "Farben im Farbkreis" table[^de-articles]. Descriptive labels ("Webfarbe Cyan") and bare base words are left out. |
| `en_wikipedia_crayola_crayon_colors.json` | en | 397 | Standard and specialty Crayola crayons[^crayola]. |
| `en_xkcd_color_survey.json` | en | 914 | The xkcd color survey names[^xkcd], public domain. 35 crude names (containing shit, puke, vomit, poo, snot, barf, piss, ugly, …) are left out; names are stored in Title Case. |
| `ja_jis_z8102_color_names.json` | ja | 267 | The JIS Z 8102 standard color names (慣用色名) in their official spelling (e.g. とき色, パンジー)[^jis]. |
| `ja_wikipedia_list_of_japanese_colors.json` | ja | 240 | Japanese Wikipedia's list of Japanese colors, with kana readings[^ja-list]. |

Each file has the form `{ "source", "license", "retrieved", "lang", "colors": [ {"hex", "name", …} ] }`.
Extra keys: `romaji` and `meaning` (ja), `code` (RAL, ISCC-NBS, Pantone), `page`/`article` (the article a sample
came from), `keyword` (CSS), `munsell` and `gamut_mapped` (ISCC-NBS), `year` (Pantone). The import reads only
`hex`, `name`, `romaji` and `code`; the other keys are provenance (the API also uses `keyword`).

**Romaji.** Where a source gives no romaji, it is generated from the kana spelling or the kana reading
(modified Hepburn, long vowels with macrons, `-iro` hyphenated for names ending in 色; loanwords are written
as one word, e.g. オリエンタルブルー → Orientaruburū). About 25 readings missing from the sources were added by hand.
When a source gives two readings (かちいろ/かついろ) the first is used.
Wikipedia text is CC BY-SA 4.0. RAL is a trademark of RAL gGmbH; RAL colors are defined by physical samples,
so every hex value is an approximation.

# Merge rules (`python3 tools/colorpedia.py import`)
1. Files are processed in alphabetical order; entries in file order.
2. The key is the lowercase hex. A hex that does not exist yet becomes a new color.
3. **A name is added only if no color already has that name in the same language** (compared case-, space-,
   punctuation- and accent-insensitively). The existing color keeps the name. In 2026-09 this skipped 52 English
   names (e.g. Wikipedia's Champagne `#f7e7ce`; Champagne stays on `#fad6a5`) and 154 RAL names already present
   under another RAL approximation.
4. Japanese names also append their romaji to `names_ja_romaji`; RAL names append their number to `codes`.
5. German adjective-only names (`Dunkel`, `Tief`, `Mittel`, `Satt`, `Blass`, `Kräftig`, `Leuchtend`, `Hell`)
   are removed.
6. Every color's `family` is recomputed by the [family rule](/data/families.md), and `meta` is recounted.
7. Running import twice is harmless: it is idempotent.

Results:
* First 2026-09 import (Wikipedia list of colors, traditional colors of Japan, RAL): 737 names added,
  645 new colors, 971 → 1616 colors.
* Second 2026-09 import (Crayola, xkcd, JIS, Japanese list, German articles): 1095 names added, 1001 new colors,
  1616 → **2617 colors** (1748 with English, 760 with German, 526 with Japanese, 60 with brand names).

# Sources added in 2026-12
An audit compared every source with its upstream page as of 2026-12-13 and looked for well-known color-name
standards that were not covered yet. The existing files were complete except two rows of the English list
(Argentinian Blue and Banana yellow; Banana yellow is skipped by rule 3 because xkcd's banana yellow came first).

| File | Language | Entries | Content |
|---|---|---|---|
| `en_w3c_css_color_4_named_colors.json` | en | 148 | All CSS named colors[^css4], in CamelCase (`DarkSlateGrey`), with the CSS `keyword`. A CSS color whose name means another color in colorpedia gets ` (web)` (`Sienna (web)` `#a0522d`; Wikipedia's Sienna is `#882d17`) unless the hex already has such a name (`Gray (web)`). |
| `en_xorg_x11_rgb_txt.json` | en | 19 | X11 names[^x11] that CSS does not have with the same value: `LightGoldenrod`, `LightSlateBlue`, `VioletRed (X11)`, `X11Gray`, `WebGray`, … |
| `en_iscc_nbs_centroids.json` | en | 267 | The 267 ISCC-NBS color names (`Vivid Red (ISCC-NBS)`), the US standard color-name system, with the block number as code and the Munsell centroid as `munsell`. Defined in Munsell, **not in RGB**: converted here (below). |
| `en_pantone_color_of_the_year.json` | en | 30 | Pantone Color of the Year 2000–2027[^pantone-coty] with the Pantone code (`Pantone 19-4052`) and `year`. Names that mean another color get ` (Pantone)` (Cerulean, Turquoise, Emerald, Rose Quartz). |
| `en_wikipedia_color_articles.json` | en | 128 | Infobox colors of the 16 "Shades of …" articles and 22 single-color articles (Amber, Gold, Navy blue, Sienna, …)[^en-shades] whose names were missing, with the `article`. |
| `de_wikipedia_ral_special.json` | de | 7 | RAL colors outside the Classic tables: the Bundeswehr camouflage colors (RAL F9: Bronzegrün, Lederbraun, Teerschwarz, Lehmbeige, Helloliv, Tarngrau) and RAL 9020[^ral-wiki]. |

**Left out on purpose** (so the user can decide differently later):
* the 519 numbered X11 variants (`SteelBlue3`, `gray37`): shade steps, not names;
* the 35 crude xkcd names (as before);
* Wikipedia labels that only restate a name the same hex already has (`Red (RGB)`, `Gray/Grey`, `Zaffer`,
  `Ochre (Ocher)`, `Shocking Pink (Crayola), formerly known as Ultra Pink`), grey/gray spelling variants of an
  existing name (`Davy's gray`, `Cool gray`), web-safe approximations (`Scarlet (Websafe)`), xkcd duplicates
  (`Steel blue (xkcd)`), one nail-polish product name (`Luis Lemon`) and the Wikipedia copies of Pantone colors;
* name lists that are proprietary (Pantone, RAL Design, NCS, paint makers), have no names (Federal Standard 595,
  NCS notations) or have no free sRGB data (Ridgway 1912, Werner 1821, Maerz & Paul 1930);
* languages other than en/de/ja.

## ISCC-NBS: from Munsell to sRGB
ISCC-NBS names are defined as blocks of Munsell space; the representative color of each block is its centroid,
published by Kelly in 1958[^kelly1958] as a Munsell notation (Table 1). The 267 notations were transcribed from the
scanned table (each OCR doubt checked against the page image). Then, with colour-science 0.4.7:
1. Munsell renotation → CIE xyY (Illuminant C, 2° observer; value scale ASTM D1535). A few vivid centroids lie
   beyond the renotation data; their chroma is lowered in 0.1 steps until it can be interpolated (they are far
   outside sRGB, so step 4 decides their value anyway);
2. Bradford chromatic adaptation C → D65;
3. XYZ → linear sRGB → sRGB;
4. 62 centroids lie outside sRGB (mostly vivid and strong colors). They are brought in with the CSS Color 4
   gamut-mapping algorithm (reduce OKLCh chroma at constant lightness and hue until the clipped color is within
   ΔEOK 0.02) and carry `"gamut_mapped": true`.
5. Round to 8-bit hex. Three near-blacks (Reddish, Olive and Greenish Black) round to the same `#1a1a1a`;
   all three names sit on it.

To reproduce or re-check every hex from its notation (needs `pip install colour-science==0.4.7 numpy scipy`;
the main tool stays standard-library only):
```
python3 tools/munsell_srgb.py data/sources/en_iscc_nbs_centroids.json          # 0 difference(s)
python3 tools/munsell_srgb.py --write data/sources/en_iscc_nbs_centroids.json  # after changing a notation
```

Cross-checks: the notations agree with the centroid table of the R package munsellinterpol; the pipeline
reproduces exactly the hex values ja.wikipedia gives for the JIS Z 8102 neutrals (N 1 … N 9.5); against
Jaffer and Foster's older sRGB table of the same centroids the median CIEDE2000 difference is 1.7 (90 % below 6.2).
Most large differences are out-of-gamut colors, where any sRGB value is a compromise; the rest are rows where
that table contradicts the notation (block 170, deep greenish blue `4.5B 2.5/9.0`, has value 2.5, i.e. L\* ≈ 25,
but is `#2e8495` there, L\* ≈ 51).

Results of the 2026-12 import: 457 names added, 427 new colors, 2617 → **3044 colors** (2172 with English,
767 with German, 526 with Japanese, 60 with brand names).

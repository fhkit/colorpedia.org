# Log

## 2026-12-13
* New: the colorpedia API in `api/`, a GraphQL service on the Rust layer of Aosabi 0.1.1 (from GitHub, pull
  request netsnek/aosabi#1) that names any color: exact names, the nearest named colors by CIEDE2000, every
  CSS color syntax including wide-gamut colors, filters by language, standard and family, search and paging.
  `/graphql` is its only route. Its data is `api/src/colors.tsv`, which `tools/colorpedia.py build` writes and
  `check` guards. CI: `.github/workflows/api.yml`. See [/api/service.md](/api/service.md) and
  [/howto/run-and-deploy-api.md](/howto/run-and-deploy-api.md).
* `check` now fails on an empty name or wiki markup in a name; citation markup that had leaked into Japanese
  romaji (`Messhi<ref>…`) was removed.
* Made the source public: the site files as served on colorpedia.org are in the GitHub repository.
* Audit of missing names: every source was compared with its upstream page, and well-known standards were checked.
  New sources: CSS Color 4 named colors, X11 `rgb.txt`, the 267 ISCC-NBS centroids (Munsell, converted to sRGB),
  Pantone Color of the Year 2000–2027, curated names from 38 English Wikipedia color articles and 7 RAL special
  colors; plus Argentinian Blue from the English list. 457 names, 427 new colors, 3044 in total.
  Details and what was left out: [/data/sources.md](/data/sources.md).
* The app no longer lowercases long acronyms in names (`(ISCC-NBS)`, `UNESCO`, `(SAE/ECE)` instead of `(Iscc-nbs)`).

## 2026-09-30
* The map is now four saturation plates (Vivid, Strong, Soft, Muted & greys), each its own hex wheel, switched
  with tabs. Rule and rejected alternatives: [/map/layout-rules.md](/map/layout-rules.md).
* New 3D view (`plates3d.js`): the same plates stacked in 3D; the Pages workflow publishes the file.

## 2026-09-29
* Second import: Crayola crayons, xkcd color survey, JIS Z 8102 names, Japanese Wikipedia's list of Japanese colors
  and German color-article samples; 1001 new colors, 2617 in total.
* Added a GitHub Pages workflow (`.github/workflows/pages.yml`): runs `check`, then publishes the site and `okf/`.
* Created the bundle from the live site as downloaded on this date (971 colors).
* Audited the hand-maintained SVG map and `colors.json`; findings are in [/map/audit-2026-09.md](/map/audit-2026-09.md) and [/data/known-issues.md](/data/known-issues.md).
* Replaced the hand-maintained map with a generated one (`tools/colorpedia.py`) and documented the rules in [/map/layout-rules.md](/map/layout-rules.md).
* Added 645 colors (English Wikipedia list of colors, traditional colors of Japan, missing RAL Classic names): 1616 colors in total.

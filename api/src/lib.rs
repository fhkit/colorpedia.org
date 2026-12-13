//! The colorpedia API: the name of any color, in English, German and Japanese, from the 3000+
//! named colors of colorpedia.org. A GraphQL service on the Rust layer of Aosabi.
//!
//! The one question it answers is `name(color: ...)`: give it a color in any CSS syntax and it
//! answers the name colorpedia has for exactly that color, or the nearest named color by the
//! CIEDE2000 difference. `nearest`, `color`, `search`, `colors` and `stats` read the same data.

mod color;
mod data;

use aosabi::{
    BodyLimitOptions, CorsOptions, CorsOrigin, MaskedErrors, body_limit, compress, cors, prelude::*,
};

use crate::data::{DATA, Entry, FamilyKey, Lang, PlateKey};

/// A family of colors, as the sidebar of colorpedia.org groups them.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// White, greys and black, and colors with almost no chroma.
    Neutrals,
    /// Reds.
    Reds,
    /// Oranges.
    Oranges,
    /// Yellows.
    Yellows,
    /// Greens.
    Greens,
    /// Blues.
    Blues,
    /// Purples and violets.
    Purples,
    /// Pinks and magentas.
    Pinks,
    /// Browns: dark oranges and yellows.
    Browns,
}

/// The saturation plate of the color map of colorpedia.org a color sits on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Plate {
    /// The most saturated colors.
    Vivid,
    /// Strong colors.
    Strong,
    /// Soft colors.
    Soft,
    /// Muted colors and the greys.
    Muted,
}

/// A language of the names.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Language {
    /// English.
    En,
    /// German.
    De,
    /// Japanese.
    Ja,
    /// Brand names, such as Google Blue.
    Brand,
}

/// A color-name standard whose colors colorpedia marks with a code or a keyword.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Standard {
    /// The 148 named colors of CSS (W3C CSS Color Module Level 4).
    Css,
    /// The 267 ISCC-NBS color names (Munsell centroids converted to sRGB).
    IsccNbs,
    /// RAL colors (sRGB approximations).
    Ral,
    /// The Pantone Colors of the Year.
    Pantone,
}

/// The names of a color in every language, as colorpedia.org shows them.
pub struct Names {
    /// English names.
    pub en: Vec<String>,
    /// German names.
    pub de: Vec<String>,
    /// Japanese names, in kanji or kana.
    pub ja: Vec<String>,
    /// The Hepburn romanization of each Japanese name, in the same order.
    pub ja_romaji: Vec<String>,
    /// Brand names.
    pub brand: Vec<String>,
}

/// A color in sRGB, each channel 0 to 255.
pub struct Rgb {
    /// Red.
    pub r: i32,
    /// Green.
    pub g: i32,
    /// Blue.
    pub b: i32,
}

/// A color in HSL.
pub struct Hsl {
    /// Hue in degrees, 0 to 360.
    pub h: f64,
    /// Saturation in percent.
    pub s: f64,
    /// Lightness in percent.
    pub l: f64,
}

/// A color in CIELAB, with the D65 white.
pub struct Lab {
    /// Lightness, 0 to 100.
    pub l: f64,
    /// Green (negative) to red (positive).
    pub a: f64,
    /// Blue (negative) to yellow (positive).
    pub b: f64,
}

/// A color in OKLCH.
pub struct Oklch {
    /// Lightness, 0 to 1.
    pub l: f64,
    /// Chroma, 0 to about 0.37 in sRGB.
    pub c: f64,
    /// Hue in degrees, 0 to 360.
    pub h: f64,
}

/// A named color of colorpedia: one sRGB value with all its names.
pub struct Color {
    /// The color as `#rrggbb`, the key of colorpedia.
    pub hex: String,
    /// The main name: the English name that is a CSS keyword of the color, else the first English
    /// name, else the first German, Japanese or brand name.
    pub name: String,
    /// All names, by language.
    pub names: Names,
    /// The family the sidebar of colorpedia.org lists the color under.
    pub family: Family,
    /// The saturation plate of the map the color sits on.
    pub plate: Plate,
    /// Catalogue codes: RAL numbers, ISCC-NBS block numbers and Pantone numbers.
    pub codes: Vec<String>,
    /// The CSS color keywords of exactly this color.
    pub css: Vec<String>,
    /// The color in sRGB.
    pub rgb: Rgb,
    /// The color in HSL.
    pub hsl: Hsl,
    /// The color in CIELAB.
    pub lab: Lab,
    /// The color in OKLCH.
    pub oklch: Oklch,
}

/// A named color near the color asked about.
pub struct Match {
    /// The name of the color in the language asked for, else its main name.
    pub name: String,
    /// The named color.
    pub color: Color,
    /// The CIEDE2000 difference to the color asked about. 0 is the same color, below 1 the
    /// difference is invisible, and about 2.3 is just noticeable.
    pub distance: f64,
}

/// The answer to "what is this color called?".
pub struct Naming {
    /// The color asked about, as `#rrggbb`. A color outside sRGB is gamut-mapped into it as CSS
    /// Color 4 maps colors; `distance` and the names are measured from the color itself.
    pub hex: String,
    /// Whether the color asked about lies inside sRGB.
    pub in_gamut: bool,
    /// Whether colorpedia names exactly this color (in the language asked for).
    pub exact: bool,
    /// The name: of the color itself where `exact` is true, else of the nearest named color.
    pub name: String,
    /// The language of `name`.
    pub language: Language,
    /// The code of the named color in the standard asked for, such as `RAL 9005`, or null.
    pub code: Option<String>,
    /// The CIEDE2000 difference between the color asked about and the named color.
    pub distance: f64,
    /// The named color: the color itself where `exact` is true, else the nearest one.
    pub color: Color,
    /// Further named colors near the color asked about, nearest first.
    pub alternatives: Vec<Match>,
}

/// One page of colors.
pub struct ColorPage {
    /// How many colors match the filters.
    pub total: i32,
    /// The colors of this page, lightest first.
    pub items: Vec<Color>,
}

/// How many colors one family has.
pub struct FamilyCount {
    /// The family.
    pub family: Family,
    /// Its number of colors.
    pub colors: i32,
}

/// The size of the data.
pub struct Stats {
    /// Named colors, one per sRGB value.
    pub colors: i32,
    /// Names in all languages together.
    pub names: i32,
    /// Colors with an English name.
    pub english: i32,
    /// Colors with a German name.
    pub german: i32,
    /// Colors with a Japanese name.
    pub japanese: i32,
    /// Colors with a brand name.
    pub brand: i32,
    /// Colors per family.
    pub families: Vec<FamilyCount>,
}

/// The queries of the colorpedia API.
pub struct Query;

impl Query {
    /// Names a color: the name colorpedia has for exactly this color, or else the name of the
    /// nearest named color, with how far it is and the next nearest colors.
    ///
    /// @param color The color: a hex value such as `#ff8493` or `ff8493`, a CSS color such as `rgb(255 132 147)`, `hsl(353 100% 76%)`, `lab(70 50 15)`, `oklch(0.75 0.15 10)` or `color(display-p3 1 0.5 0.6)`, a CSS keyword such as `rebeccapurple`, or a name colorpedia has, such as `Teerschwarz`, `RAL 9005` or `紅梅色`.
    /// @param language Name the color in this language: only colors with a name in it count.
    /// @param standard Only colors of this standard count, such as CSS keywords or RAL colors.
    /// @param alternatives How many further near colors to list, 0 to 50; 5 when left out.
    pub fn name(
        &self,
        color: String,
        language: Option<Language>,
        standard: Option<Standard>,
        alternatives: Option<i32>,
    ) -> Result<Naming> {
        let more = limit(alternatives, 5, 0, 50, "alternatives")?;
        let wanted = resolve(&color)?;
        let filter = Filter {
            language,
            standard,
            family: None,
        };
        let ranked = rank(&wanted, &filter, more + 1);
        let Some((best, distance)) = ranked.first() else {
            return Err(bad_input(
                "language",
                "No color matches these filters.",
                &color,
            ));
        };
        let exact = wanted.in_gamut && best.rgb == wanted.rgb;
        let lang = name_language(best, language);
        Ok(Naming {
            hex: color::hex(wanted.rgb),
            in_gamut: wanted.in_gamut,
            exact,
            name: name_in(best, lang, standard),
            language: language_of(lang),
            code: standard.and_then(|s| code_of(best, s)),
            distance: round(if exact { 0.0 } else { *distance }, 3),
            color: color_of(best),
            alternatives: ranked[1..]
                .iter()
                .map(|(e, d)| match_of(e, *d, language, standard))
                .collect(),
        })
    }

    /// The named colors nearest to a color, nearest first.
    ///
    /// @param color The color, in any syntax `name` reads.
    /// @param limit How many colors to list, 1 to 100; 10 when left out.
    /// @param language Only colors with a name in this language.
    /// @param standard Only colors of this standard.
    /// @param family Only colors of this family.
    pub fn nearest(
        &self,
        color: String,
        limit: Option<i32>,
        language: Option<Language>,
        standard: Option<Standard>,
        family: Option<Family>,
    ) -> Result<Vec<Match>> {
        let count = self::limit(limit, 10, 1, 100, "limit")?;
        let wanted = resolve(&color)?;
        let filter = Filter {
            language,
            standard,
            family,
        };
        Ok(rank(&wanted, &filter, count)
            .into_iter()
            .map(|(e, d)| match_of(e, d, language, standard))
            .collect())
    }

    /// The named color with exactly this value, or null where colorpedia has no name for it.
    ///
    /// @param hex The color as `#rrggbb` or `rrggbb` (3, 4 and 8 digits work as well).
    pub fn color(&self, hex: String) -> Result<Option<Color>> {
        let digits = hex.trim().trim_start_matches('#');
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(bad_input("hex", "Give a hex color such as #ff8493.", &hex));
        }
        let read = color::read(digits, |_| None).map_err(|why| bad_input("hex", &why, &hex))?;
        let color::Read::Color(lin) = read else {
            return Err(bad_input("hex", "Give a hex color such as #ff8493.", &hex));
        };
        Ok(DATA.by_rgb(color::to_rgb8(lin)).map(color_of))
    }

    /// Colors with a name, romaji, code or CSS keyword that contains the text. Case, accents,
    /// spaces, hyphens and the spelling grey or gray do not matter. Exact names come first, then
    /// names that start with the text, then the rest.
    ///
    /// @param text The text to look for, such as `coral`, `weiss`, `ral 60` or `ISCC-NBS`.
    /// @param language Only names in this language.
    /// @param limit How many colors to list, 1 to 100; 20 when left out.
    pub fn search(
        &self,
        text: String,
        language: Option<Language>,
        limit: Option<i32>,
    ) -> Result<Vec<Color>> {
        let count = self::limit(limit, 20, 1, 100, "limit")?;
        let key = data::search_key(&text);
        if key.is_empty() {
            return Err(bad_input("text", "Give a text to look for.", &text));
        }
        let mut found: Vec<(u8, usize)> = Vec::new();
        for (i, e) in DATA.entries.iter().enumerate() {
            let words: Vec<&String> = match language {
                Some(Language::En) => e.en.iter().collect(),
                Some(Language::De) => e.de.iter().collect(),
                Some(Language::Ja) => e.ja.iter().chain(&e.ja_romaji).collect(),
                Some(Language::Brand) => e.brand.iter().collect(),
                None => {
                    let names = e.en.iter().chain(&e.de).chain(&e.ja).chain(&e.ja_romaji);
                    names
                        .chain(&e.brand)
                        .chain(&e.codes)
                        .chain(&e.css)
                        .collect()
                }
            };
            let best = words
                .iter()
                .filter_map(|w| {
                    let k = data::search_key(w);
                    if k == key {
                        Some(0)
                    } else if k.starts_with(&key) {
                        Some(1)
                    } else if k.contains(&key) {
                        Some(2)
                    } else {
                        None
                    }
                })
                .min();
            if let Some(rank) = best {
                found.push((rank, i));
            }
        }
        found.sort_by_key(|&(rank, i)| (rank, i));
        Ok(found
            .into_iter()
            .take(count)
            .map(|(_, i)| color_of(&DATA.entries[i]))
            .collect())
    }

    /// Lists the colors, lightest first, one page at a time.
    ///
    /// @param family Only colors of this family.
    /// @param plate Only colors of this saturation plate.
    /// @param language Only colors with a name in this language.
    /// @param standard Only colors of this standard.
    /// @param offset How many matching colors to skip; 0 when left out.
    /// @param limit How many colors to list, 1 to 500; 50 when left out.
    pub fn colors(
        &self,
        family: Option<Family>,
        plate: Option<Plate>,
        language: Option<Language>,
        standard: Option<Standard>,
        offset: Option<i32>,
        limit: Option<i32>,
    ) -> Result<ColorPage> {
        let count = self::limit(limit, 50, 1, 500, "limit")?;
        let skip = self::limit(offset, 0, 0, i32::MAX, "offset")?;
        let filter = Filter {
            language,
            standard,
            family,
        };
        let matching: Vec<&Entry> = DATA
            .entries
            .iter()
            .filter(|e| filter.admits(e) && plate.is_none_or(|p| plate_key(p) == e.plate))
            .collect();
        Ok(ColorPage {
            total: count_i32(matching.len()),
            items: matching
                .into_iter()
                .skip(skip)
                .take(count)
                .map(color_of)
                .collect(),
        })
    }

    /// How many colors and names colorpedia has.
    pub fn stats(&self) -> Stats {
        let entries = &DATA.entries;
        let with =
            |lang: Lang| count_i32(entries.iter().filter(|e| !e.names(lang).is_empty()).count());
        let names: usize = entries
            .iter()
            .map(|e| e.en.len() + e.de.len() + e.ja.len() + e.brand.len())
            .sum();
        let families = [
            Family::Neutrals,
            Family::Reds,
            Family::Oranges,
            Family::Yellows,
            Family::Greens,
            Family::Blues,
            Family::Purples,
            Family::Pinks,
            Family::Browns,
        ];
        Stats {
            colors: count_i32(entries.len()),
            names: count_i32(names),
            english: with(Lang::En),
            german: with(Lang::De),
            japanese: with(Lang::Ja),
            brand: with(Lang::Brand),
            families: families
                .into_iter()
                .map(|family| FamilyCount {
                    family,
                    colors: count_i32(
                        entries
                            .iter()
                            .filter(|e| e.family == family_key(family))
                            .count(),
                    ),
                })
                .collect(),
        }
    }
}

/// The app: the queries, CORS for every site, and the hardening steps of Aosabi
/// (Documentation/guides/hardening.md of the Aosabi repository).
pub fn app() -> impl IntoApp {
    // Every site may read the answers: the API is public, read-only and uses no cookies, so the
    // answers carry `Access-Control-Allow-Origin: *` (and the hosted explorer of aosabi.org works).
    let public = cors(CorsOptions {
        origin: CorsOrigin::Any,
        ..CorsOptions::default()
    });
    // A GraphQL document of this API is small: 16 KiB of body and 2,000 tokens are plenty.
    let small_bodies = body_limit(BodyLimitOptions {
        max_size: 16 * 1024,
        ..BodyLimitOptions::default()
    });
    // A page of 500 colors with every field is about 140 KB of JSON, and deflate makes it a fifth.
    // Introspection stays on, its default: the schema of a public API is no secret, and clients
    // and the explorer read it.
    App::new()
        .query(Query)
        .middleware("/graphql", public)
        .middleware("/graphql", small_bodies)
        .middleware("/graphql", compress())
        .masked_errors(MaskedErrors::On)
        .max_tokens(2_000)
}

// --- Resolving and ranking -------------------------------------------------------------------------

/// The color asked about.
struct Wanted {
    /// The 8-bit sRGB value, gamut-mapped.
    rgb: [u8; 3],
    /// CIELAB (D65) of the color itself, also where it lies outside sRGB.
    lab: [f64; 3],
    in_gamut: bool,
}

/// Reads the color of an argument: CSS syntax first, then a name of colorpedia.
fn resolve(text: &str) -> Result<Wanted> {
    if text.trim().is_empty() {
        return Err(bad_input(
            "color",
            "Give a color, such as #ff8493 or rgb(255 132 147).",
            text,
        ));
    }
    let read = color::read(text, |keyword| DATA.css_keyword(keyword))
        .map_err(|why| bad_input("color", &why, text))?;
    let lin = match read {
        color::Read::Color(lin) => lin,
        color::Read::Unknown => match DATA.by_name(text) {
            Some(entry) => color::rgb8_to_linear(entry.rgb),
            None => {
                return Err(bad_input(
                    "color",
                    "This is no CSS color and no name colorpedia knows. Give a hex value such as \
                     #ff8493, a CSS color such as rgb(255 132 147), hsl(...), lab(...) or \
                     oklch(...), a CSS keyword, or a name such as Teerschwarz.",
                    text,
                ));
            }
        },
    };
    Ok(Wanted {
        rgb: color::to_rgb8(lin),
        lab: color::linear_to_lab(lin),
        in_gamut: color::in_gamut(lin),
    })
}

/// Which colors count.
struct Filter {
    language: Option<Language>,
    standard: Option<Standard>,
    family: Option<Family>,
}

impl Filter {
    fn admits(&self, e: &Entry) -> bool {
        self.language
            .is_none_or(|l| !e.names(lang_of(l)).is_empty())
            && self.standard.is_none_or(|s| belongs(e, s))
            && self.family.is_none_or(|f| family_key(f) == e.family)
    }
}

/// The `count` admitted colors nearest to `wanted`, with their CIEDE2000 differences. A color
/// with exactly the asked value comes first whatever the rounding of the difference.
fn rank<'a>(wanted: &Wanted, filter: &Filter, count: usize) -> Vec<(&'a Entry, f64)> {
    let mut all: Vec<(&Entry, f64)> = DATA
        .entries
        .iter()
        .filter(|e| filter.admits(e))
        .map(|e| {
            let d = if wanted.in_gamut && e.rgb == wanted.rgb {
                -1.0
            } else {
                color::ciede2000(wanted.lab, e.lab)
            };
            (e, d)
        })
        .collect();
    all.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.hex.cmp(&b.0.hex)));
    all.truncate(count);
    for item in &mut all {
        if item.1 < 0.0 {
            item.1 = color::ciede2000(wanted.lab, item.0.lab);
        }
    }
    all
}

fn belongs(e: &Entry, standard: Standard) -> bool {
    match standard {
        Standard::Css => !e.css.is_empty(),
        _ => code_of(e, standard).is_some(),
    }
}

/// The code of a color in a standard: its CSS keyword, ISCC-NBS block, RAL or Pantone number.
fn code_of(e: &Entry, standard: Standard) -> Option<String> {
    let prefix = match standard {
        Standard::Css => return e.css.first().cloned(),
        Standard::IsccNbs => "ISCC-NBS ",
        Standard::Ral => "RAL ",
        Standard::Pantone => "Pantone ",
    };
    e.codes.iter().find(|c| c.starts_with(prefix)).cloned()
}

/// The language the name of a color is given in: the one asked for, else the first it has.
fn name_language(e: &Entry, asked: Option<Language>) -> Lang {
    match asked {
        Some(l) => lang_of(l),
        None => [Lang::En, Lang::De, Lang::Ja, Lang::Brand]
            .into_iter()
            .find(|l| !e.names(*l).is_empty())
            .unwrap_or(Lang::En),
    }
}

/// The name of a color in a language, preferring the name of the standard asked for: the CSS
/// keyword, or the ISCC-NBS or Pantone name.
fn name_in(e: &Entry, lang: Lang, standard: Option<Standard>) -> String {
    let marked = |mark: &str| {
        e.en.iter()
            .find(|n| n.contains(mark))
            .map(|n| data::pretty(n))
    };
    let by_standard = match (standard, lang) {
        (Some(Standard::Css), Lang::En) => e.css.first().cloned(),
        (Some(Standard::IsccNbs), Lang::En) => marked("(ISCC-NBS)"),
        (Some(Standard::Pantone), Lang::En) => marked("(Pantone)"),
        _ => None,
    };
    by_standard
        .or_else(|| e.first_name(lang))
        .unwrap_or_else(|| e.main_name())
}

fn match_of(
    e: &Entry,
    distance: f64,
    language: Option<Language>,
    standard: Option<Standard>,
) -> Match {
    Match {
        name: name_in(e, name_language(e, language), standard),
        color: color_of(e),
        distance: round(distance, 3),
    }
}

// --- Building the answers --------------------------------------------------------------------------

fn color_of(e: &Entry) -> Color {
    let srgb = e.rgb.map(|c| f64::from(c) / 255.0);
    let [h, s, l] = color::rgb_to_hsl(srgb);
    let [ok_l, ok_a, ok_b] = color::linear_to_oklab(color::rgb8_to_linear(e.rgb));
    let (ok_c, ok_h) = color::polar(ok_a, ok_b);
    Color {
        hex: e.hex.clone(),
        name: e.main_name(),
        names: Names {
            en: e.display_names(Lang::En),
            de: e.display_names(Lang::De),
            ja: e.display_names(Lang::Ja),
            ja_romaji: e.ja_romaji.clone(),
            brand: e.display_names(Lang::Brand),
        },
        family: family_of(e.family),
        plate: plate_of(e.plate),
        codes: e.codes.clone(),
        css: e.css.clone(),
        rgb: Rgb {
            r: i32::from(e.rgb[0]),
            g: i32::from(e.rgb[1]),
            b: i32::from(e.rgb[2]),
        },
        hsl: Hsl {
            h: round(h, 1),
            s: round(s * 100.0, 1),
            l: round(l * 100.0, 1),
        },
        lab: Lab {
            l: round(e.lab[0], 2),
            a: round(e.lab[1], 2),
            b: round(e.lab[2], 2),
        },
        oklch: Oklch {
            l: round(ok_l, 4),
            c: round(ok_c, 4),
            h: round(ok_h, 1),
        },
    }
}

fn round(v: f64, digits: i32) -> f64 {
    let f = 10f64.powi(digits);
    let r = (v * f).round() / f;
    if r == 0.0 { 0.0 } else { r } // no -0
}

fn count_i32(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// Reads an optional count argument, `default` where it is left out.
fn limit(value: Option<i32>, default: i32, min: i32, max: i32, argument: &str) -> Result<usize> {
    let v = value.unwrap_or(default);
    if !(min..=max).contains(&v) {
        return Err(bad_input(
            argument,
            &format!("{argument} is {min} to {max}."),
            &v.to_string(),
        ));
    }
    Ok(usize::try_from(v).unwrap_or(0))
}

fn bad_input(argument: &str, message: &str, value: &str) -> Error {
    ServiceError::msg(message)
        .code("BAD_USER_INPUT")
        .status(400)
        .details(json::Map::from([("argument", argument), ("value", value)]))
        .into()
}

fn lang_of(l: Language) -> Lang {
    match l {
        Language::En => Lang::En,
        Language::De => Lang::De,
        Language::Ja => Lang::Ja,
        Language::Brand => Lang::Brand,
    }
}

fn language_of(l: Lang) -> Language {
    match l {
        Lang::En => Language::En,
        Lang::De => Language::De,
        Lang::Ja => Language::Ja,
        Lang::Brand => Language::Brand,
    }
}

fn family_key(f: Family) -> FamilyKey {
    match f {
        Family::Neutrals => FamilyKey::Neutrals,
        Family::Reds => FamilyKey::Reds,
        Family::Oranges => FamilyKey::Oranges,
        Family::Yellows => FamilyKey::Yellows,
        Family::Greens => FamilyKey::Greens,
        Family::Blues => FamilyKey::Blues,
        Family::Purples => FamilyKey::Purples,
        Family::Pinks => FamilyKey::Pinks,
        Family::Browns => FamilyKey::Browns,
    }
}

fn family_of(f: FamilyKey) -> Family {
    match f {
        FamilyKey::Neutrals => Family::Neutrals,
        FamilyKey::Reds => Family::Reds,
        FamilyKey::Oranges => Family::Oranges,
        FamilyKey::Yellows => Family::Yellows,
        FamilyKey::Greens => Family::Greens,
        FamilyKey::Blues => Family::Blues,
        FamilyKey::Purples => Family::Purples,
        FamilyKey::Pinks => Family::Pinks,
        FamilyKey::Browns => Family::Browns,
    }
}

fn plate_key(p: Plate) -> PlateKey {
    match p {
        Plate::Vivid => PlateKey::Vivid,
        Plate::Strong => PlateKey::Strong,
        Plate::Soft => PlateKey::Soft,
        Plate::Muted => PlateKey::Muted,
    }
}

fn plate_of(p: PlateKey) -> Plate {
    match p {
        PlateKey::Vivid => Plate::Vivid,
        PlateKey::Strong => Plate::Strong,
        PlateKey::Soft => Plate::Soft,
        PlateKey::Muted => Plate::Muted,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(color: &str, language: Option<Language>, standard: Option<Standard>) -> Naming {
        Query
            .name(String::from(color), language, standard, None)
            .unwrap()
    }

    #[test]
    fn names_an_exact_color() {
        let n = name("#ff0000", None, None);
        assert!(n.exact && n.in_gamut);
        assert_eq!(
            (n.hex.as_str(), n.name.as_str(), n.distance),
            ("#ff0000", "Red", 0.0)
        );
        assert_eq!(n.alternatives.len(), 5);
        assert!(
            n.alternatives
                .windows(2)
                .all(|w| w[0].distance <= w[1].distance)
        );
        assert_eq!(name("rgb(255 0 0)", None, None).hex, "#ff0000");
        assert_eq!(name("red", None, None).color.css, ["red"]);
    }

    #[test]
    fn names_the_nearest_color_otherwise() {
        let n = name("#fe0102", None, None);
        assert!(!n.exact);
        assert_eq!(
            (n.color.hex.as_str(), n.name.as_str()),
            ("#fe0000", "Leuchthellrot")
        );
        assert!(n.distance > 0.0 && n.distance < 1.0, "{}", n.distance);
        let en = name("#fe0102", Some(Language::En), None);
        assert_eq!(
            (en.color.hex.as_str(), en.name.as_str()),
            ("#ff0000", "Red")
        );
    }

    #[test]
    fn names_in_a_language_and_a_standard() {
        let de = name("#ff0000", Some(Language::De), None);
        assert!(matches!(de.language, Language::De));
        assert!(!de.color.names.de.is_empty());
        let css = name("#663399", None, Some(Standard::Css));
        assert_eq!(
            (css.name.as_str(), css.code.as_deref()),
            ("rebeccapurple", Some("rebeccapurple"))
        );
        let iscc = name("#c10430", None, Some(Standard::IsccNbs));
        assert_eq!(iscc.name, "Vivid Red (ISCC-NBS)");
        assert_eq!(iscc.code.as_deref(), Some("ISCC-NBS 11"));
        let ral = name("RAL 9021", None, Some(Standard::Ral));
        assert_eq!(
            (ral.color.hex.as_str(), ral.code.as_deref()),
            ("#01050e", Some("RAL 9021"))
        );
        let pantone = name("#0f4c81", None, Some(Standard::Pantone));
        assert_eq!(
            (pantone.name.as_str(), pantone.code.as_deref()),
            ("Classic Blue", Some("Pantone 19-4052"))
        );
    }

    #[test]
    fn translates_a_name() {
        let n = name("Teerschwarz", Some(Language::En), None);
        assert!(matches!(n.language, Language::En));
        assert!(!n.color.names.en.is_empty());
        assert_eq!(name("紅梅色", None, None).color.names.ja[0], "紅梅色");
    }

    #[test]
    fn maps_colors_outside_srgb() {
        let n = name("color(display-p3 0 1 0)", None, None);
        assert!(!n.in_gamut && !n.exact);
        assert!(n.distance > 0.0);
    }

    #[test]
    fn refuses_what_it_cannot_read() {
        for bad in ["", "no such color", "#12", "rgb(1 2)", "300 0 0"] {
            assert!(
                Query.name(String::from(bad), None, None, None).is_err(),
                "{bad}"
            );
        }
        assert!(
            Query
                .name(String::from("red"), None, None, Some(51))
                .is_err()
        );
        assert!(
            Query
                .nearest(String::from("red"), Some(0), None, None, None)
                .is_err()
        );
        assert!(Query.color(String::from("red")).is_err());
    }

    #[test]
    fn lists_nearest_colors() {
        let near = Query
            .nearest(
                String::from("#ff8493"),
                Some(3),
                None,
                None,
                Some(Family::Pinks),
            )
            .unwrap();
        assert_eq!(near.len(), 3);
        assert!(near.iter().all(|m| matches!(m.color.family, Family::Pinks)));
        assert!(near.windows(2).all(|w| w[0].distance <= w[1].distance));
    }

    #[test]
    fn finds_exact_colors_and_names() {
        assert_eq!(
            Query.color(String::from("FFFFFF")).unwrap().unwrap().name,
            "White"
        );
        assert!(Query.color(String::from("#123457")).unwrap().is_none());
        let found = Query
            .search(String::from("weiss"), Some(Language::De), None)
            .unwrap();
        assert_eq!(found[0].hex, "#ffffff");
        let ral = Query
            .search(String::from("ral 9005"), None, Some(5))
            .unwrap();
        assert!(ral.iter().any(|c| c.codes.iter().any(|k| k == "RAL 9005")));
        assert!(Query.search(String::from(" - "), None, None).is_err());
    }

    #[test]
    fn pages_and_counts() {
        let stats = Query.stats();
        assert_eq!(stats.colors, count_i32(DATA.entries.len()));
        let reds = stats
            .families
            .iter()
            .find(|f| matches!(f.family, Family::Reds))
            .unwrap()
            .colors;
        let page = Query
            .colors(Some(Family::Reds), None, None, None, Some(2), Some(5))
            .unwrap();
        assert_eq!((page.total, page.items.len()), (reds, 5));
        let css = Query
            .colors(None, None, None, Some(Standard::Css), None, Some(500))
            .unwrap();
        assert_eq!(css.total, 139, "148 keywords on 139 colors");
    }
}

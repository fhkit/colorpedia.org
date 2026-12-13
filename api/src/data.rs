//! The colors of colorpedia, compiled in from `colors.tsv`, which `tools/colorpedia.py build`
//! writes from `colors.json`, and the ways to look them up.

use std::sync::LazyLock;

use crate::color;

/// The data file, one color per line (see the header of the file for its columns).
const TSV: &str = include_str!("colors.tsv");

/// The separator of the names inside one column.
const LIST_SEP: &str = " | ";

/// The family of a color, as the sidebar of the site groups the colors.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum FamilyKey {
    Neutrals,
    Reds,
    Oranges,
    Yellows,
    Greens,
    Blues,
    Purples,
    Pinks,
    Browns,
}

/// The saturation plate of the map a color sits on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PlateKey {
    Vivid,
    Strong,
    Soft,
    Muted,
}

/// A language of the names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Lang {
    En,
    De,
    Ja,
    Brand,
}

/// One color of colorpedia with everything the API answers about it.
pub(crate) struct Entry {
    pub(crate) rgb: [u8; 3],
    pub(crate) hex: String,
    pub(crate) family: FamilyKey,
    pub(crate) plate: PlateKey,
    pub(crate) en: Vec<String>,
    pub(crate) de: Vec<String>,
    pub(crate) ja: Vec<String>,
    pub(crate) ja_romaji: Vec<String>,
    pub(crate) brand: Vec<String>,
    pub(crate) codes: Vec<String>,
    pub(crate) css: Vec<String>,
    /// CIELAB (D65) of the color, which distances are measured in.
    pub(crate) lab: [f64; 3],
}

impl Entry {
    /// The names of one language, as the data holds them.
    pub(crate) fn names(&self, lang: Lang) -> &[String] {
        match lang {
            Lang::En => &self.en,
            Lang::De => &self.de,
            Lang::Ja => &self.ja,
            Lang::Brand => &self.brand,
        }
    }

    /// The names of one language as the site shows them.
    pub(crate) fn display_names(&self, lang: Lang) -> Vec<String> {
        match lang {
            Lang::En | Lang::De => self.names(lang).iter().map(|n| pretty(n)).collect(),
            Lang::Ja | Lang::Brand => self.names(lang).to_vec(),
        }
    }

    /// The first name of one language as the site shows it. In English the name that is a CSS
    /// keyword of the color comes first, as the most widely used one: `Teal` before `Stormcloud`
    /// on `#008080`, and `Purple` before `Patriarch` on `#800080`. A qualifier in brackets does
    /// not count, so `Green (web)` is the keyword `green`.
    pub(crate) fn first_name(&self, lang: Lang) -> Option<String> {
        let names = self.names(lang);
        let keyword = |name: &&String| {
            let bare = search_key(name.split(" (").next().unwrap_or(name));
            self.css.iter().any(|k| search_key(k) == bare)
        };
        let raw = match lang {
            Lang::En => names.iter().find(keyword).or_else(|| names.first())?,
            Lang::De | Lang::Ja | Lang::Brand => names.first()?,
        };
        Some(match lang {
            Lang::En | Lang::De => pretty(raw),
            Lang::Ja | Lang::Brand => raw.clone(),
        })
    }

    /// The main name: English, else German, Japanese or a brand name.
    pub(crate) fn main_name(&self) -> String {
        [Lang::En, Lang::De, Lang::Ja, Lang::Brand]
            .into_iter()
            .find_map(|lang| self.first_name(lang))
            .unwrap_or_else(|| self.hex.clone())
    }
}

/// All colors and the indexes over them.
pub(crate) struct Data {
    /// The colors in the order of `colors.json` (lightest first).
    pub(crate) entries: Vec<Entry>,
    /// `(0xrrggbb, index)`, sorted, for the lookup by value.
    by_rgb: Vec<(u32, usize)>,
    /// `(search key, index)` of every name, code and CSS keyword, sorted, for the lookup by name.
    by_key: Vec<(String, usize)>,
}

/// The data, read once on first use.
pub(crate) static DATA: LazyLock<Data> = LazyLock::new(|| Data::parse(TSV));

fn list(cell: &str) -> Vec<String> {
    if cell.is_empty() {
        Vec::new()
    } else {
        cell.split(LIST_SEP).map(String::from).collect()
    }
}

fn rgb_key(rgb: [u8; 3]) -> u32 {
    (u32::from(rgb[0]) << 16) | (u32::from(rgb[1]) << 8) | u32::from(rgb[2])
}

/// `(search key, index)` of every name, code and CSS keyword, sorted by key. A key that several
/// colors have, such as `Gelb` (an old German name of 15 yellows) or `Ao` (English for one
/// color, the romaji of another), lists the color it means most likely first: a name only one
/// color has in its language before a shared one, then English names, codes and CSS keywords
/// before German, Japanese and brand names, then a color with a CSS keyword, then the color
/// with the most names, then the order of `colors.json`.
fn name_index(entries: &[Entry]) -> Vec<(String, usize)> {
    use std::cmp::Reverse;
    use std::collections::HashMap;

    // (key, field, rank of the language, no CSS keyword, more names first, index)
    let mut all = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        let names = Reverse(e.en.len() + e.de.len() + e.ja.len() + e.brand.len());
        let fields: [(u8, u8, &[String]); 7] = [
            (0, 0, &e.en),
            (1, 0, &e.codes),
            (2, 0, &e.css),
            (3, 1, &e.de),
            (4, 2, &e.ja),
            (5, 2, &e.ja_romaji),
            (6, 3, &e.brand),
        ];
        for (field, lang, words) in fields {
            for word in words {
                let key = search_key(word);
                if !key.is_empty() {
                    all.push((key, field, lang, e.css.is_empty(), names, i));
                }
            }
        }
    }
    let mut holders: HashMap<(&str, u8), usize> = HashMap::new();
    for (key, field, ..) in &all {
        *holders.entry((key.as_str(), *field)).or_default() += 1;
    }
    let mut ranked: Vec<_> = all
        .iter()
        .map(|(key, field, lang, no_css, names, i)| {
            (
                key.as_str(),
                holders[&(key.as_str(), *field)] > 1,
                *lang,
                *no_css,
                *names,
                *i,
            )
        })
        .collect();
    ranked.sort_unstable();
    ranked
        .into_iter()
        .map(|(key, .., i)| (key.to_owned(), i))
        .collect()
}

impl Data {
    /// Reads the data file. The file is generated and checked by `tools/colorpedia.py`, so a
    /// malformed line is a bug of the build, which stops here with the line it found.
    fn parse(text: &str) -> Data {
        let mut entries = Vec::new();
        for (n, line) in text.lines().enumerate() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let cells: Vec<&str> = line.split('\t').collect();
            let bad = |what: &str| -> ! { panic!("colors.tsv line {}: {what}: {line}", n + 1) };
            if cells.len() != 10 {
                bad("expected 10 columns");
            }
            let value = u32::from_str_radix(cells[0], 16).unwrap_or_else(|_| bad("bad hex"));
            if cells[0].len() != 6 {
                bad("bad hex");
            }
            let rgb = value.to_be_bytes();
            let rgb = [rgb[1], rgb[2], rgb[3]];
            let family = match cells[1] {
                "Neutrals" => FamilyKey::Neutrals,
                "Reds" => FamilyKey::Reds,
                "Oranges" => FamilyKey::Oranges,
                "Yellows" => FamilyKey::Yellows,
                "Greens" => FamilyKey::Greens,
                "Blues" => FamilyKey::Blues,
                "Purples" => FamilyKey::Purples,
                "Pinks" => FamilyKey::Pinks,
                "Browns" => FamilyKey::Browns,
                _ => bad("unknown family"),
            };
            let plate = match cells[2] {
                "vivid" => PlateKey::Vivid,
                "strong" => PlateKey::Strong,
                "soft" => PlateKey::Soft,
                "muted" => PlateKey::Muted,
                _ => bad("unknown plate"),
            };
            entries.push(Entry {
                rgb,
                hex: color::hex(rgb),
                family,
                plate,
                en: list(cells[3]),
                de: list(cells[4]),
                ja: list(cells[5]),
                ja_romaji: list(cells[6]),
                brand: list(cells[7]),
                codes: list(cells[8]),
                css: list(cells[9]),
                lab: color::linear_to_lab(color::rgb8_to_linear(rgb)),
            });
        }
        let mut by_rgb: Vec<(u32, usize)> = entries
            .iter()
            .enumerate()
            .map(|(i, e)| (rgb_key(e.rgb), i))
            .collect();
        by_rgb.sort_unstable();
        let by_key = name_index(&entries);
        Data {
            entries,
            by_rgb,
            by_key,
        }
    }

    /// The color with exactly this 8-bit value.
    pub(crate) fn by_rgb(&self, rgb: [u8; 3]) -> Option<&Entry> {
        let key = rgb_key(rgb);
        let i = self.by_rgb.binary_search_by(|(k, _)| k.cmp(&key)).ok()?;
        Some(&self.entries[self.by_rgb[i].1])
    }

    /// The color whose name, romaji, code or CSS keyword is `text` (see [`search_key`]).
    pub(crate) fn by_name(&self, text: &str) -> Option<&Entry> {
        let key = search_key(text);
        let first = self
            .by_key
            .partition_point(|(k, _)| k.as_str() < key.as_str());
        let (k, i) = self.by_key.get(first)?;
        (*k == key).then(|| &self.entries[*i])
    }

    /// The color of a CSS color keyword.
    pub(crate) fn css_keyword(&self, keyword: &str) -> Option<[u8; 3]> {
        self.entries
            .iter()
            .find(|e| e.css.iter().any(|k| k == keyword))
            .map(|e| e.rgb)
    }
}

// --- Names as the site shows them --------------------------------------------------------------

/// A raw name as the site shows it, `prettyName` of `index.html`: a CamelCase key gets its
/// spaces (`DarkSlateGrey` is `Dark Slate Grey`), and every word is title-cased, keeping
/// acronyms (`KU Crimson`, `Vivid Red (ISCC-NBS)`).
pub(crate) fn pretty(raw: &str) -> String {
    let s = raw.trim();
    if s.contains(' ') {
        return title_case(s);
    }
    let chars: Vec<char> = s.replace('_', " ").chars().collect();
    let mut spaced = String::with_capacity(s.len() + 8);
    for (i, &c) in chars.iter().enumerate() {
        if i > 0 && c.is_ascii_uppercase() {
            let prev = chars[i - 1];
            let next_lower = chars.get(i + 1).is_some_and(char::is_ascii_lowercase);
            if prev.is_ascii_lowercase()
                || prev.is_ascii_digit()
                || (prev.is_ascii_uppercase() && next_lower)
            {
                spaced.push(' ');
            }
        }
        spaced.push(c);
    }
    let collapsed: Vec<&str> = spaced.split_whitespace().collect();
    title_case(&collapsed.join(" "))
}

fn title_case(s: &str) -> String {
    let words: Vec<String> = s
        .split(' ')
        .map(|w| {
            if w.is_empty() {
                return String::new();
            }
            let capitals = w.chars().filter(|c| c.is_uppercase()).count();
            if w == w.to_uppercase() && (w.encode_utf16().count() <= 4 || capitals >= 2) {
                return w.to_string(); // an acronym: RAL, UNESCO, (ISCC-NBS)
            }
            let mut out = String::with_capacity(w.len());
            let mut first = true;
            for c in w.to_lowercase().chars() {
                if first && c.is_alphabetic() {
                    out.extend(c.to_uppercase());
                    first = false;
                } else {
                    out.push(c);
                }
            }
            out
        })
        .collect();
    words.join(" ")
}

// --- Search keys -----------------------------------------------------------------------------------

/// The key a name is compared by: lower case, accents and macrons folded (`Weiß` is `weiss`,
/// `Kōbai-iro` is `kobaiiro`), full-width letters made ASCII, spaces, `_`, `-`, `'`, `’`, `.`
/// and parentheses dropped, and `grey` read as `gray`.
pub(crate) fn search_key(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        let folded = match c {
            'À'..='Å' | 'à'..='å' | 'Ā' | 'ā' | 'Ă' | 'ă' | 'Ą' | 'ą' => "a",
            'Æ' | 'æ' => "ae",
            'Ç' | 'ç' | 'Ć' | 'ć' | 'Ĉ' | 'ĉ' | 'Ċ' | 'ċ' | 'Č' | 'č' => "c",
            'Ď' | 'ď' | 'Đ' | 'đ' | 'Ð' | 'ð' => "d",
            'È'..='Ë' | 'è'..='ë' | 'Ē' | 'ē' | 'Ĕ' | 'ĕ' | 'Ė' | 'ė' | 'Ę' | 'ę' | 'Ě' | 'ě' => {
                "e"
            }
            'Ĝ' | 'ĝ' | 'Ğ' | 'ğ' | 'Ġ' | 'ġ' | 'Ģ' | 'ģ' => "g",
            'Ĥ' | 'ĥ' | 'Ħ' | 'ħ' => "h",
            'Ì'..='Ï' | 'ì'..='ï' | 'Ĩ' | 'ĩ' | 'Ī' | 'ī' | 'Ĭ' | 'ĭ' | 'Į' | 'į' | 'İ' | 'ı' => {
                "i"
            }
            'Ĵ' | 'ĵ' => "j",
            'Ķ' | 'ķ' => "k",
            'Ĺ' | 'ĺ' | 'Ļ' | 'ļ' | 'Ľ' | 'ľ' | 'Ŀ' | 'ŀ' | 'Ł' | 'ł' => "l",
            'Ñ' | 'ñ' | 'Ń' | 'ń' | 'Ņ' | 'ņ' | 'Ň' | 'ň' => "n",
            'Ò'..='Ö' | 'Ø' | 'ò'..='ö' | 'ø' | 'Ō' | 'ō' | 'Ŏ' | 'ŏ' | 'Ő' | 'ő' => {
                "o"
            }
            'Œ' | 'œ' => "oe",
            'Ŕ' | 'ŕ' | 'Ŗ' | 'ŗ' | 'Ř' | 'ř' => "r",
            'Ś' | 'ś' | 'Ŝ' | 'ŝ' | 'Ş' | 'ş' | 'Š' | 'š' => "s",
            'ß' => "ss",
            'Ţ' | 'ţ' | 'Ť' | 'ť' | 'Ŧ' | 'ŧ' => "t",
            'Ù'..='Ü'
            | 'ù'..='ü'
            | 'Ũ'
            | 'ũ'
            | 'Ū'
            | 'ū'
            | 'Ŭ'
            | 'ŭ'
            | 'Ů'
            | 'ů'
            | 'Ű'
            | 'ű'
            | 'Ų'
            | 'ų' => "u",
            'Ŵ' | 'ŵ' => "w",
            'Ý' | 'ý' | 'ÿ' | 'Ŷ' | 'ŷ' | 'Ÿ' => "y",
            'Ź' | 'ź' | 'Ż' | 'ż' | 'Ž' | 'ž' => "z",
            'Þ' | 'þ' => "th",
            _ => {
                // Full-width ASCII (U+FF01..U+FF5E) is ASCII; U+3000 is a space.
                let c = match u32::from(c) {
                    v @ 0xFF01..=0xFF5E => char::from_u32(v - 0xFEE0).unwrap_or(c),
                    0x3000 => ' ',
                    _ => c,
                };
                if !(c.is_whitespace() || matches!(c, '_' | '-' | '\'' | '’' | '.' | '(' | ')')) {
                    out.extend(c.to_lowercase());
                }
                continue;
            }
        };
        out.push_str(folded);
    }
    out.replace("grey", "gray")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pretty_names_match_the_site() {
        assert_eq!(pretty("DarkSlateGrey"), "Dark Slate Grey");
        assert_eq!(pretty("KUCrimson"), "KU Crimson");
        assert_eq!(pretty("X11Gray"), "X11 Gray");
        assert_eq!(pretty("Vivid Red (ISCC-NBS)"), "Vivid Red (ISCC-NBS)");
        assert_eq!(pretty("UNESCO blue"), "UNESCO Blue");
        assert_eq!(pretty("Amber (SAE/ECE)"), "Amber (SAE/ECE)");
        assert_eq!(pretty("Blue (crayola)"), "Blue (Crayola)");
        assert_eq!(pretty("Sienna (web)"), "Sienna (Web)");
        assert_eq!(pretty("U.S. Navy blue"), "U.S. Navy Blue");
        assert_eq!(pretty("Grünbeige"), "Grünbeige");
    }

    #[test]
    fn search_keys_fold_case_accents_and_grey() {
        assert_eq!(search_key("Weiß"), "weiss");
        assert_eq!(search_key("Kōbai-iro"), "kobaiiro");
        assert_eq!(search_key("Davy's grey"), "davysgray");
        assert_eq!(search_key("Vivid Red (ISCC-NBS)"), "vividredisccnbs");
        assert_eq!(search_key("ＲＡＬ　９００５"), "ral9005");
        assert_eq!(search_key("紅梅色"), "紅梅色");
    }

    #[test]
    fn data_loads_and_indexes() {
        let data = &*DATA;
        assert!(data.entries.len() > 3000);
        let white = data.by_rgb([255, 255, 255]).unwrap();
        assert_eq!(white.main_name(), "White");
        assert_eq!(white.css, ["white"]);
        // The English name that is a CSS keyword is the main name.
        let main = |rgb: u32| {
            data.by_rgb(rgb.to_be_bytes()[1..].try_into().unwrap())
                .unwrap()
                .main_name()
        };
        assert_eq!(main(0x008080), "Teal");
        assert_eq!(main(0x800080), "Purple");
        assert_eq!(main(0xff00ff), "Fuchsia");
        assert_eq!(main(0x008000), "Green (Web)");
        assert_eq!(main(0x000080), "Navy Blue");
        assert_eq!(data.by_name("teerschwarz").unwrap().hex, "#01050e");
        assert_eq!(data.by_name("RAL 9021").unwrap().hex, "#01050e");
        assert_eq!(data.by_name("rebeccapurple").unwrap().hex, "#663399");
        assert_eq!(data.css_keyword("rebeccapurple"), Some([0x66, 0x33, 0x99]));
        assert!(data.by_name("no such color").is_none());
        // A name several colors share means the most canonical of them.
        assert_eq!(data.by_name("Gelb").unwrap().hex, "#ffff00");
        assert_eq!(data.by_name("grau").unwrap().hex, "#808080");
        assert_eq!(data.by_name("Weiss").unwrap().hex, "#ffffff");
        assert_eq!(data.by_name("Braun").unwrap().hex, "#a52a2a");
        // The site shows Grün, Rot and Blau only on the pure primaries, and so does the data.
        assert_eq!(data.by_name("Blau").unwrap().hex, "#0000ff");
        assert_eq!(
            data.entries
                .iter()
                .filter(|e| e.de.iter().any(|n| n == "Blau"))
                .count(),
            1
        );
        for e in &data.entries {
            assert_eq!(e.ja.len(), e.ja_romaji.len(), "{}", e.hex);
            assert!(!e.main_name().is_empty());
        }
    }
}

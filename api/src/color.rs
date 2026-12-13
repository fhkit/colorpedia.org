//! Color math: reading CSS colors, converting between sRGB, CIELAB and OKLab, the CIEDE2000
//! difference, and the gamut mapping of CSS Color 4.
//!
//! A color read from text is kept as linear-light sRGB without clamping, so a color outside sRGB
//! (from `lab()`, `oklch()` or `color(display-p3 ..)`) is compared by what it is, and only its hex
//! value is brought into the gamut.

use std::f64::consts::PI;

/// A 3x3 matrix, by rows.
type Matrix = [[f64; 3]; 3];

/// Linear sRGB to CIE XYZ (D65), the matrix of CSS Color 4.
#[rustfmt::skip]
const LIN_SRGB_TO_XYZ: Matrix = [
    [506_752.0 / 1_228_815.0, 87_881.0 / 245_763.0, 12_673.0 / 70_218.0],
    [87_098.0 / 409_605.0, 175_762.0 / 245_763.0, 12_673.0 / 175_545.0],
    [7_918.0 / 409_605.0, 87_881.0 / 737_289.0, 1_001_167.0 / 1_053_270.0],
];

/// CIE XYZ (D65) to linear sRGB.
#[rustfmt::skip]
const XYZ_TO_LIN_SRGB: Matrix = [
    [12_831.0 / 3_959.0, -329.0 / 214.0, -1_974.0 / 3_959.0],
    [-851_781.0 / 878_810.0, 1_648_619.0 / 878_810.0, 36_519.0 / 878_810.0],
    [705.0 / 12_673.0, -2_585.0 / 12_673.0, 705.0 / 667.0],
];

/// Linear Display P3 to XYZ (D65).
#[rustfmt::skip]
const LIN_P3_TO_XYZ: Matrix = [
    [608_311.0 / 1_250_200.0, 189_793.0 / 714_400.0, 198_249.0 / 1_000_160.0],
    [35_783.0 / 156_275.0, 247_089.0 / 357_200.0, 198_249.0 / 2_500_400.0],
    [0.0, 32_229.0 / 714_400.0, 5_220_557.0 / 5_000_800.0],
];

/// Linear Rec. 2020 to XYZ (D65).
#[rustfmt::skip]
const LIN_REC2020_TO_XYZ: Matrix = [
    [63_426_534.0 / 99_577_255.0, 20_160_776.0 / 139_408_157.0, 47_086_771.0 / 278_816_314.0],
    [26_158_966.0 / 99_577_255.0, 472_592_308.0 / 697_040_785.0, 8_267_143.0 / 139_408_157.0],
    [0.0, 19_567_812.0 / 697_040_785.0, 295_819_943.0 / 278_816_314.0],
];

/// Linear A98 RGB to XYZ (D65).
#[rustfmt::skip]
const LIN_A98_TO_XYZ: Matrix = [
    [573_536.0 / 994_567.0, 263_643.0 / 1_420_810.0, 187_206.0 / 994_567.0],
    [591_459.0 / 1_989_134.0, 6_239_551.0 / 9_945_670.0, 374_412.0 / 4_972_835.0],
    [53_769.0 / 1_989_134.0, 351_524.0 / 4_972_835.0, 4_929_758.0 / 4_972_835.0],
];

/// Linear ProPhoto RGB to XYZ (D50).
#[rustfmt::skip]
const LIN_PROPHOTO_TO_XYZ_D50: Matrix = [
    [0.797_766_644_900_642_3, 0.135_181_297_400_533_08, 0.031_347_734_128_392_2],
    [0.288_074_828_819_401_3, 0.711_835_234_241_873, 0.000_089_936_938_725_64],
    [0.0, 0.0, 0.825_104_602_510_460_2],
];

/// Bradford adaptation from D50 to D65, as CSS Color 4 gives it.
#[rustfmt::skip]
const D50_TO_D65: Matrix = [
    [0.955_473_421_488_075, -0.023_098_454_948_764_71, 0.063_259_243_200_570_72],
    [-0.028_369_709_333_863_7, 1.009_995_398_081_304_1, 0.021_041_441_191_917_323],
    [0.012_314_014_864_481_998, -0.020_507_649_298_898_964, 1.330_365_926_242_124],
];

/// The white of D65 in XYZ, Y = 1.
const D65: [f64; 3] = [0.3127 / 0.3290, 1.0, (1.0 - 0.3127 - 0.3290) / 0.3290];

/// The white of D50 in XYZ, Y = 1.
const D50: [f64; 3] = [0.3457 / 0.3585, 1.0, (1.0 - 0.3457 - 0.3585) / 0.3585];

fn mul(m: &Matrix, v: [f64; 3]) -> [f64; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

/// The sRGB transfer function, from a gamma-encoded channel to linear light (sign kept).
pub(crate) fn srgb_to_linear(c: f64) -> f64 {
    let a = c.abs();
    if a <= 0.040_45 {
        c / 12.92
    } else {
        c.signum() * ((a + 0.055) / 1.055).powf(2.4)
    }
}

/// The inverse of [`srgb_to_linear`].
pub(crate) fn linear_to_srgb(c: f64) -> f64 {
    let a = c.abs();
    if a <= 0.003_130_8 {
        c * 12.92
    } else {
        c.signum() * (1.055 * a.powf(1.0 / 2.4) - 0.055)
    }
}

/// An 8-bit sRGB color to linear light.
pub(crate) fn rgb8_to_linear(rgb: [u8; 3]) -> [f64; 3] {
    rgb.map(|c| srgb_to_linear(f64::from(c) / 255.0))
}

/// Linear sRGB to CIE XYZ (D65).
pub(crate) fn linear_to_xyz(lin: [f64; 3]) -> [f64; 3] {
    mul(&LIN_SRGB_TO_XYZ, lin)
}

/// CIE XYZ to CIELAB under the white `white`.
fn xyz_to_lab_with(xyz: [f64; 3], white: [f64; 3]) -> [f64; 3] {
    let e = 216.0 / 24_389.0;
    let k = 24_389.0 / 27.0;
    let f = |t: f64| {
        if t > e {
            t.cbrt()
        } else {
            (k * t + 16.0) / 116.0
        }
    };
    let [fx, fy, fz] = [
        f(xyz[0] / white[0]),
        f(xyz[1] / white[1]),
        f(xyz[2] / white[2]),
    ];
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

/// CIELAB under the white `white` to CIE XYZ.
fn lab_to_xyz_with(lab: [f64; 3], white: [f64; 3]) -> [f64; 3] {
    let e = 216.0 / 24_389.0;
    let k = 24_389.0 / 27.0;
    let fy = (lab[0] + 16.0) / 116.0;
    let fx = lab[1] / 500.0 + fy;
    let fz = fy - lab[2] / 200.0;
    let x = if fx.powi(3) > e {
        fx.powi(3)
    } else {
        (116.0 * fx - 16.0) / k
    };
    let y = if lab[0] > k * e {
        fy.powi(3)
    } else {
        lab[0] / k
    };
    let z = if fz.powi(3) > e {
        fz.powi(3)
    } else {
        (116.0 * fz - 16.0) / k
    };
    [x * white[0], y * white[1], z * white[2]]
}

/// Linear sRGB to CIELAB with the D65 white, the space colors are compared in.
pub(crate) fn linear_to_lab(lin: [f64; 3]) -> [f64; 3] {
    xyz_to_lab_with(linear_to_xyz(lin), D65)
}

/// Linear sRGB to OKLab.
pub(crate) fn linear_to_oklab(lin: [f64; 3]) -> [f64; 3] {
    let [r, g, b] = lin;
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    [
        0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s,
    ]
}

/// OKLab to linear sRGB.
pub(crate) fn oklab_to_linear(lab: [f64; 3]) -> [f64; 3] {
    let [l, a, b] = lab;
    let l_ = (l + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
    let m_ = (l - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
    let s_ = (l - 0.089_484_177_5 * a - 1.291_485_548_0 * b).powi(3);
    [
        4.076_741_662_1 * l_ - 3.307_711_591_3 * m_ + 0.230_969_929_2 * s_,
        -1.268_438_004_6 * l_ + 2.609_757_401_1 * m_ - 0.341_319_396_5 * s_,
        -0.004_196_086_3 * l_ - 0.703_418_614_7 * m_ + 1.707_614_701_0 * s_,
    ]
}

/// Cartesian (a, b) to (chroma, hue in degrees 0..360); the hue of a grey is 0.
pub(crate) fn polar(a: f64, b: f64) -> (f64, f64) {
    let c = a.hypot(b);
    if c < 1e-9 {
        return (0.0, 0.0);
    }
    (c, b.atan2(a).to_degrees().rem_euclid(360.0))
}

/// (chroma, hue in degrees) to cartesian (a, b).
fn cartesian(c: f64, h: f64) -> (f64, f64) {
    let r = h.to_radians();
    (c * r.cos(), c * r.sin())
}

/// HSL of a gamma-encoded sRGB color: hue in degrees, saturation and lightness 0..1.
pub(crate) fn rgb_to_hsl(rgb: [f64; 3]) -> [f64; 3] {
    let [r, g, b] = rgb;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d < 1e-12 {
        return [0.0, 0.0, l];
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    [(h * 60.0).rem_euclid(360.0), s, l]
}

/// Gamma-encoded sRGB of HSL (hue in degrees, saturation and lightness 0..1).
fn hsl_to_rgb(h: f64, s: f64, l: f64) -> [f64; 3] {
    let f = |n: f64| {
        let k = (n + h / 30.0).rem_euclid(12.0);
        let a = s * l.min(1.0 - l);
        l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    };
    [f(0.0), f(8.0), f(4.0)]
}

/// Gamma-encoded sRGB of HWB (hue in degrees, whiteness and blackness 0..1).
fn hwb_to_rgb(h: f64, w: f64, b: f64) -> [f64; 3] {
    if w + b >= 1.0 {
        let grey = w / (w + b);
        return [grey; 3];
    }
    hsl_to_rgb(h, 1.0, 0.5).map(|c| c * (1.0 - w - b) + w)
}

/// The CIEDE2000 color difference of two CIELAB colors (Sharma, Wu and Dalal 2005).
pub(crate) fn ciede2000(lab1: [f64; 3], lab2: [f64; 3]) -> f64 {
    let [l1, a1, b1] = lab1;
    let [l2, a2, b2] = lab2;
    let pow7 = |x: f64| x.powi(7);
    let c_bar = (a1.hypot(b1) + a2.hypot(b2)) / 2.0;
    let g = 0.5 * (1.0 - (pow7(c_bar) / (pow7(c_bar) + pow7(25.0))).sqrt());
    let (a1p, a2p) = ((1.0 + g) * a1, (1.0 + g) * a2);
    let (c1p, c2p) = (a1p.hypot(b1), a2p.hypot(b2));
    let hue = |b: f64, a: f64| {
        if b == 0.0 && a == 0.0 {
            0.0
        } else {
            b.atan2(a).to_degrees().rem_euclid(360.0)
        }
    };
    let (h1p, h2p) = (hue(b1, a1p), hue(b2, a2p));
    let dl = l2 - l1;
    let dc = c2p - c1p;
    let dh = if c1p * c2p == 0.0 {
        0.0
    } else {
        let d = h2p - h1p;
        if d > 180.0 {
            d - 360.0
        } else if d < -180.0 {
            d + 360.0
        } else {
            d
        }
    };
    let dh_big = 2.0 * (c1p * c2p).sqrt() * (dh / 2.0).to_radians().sin();
    let l_bar = (l1 + l2) / 2.0;
    let c_bar_p = (c1p + c2p) / 2.0;
    let h_bar = if c1p * c2p == 0.0 {
        h1p + h2p
    } else if (h1p - h2p).abs() <= 180.0 {
        (h1p + h2p) / 2.0
    } else if h1p + h2p < 360.0 {
        (h1p + h2p + 360.0) / 2.0
    } else {
        (h1p + h2p - 360.0) / 2.0
    };
    let t = 1.0 - 0.17 * (h_bar - 30.0).to_radians().cos()
        + 0.24 * (2.0 * h_bar).to_radians().cos()
        + 0.32 * (3.0 * h_bar + 6.0).to_radians().cos()
        - 0.20 * (4.0 * h_bar - 63.0).to_radians().cos();
    let d_theta = 30.0 * (-((h_bar - 275.0) / 25.0).powi(2)).exp();
    let r_c = 2.0 * (pow7(c_bar_p) / (pow7(c_bar_p) + pow7(25.0))).sqrt();
    let s_l = 1.0 + 0.015 * (l_bar - 50.0).powi(2) / (20.0 + (l_bar - 50.0).powi(2)).sqrt();
    let s_c = 1.0 + 0.045 * c_bar_p;
    let s_h = 1.0 + 0.015 * c_bar_p * t;
    let r_t = -(2.0 * d_theta).to_radians().sin() * r_c;
    ((dl / s_l).powi(2)
        + (dc / s_c).powi(2)
        + (dh_big / s_h).powi(2)
        + r_t * (dc / s_c) * (dh_big / s_h))
        .sqrt()
}

/// Whether a linear sRGB color lies inside the sRGB gamut.
pub(crate) fn in_gamut(lin: [f64; 3]) -> bool {
    const EPS: f64 = 1e-6;
    lin.iter().all(|c| (-EPS..=1.0 + EPS).contains(c))
}

/// Brings a linear sRGB color into the gamut with the algorithm of CSS Color 4 (section 13.2):
/// lower its OKLCh chroma at constant lightness and hue until clipping it changes it by less than
/// a just noticeable difference (deltaE OK 0.02).
pub(crate) fn gamut_map(lin: [f64; 3]) -> [f64; 3] {
    const JND: f64 = 0.02;
    const EPS: f64 = 0.000_1;
    let clip = |c: [f64; 3]| c.map(|v| v.clamp(0.0, 1.0));
    if in_gamut(lin) {
        return clip(lin);
    }
    let [l, a, b] = linear_to_oklab(lin);
    if l >= 1.0 {
        return [1.0; 3];
    }
    if l <= 0.0 {
        return [0.0; 3];
    }
    let (chroma, hue) = polar(a, b);
    let at = |c: f64| {
        let (a, b) = cartesian(c, hue);
        oklab_to_linear([l, a, b])
    };
    let delta = |x: [f64; 3], y: [f64; 3]| {
        let (p, q) = (linear_to_oklab(x), linear_to_oklab(y));
        ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt()
    };
    let mut current = at(chroma);
    if delta(clip(current), current) < JND {
        return clip(current);
    }
    let (mut lo, mut hi, mut min_in_gamut) = (0.0, chroma, true);
    while hi - lo > EPS {
        let c = (lo + hi) / 2.0;
        current = at(c);
        if min_in_gamut && in_gamut(current) {
            lo = c;
            continue;
        }
        let clipped = clip(current);
        let e = delta(clipped, current);
        if e < JND {
            if JND - e < EPS {
                return clipped;
            }
            min_in_gamut = false;
            lo = c;
        } else {
            hi = c;
        }
    }
    clip(current)
}

/// The 8-bit sRGB value of a linear sRGB color, gamut-mapped first.
pub(crate) fn to_rgb8(lin: [f64; 3]) -> [u8; 3] {
    gamut_map(lin).map(|c| {
        let v = (linear_to_srgb(c) * 255.0).round().clamp(0.0, 255.0);
        // The value is a whole number in 0..=255 here.
        v as u8
    })
}

/// `#rrggbb` of an 8-bit sRGB color.
pub(crate) fn hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

// --- Reading CSS colors ----------------------------------------------------------------------

/// One component of a CSS color function.
#[derive(Clone, Copy, Debug)]
enum Token {
    Number(f64),
    Percent(f64),
    /// An angle, in degrees.
    Angle(f64),
    /// The keyword `none`, which counts as zero.
    None,
}

impl Token {
    /// The value of a number or a percentage, where 100% is `full`.
    fn value(self, full: f64) -> Result<f64, String> {
        match self {
            Token::Number(n) => Ok(n),
            Token::Percent(p) => Ok(p / 100.0 * full),
            Token::None => Ok(0.0),
            Token::Angle(_) => Err(String::from("an angle stands where a number belongs")),
        }
    }

    /// The value of a hue: a number of degrees or an angle.
    fn hue(self) -> Result<f64, String> {
        match self {
            Token::Number(n) | Token::Angle(n) => Ok(n),
            Token::None => Ok(0.0),
            Token::Percent(_) => Err(String::from("a hue cannot be a percentage")),
        }
    }
}

fn token(text: &str) -> Result<Token, String> {
    let t = text.trim();
    if t.eq_ignore_ascii_case("none") {
        return Ok(Token::None);
    }
    let number = |s: &str| {
        s.parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .ok_or_else(|| format!("'{text}' is not a number"))
    };
    if let Some(p) = t.strip_suffix('%') {
        return Ok(Token::Percent(number(p)?));
    }
    let lower = t.to_ascii_lowercase();
    for (unit, factor) in [
        ("grad", 0.9),
        ("turn", 360.0),
        ("rad", 180.0 / PI),
        ("deg", 1.0),
    ] {
        if let Some(n) = lower.strip_suffix(unit) {
            return Ok(Token::Angle(number(n)? * factor));
        }
    }
    Ok(Token::Number(number(t)?))
}

/// Splits the arguments of a color function into its channels, the alpha set aside: the legacy
/// form `a, b, c[, alpha]` and the modern form `a b c [/ alpha]`.
fn channels(args: &str) -> Result<Vec<Token>, String> {
    let main = args.split('/').next().unwrap_or_default();
    let mut parts: Vec<&str> = if main.contains(',') {
        main.split(',').map(str::trim).collect()
    } else {
        main.split_whitespace().collect()
    };
    if args.contains(',') && !args.contains('/') && parts.len() == 4 {
        parts.pop(); // the legacy alpha of rgba() and hsla()
    }
    parts.into_iter().map(token).collect()
}

fn three(tokens: &[Token], function: &str) -> Result<[Token; 3], String> {
    match tokens {
        [a, b, c] => Ok([*a, *b, *c]),
        _ => Err(format!(
            "{function}() takes three values, not {}",
            tokens.len()
        )),
    }
}

/// Linear sRGB of a gamma-encoded sRGB color whose channels are clamped to 0..1, as CSS clamps
/// the channels of `rgb()`, `hsl()` and `hwb()`.
fn clamped(rgb: [f64; 3]) -> [f64; 3] {
    rgb.map(|c| srgb_to_linear(c.clamp(0.0, 1.0)))
}

/// Linear sRGB of a CSS color function `name(args)`. `Ok(None)` for a function this reader does
/// not know.
fn function(name: &str, args: &str) -> Result<Option<[f64; 3]>, String> {
    let lin = match name {
        "rgb" | "rgba" => {
            let [r, g, b] = three(&channels(args)?, "rgb")?;
            clamped([
                r.value(255.0)? / 255.0,
                g.value(255.0)? / 255.0,
                b.value(255.0)? / 255.0,
            ])
        }
        "hsl" | "hsla" => {
            let [h, s, l] = three(&channels(args)?, "hsl")?;
            let (s, l) = (s.value(100.0)? / 100.0, l.value(100.0)? / 100.0);
            clamped(hsl_to_rgb(
                h.hue()?.rem_euclid(360.0),
                s.clamp(0.0, 1.0),
                l.clamp(0.0, 1.0),
            ))
        }
        "hwb" => {
            let [h, w, b] = three(&channels(args)?, "hwb")?;
            let (w, b) = (w.value(100.0)? / 100.0, b.value(100.0)? / 100.0);
            clamped(hwb_to_rgb(
                h.hue()?.rem_euclid(360.0),
                w.clamp(0.0, 1.0),
                b.clamp(0.0, 1.0),
            ))
        }
        "lab" => {
            let [l, a, b] = three(&channels(args)?, "lab")?;
            let lab = [
                l.value(100.0)?.clamp(0.0, 100.0),
                a.value(125.0)?,
                b.value(125.0)?,
            ];
            xyz_d50_to_linear(lab_to_xyz_with(lab, D50))
        }
        "lch" => {
            let [l, c, h] = three(&channels(args)?, "lch")?;
            let (a, b) = cartesian(c.value(150.0)?.max(0.0), h.hue()?);
            xyz_d50_to_linear(lab_to_xyz_with(
                [l.value(100.0)?.clamp(0.0, 100.0), a, b],
                D50,
            ))
        }
        "oklab" => {
            let [l, a, b] = three(&channels(args)?, "oklab")?;
            oklab_to_linear([l.value(1.0)?.clamp(0.0, 1.0), a.value(0.4)?, b.value(0.4)?])
        }
        "oklch" => {
            let [l, c, h] = three(&channels(args)?, "oklch")?;
            let (a, b) = cartesian(c.value(0.4)?.max(0.0), h.hue()?);
            oklab_to_linear([l.value(1.0)?.clamp(0.0, 1.0), a, b])
        }
        "color" => color_function(args)?,
        "device-cmyk" | "cmyk" => {
            let tokens = channels(args)?;
            let [c, m, y, k] = match tokens.as_slice() {
                [c, m, y, k] => [*c, *m, *y, *k],
                _ => return Err(format!("{name}() takes four values, not {}", tokens.len())),
            };
            let k = k.value(1.0)?.clamp(0.0, 1.0);
            // The naive conversion CSS Color 5 gives for a device CMYK color.
            let ch = |v: f64| 1.0 - (v * (1.0 - k) + k).min(1.0);
            clamped([
                ch(c.value(1.0)?.clamp(0.0, 1.0)),
                ch(m.value(1.0)?.clamp(0.0, 1.0)),
                ch(y.value(1.0)?.clamp(0.0, 1.0)),
            ])
        }
        _ => return Ok(None),
    };
    Ok(Some(lin))
}

fn xyz_d50_to_linear(xyz: [f64; 3]) -> [f64; 3] {
    mul(&XYZ_TO_LIN_SRGB, mul(&D50_TO_D65, xyz))
}

/// `color(<space> c1 c2 c3)` of CSS Color 4.
fn color_function(args: &str) -> Result<[f64; 3], String> {
    let main = args.split('/').next().unwrap_or_default();
    let mut words = main.split_whitespace();
    let space = words.next().unwrap_or_default().to_ascii_lowercase();
    let rest: Vec<Token> = words.map(token).collect::<Result<_, _>>()?;
    let [a, b, c] = three(&rest, "color")?;
    let v = [a.value(1.0)?, b.value(1.0)?, c.value(1.0)?];
    let to_srgb = |xyz: [f64; 3]| mul(&XYZ_TO_LIN_SRGB, xyz);
    Ok(match space.as_str() {
        "srgb" => v.map(srgb_to_linear),
        "srgb-linear" => v,
        "display-p3" => to_srgb(mul(&LIN_P3_TO_XYZ, v.map(srgb_to_linear))),
        "rec2020" => {
            const ALPHA: f64 = 1.099_296_826_809_44;
            const BETA: f64 = 0.018_053_968_510_807;
            let lin = |x: f64| {
                let a = x.abs();
                if a < BETA * 4.5 {
                    x / 4.5
                } else {
                    x.signum() * ((a + ALPHA - 1.0) / ALPHA).powf(1.0 / 0.45)
                }
            };
            to_srgb(mul(&LIN_REC2020_TO_XYZ, v.map(lin)))
        }
        "a98-rgb" => to_srgb(mul(
            &LIN_A98_TO_XYZ,
            v.map(|x| x.signum() * x.abs().powf(563.0 / 256.0)),
        )),
        "prophoto-rgb" => {
            let lin = |x: f64| {
                if x.abs() <= 16.0 / 512.0 {
                    x / 16.0
                } else {
                    x.signum() * x.abs().powf(1.8)
                }
            };
            xyz_d50_to_linear(mul(&LIN_PROPHOTO_TO_XYZ_D50, v.map(lin)))
        }
        "xyz" | "xyz-d65" => to_srgb(v),
        "xyz-d50" => xyz_d50_to_linear(v),
        "" => return Err(String::from("color() needs a color space")),
        other => {
            return Err(format!(
                "the color space '{other}' is not one of CSS Color 4"
            ));
        }
    })
}

/// 8-bit sRGB of a hex color of 3, 4, 6 or 8 digits (the alpha digits are ignored).
fn hex_digits(digits: &str) -> Option<[u8; 3]> {
    if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let nibble = |i: usize| u8::from_str_radix(&digits[i..=i], 16).ok().map(|v| v * 17);
    let byte = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    match digits.len() {
        3 | 4 => Some([nibble(0)?, nibble(1)?, nibble(2)?]),
        6 | 8 => Some([byte(0)?, byte(2)?, byte(4)?]),
        _ => None,
    }
}

/// What a text names as a color.
pub(crate) enum Read {
    /// A color, in linear sRGB (outside 0..1 where it lies outside sRGB).
    Color([f64; 3]),
    /// No CSS syntax this reader knows; the caller may look the text up as a name.
    Unknown,
}

/// Reads a CSS color: a hex value with or without `#`, a color function of CSS Color 4 or 5
/// (`rgb()`, `hsl()`, `hwb()`, `lab()`, `lch()`, `oklab()`, `oklch()`, `color()`,
/// `device-cmyk()`), three bare numbers 0..255 (`255 132 147` or `255,132,147`), or a keyword
/// that `keyword` resolves. An error names what is wrong with a text that has a known syntax.
pub(crate) fn read(text: &str, keyword: impl Fn(&str) -> Option<[u8; 3]>) -> Result<Read, String> {
    let t = text.trim();
    let lower = t.to_ascii_lowercase();
    if let Some(digits) = lower.strip_prefix('#') {
        return hex_digits(digits)
            .map(|rgb| Read::Color(rgb8_to_linear(rgb)))
            .ok_or_else(|| format!("'{t}' is not a hex color of 3, 4, 6 or 8 digits"));
    }
    if let Some(rgb) = hex_digits(&lower) {
        return Ok(Read::Color(rgb8_to_linear(rgb)));
    }
    if let Some(open) = lower.find('(') {
        let name = &lower[..open];
        if !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-') {
            let Some(args) = lower[open + 1..].trim_end().strip_suffix(')') else {
                return Err(format!("'{t}' lacks its closing parenthesis"));
            };
            return Ok(match function(name, args)? {
                Some(lin) => Read::Color(lin),
                None => Read::Unknown,
            });
        }
    }
    if lower == "transparent" || lower == "currentcolor" {
        return Err(format!("'{t}' names no color of its own"));
    }
    if let Some(rgb) = keyword(&lower) {
        return Ok(Read::Color(rgb8_to_linear(rgb)));
    }
    let parts: Vec<&str> = lower
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|p| !p.is_empty())
        .collect();
    if parts.len() == 3 && parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit())) {
        let values: Vec<u32> = parts.iter().filter_map(|p| p.parse().ok()).collect();
        if values.len() == 3 && values.iter().all(|v| *v <= 255) {
            let rgb = [values[0], values[1], values[2]].map(|v| v as u8);
            return Ok(Read::Color(rgb8_to_linear(rgb)));
        }
        return Err(format!("'{t}': each of three RGB values is 0 to 255"));
    }
    Ok(Read::Unknown)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb_of(text: &str) -> [u8; 3] {
        match read(text, |k| {
            (k == "rebeccapurple").then_some([0x66, 0x33, 0x99])
        })
        .unwrap()
        {
            Read::Color(lin) => to_rgb8(lin),
            Read::Unknown => panic!("{text} not read"),
        }
    }

    #[test]
    fn ciede2000_matches_sharma_wu_dalal() {
        // Pairs 1, 7, 17, 25 and 34 of the test data of Sharma, Wu and Dalal (2005).
        let pairs = [
            ([50.0, 2.6772, -79.7751], [50.0, 0.0, -82.7485], 2.0425),
            ([50.0, 0.0, 0.0], [50.0, -1.0, 2.0], 2.3669),
            ([50.0, 2.5, 0.0], [73.0, 25.0, -18.0], 27.1492),
            (
                [60.2574, -34.0099, 36.2677],
                [60.4626, -34.1751, 39.4387],
                1.2644,
            ),
            (
                [22.7233, 20.0904, -46.6940],
                [23.0331, 14.9730, -42.5619],
                2.0373,
            ),
        ];
        for (a, b, want) in pairs {
            assert!((ciede2000(a, b) - want).abs() < 1e-4, "{a:?} {b:?}");
            assert!((ciede2000(b, a) - want).abs() < 1e-4, "symmetric");
        }
    }

    #[test]
    fn reads_every_css_syntax() {
        assert_eq!(rgb_of("#FF8493"), [255, 132, 147]);
        assert_eq!(rgb_of("ff8493"), [255, 132, 147]);
        assert_eq!(rgb_of("#f80"), [255, 136, 0]);
        assert_eq!(rgb_of("#ff849380"), [255, 132, 147]);
        assert_eq!(rgb_of("rgb(255, 132, 147)"), [255, 132, 147]);
        assert_eq!(rgb_of("rgba(255,132,147,0.5)"), [255, 132, 147]);
        assert_eq!(rgb_of("rgb(255 132 147 / 50%)"), [255, 132, 147]);
        assert_eq!(rgb_of("rgb(100% 0% 0%)"), [255, 0, 0]);
        assert_eq!(rgb_of("rgb(300 -5 0)"), [255, 0, 0]);
        assert_eq!(rgb_of("hsl(120deg 100% 25%)"), [0, 128, 0]);
        assert_eq!(rgb_of("hsl(0.5turn, 100%, 50%)"), [0, 255, 255]);
        assert_eq!(rgb_of("hwb(0 0% 0%)"), [255, 0, 0]);
        assert_eq!(rgb_of("hwb(0 60% 60%)"), [128, 128, 128]);
        assert_eq!(rgb_of("lab(54.29 80.8 69.89)"), [255, 0, 0]);
        assert_eq!(rgb_of("lch(54.29 106.84 40.85)"), [255, 0, 0]);
        assert_eq!(rgb_of("oklab(0.628 0.2249 0.1258)"), [255, 0, 0]);
        assert_eq!(rgb_of("oklch(62.8% 0.2577 29.23)"), [255, 0, 0]);
        assert_eq!(rgb_of("color(srgb 1 0.5 0)"), [255, 128, 0]);
        assert_eq!(rgb_of("color(srgb-linear 1 0 0)"), [255, 0, 0]);
        assert_eq!(rgb_of("color(xyz-d65 0.9505 1 1.089)"), [255, 255, 255]);
        assert_eq!(rgb_of("color(xyz-d50 0.9642 1 0.8252)"), [255, 255, 255]);
        assert_eq!(rgb_of("device-cmyk(0 0.5 1 0)"), [255, 128, 0]);
        assert_eq!(rgb_of("255 132 147"), [255, 132, 147]);
        assert_eq!(rgb_of("255,132,147"), [255, 132, 147]);
        assert_eq!(rgb_of("RebeccaPurple"), [0x66, 0x33, 0x99]);
        assert_eq!(rgb_of("rgb(none 0 0)"), [0, 0, 0]);
    }

    #[test]
    fn wide_gamut_colors_are_mapped_into_srgb() {
        let Read::Color(lin) = read("color(display-p3 1 0 0)", |_| None).unwrap() else {
            panic!()
        };
        assert!(!in_gamut(lin));
        let [r, g, b] = to_rgb8(lin);
        assert!(r == 255 && g < 40 && b < 40, "{r} {g} {b}");
        let Read::Color(lin) = read("oklch(0.7 0.4 145)", |_| None).unwrap() else {
            panic!()
        };
        assert!(!in_gamut(lin));
        let [r, g, b] = to_rgb8(lin);
        assert!(g > r && g > b, "{r} {g} {b}");
    }

    #[test]
    fn rejects_broken_input() {
        assert!(read("#12345", |_| None).is_err());
        assert!(read("rgb(1 2)", |_| None).is_err());
        assert!(read("rgb(1 2 3", |_| None).is_err());
        assert!(read("hsl(10% 50% 50%)", |_| None).is_err());
        assert!(read("color(cmyk 1 2 3)", |_| None).is_err());
        assert!(read("transparent", |_| None).is_err());
        assert!(read("300 0 0", |_| None).is_err());
        assert!(matches!(read("teerschwarz", |_| None), Ok(Read::Unknown)));
        assert!(matches!(read("red(ryb)", |_| None), Ok(Read::Unknown)));
    }

    #[test]
    fn round_trips_hex_through_lab_and_oklab() {
        for rgb in [
            [0, 0, 0],
            [255, 255, 255],
            [255, 132, 147],
            [12, 200, 77],
            [128, 128, 128],
        ] {
            let lin = rgb8_to_linear(rgb);
            assert_eq!(to_rgb8(oklab_to_linear(linear_to_oklab(lin))), rgb);
            let lab = xyz_to_lab_with(linear_to_xyz(lin), D65);
            let back = mul(&XYZ_TO_LIN_SRGB, lab_to_xyz_with(lab, D65));
            assert_eq!(to_rgb8(back), rgb);
        }
        assert_eq!(hex([255, 132, 147]), "#ff8493");
    }
}

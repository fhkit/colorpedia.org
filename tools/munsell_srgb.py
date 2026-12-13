"""Munsell notation -> sRGB hex, with CSS Color 4 gamut mapping.

Used for the ISCC-NBS centroid colors (data/sources/en_iscc_nbs_centroids.json), which are defined
in Munsell, not in RGB. Run it to re-derive and verify every hex from its Munsell notation:

    pip install colour-science==0.4.7 numpy scipy
    python3 tools/munsell_srgb.py data/sources/en_iscc_nbs_centroids.json          # verify
    python3 tools/munsell_srgb.py --write data/sources/en_iscc_nbs_centroids.json  # rewrite hex

(tools/colorpedia.py itself needs only the Python standard library; this helper does not.)

Pipeline
  1. Munsell renotation (Newhall, Nickerson & Judd 1943; ASTM D1535 value scale)
     -> CIE xyY, Illuminant C, CIE 1931 2-degree observer   (colour-science)
  2. Bradford chromatic adaptation C -> D65
  3. XYZ (D65) -> linear sRGB (IEC 61966-2-1 matrix)
  4. Out of gamut? CSS Color 4 gamut mapping: binary search on OKLCh chroma at
     constant lightness and hue until the clipped colour is within dE_OK 0.02
  5. sRGB transfer function, round to 8 bits.

Specs whose chroma lies beyond the renotation data cannot be interpolated by
colour-science; their chroma is lowered in 0.1 steps until it can. Such
colours are far outside sRGB anyway, so step 4 decides the result.
"""
import json
import sys
import re
import warnings

import numpy as np
import colour

warnings.filterwarnings("ignore")

C_XY = np.array([0.31006, 0.31616])   # CIE Illuminant C, 2 degrees
D65_XY = np.array([0.31270, 0.32900])

M_XYZ_TO_LSRGB = np.array([
    [3.2409699419045226, -1.5373831775700939, -0.4986107602930034],
    [-0.9692436362808796, 1.8759675015077202, 0.04155505740717559],
    [0.05563007969699366, -0.20397695888897652, 1.0569715142428786],
])


def _lin_to_srgb(c):
    c = np.asarray(c, dtype=float)
    a = np.abs(c)
    return np.where(a <= 0.0031308, 12.92 * c, np.sign(c) * (1.055 * a ** (1 / 2.4) - 0.055))


# --- OKLab (Ottosson), on linear sRGB ------------------------------------------
def _lsrgb_to_oklab(rgb):
    r, g, b = rgb
    l = 0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b
    m = 0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b
    s = 0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b
    l, m, s = np.cbrt(l), np.cbrt(m), np.cbrt(s)
    return np.array([0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
                     1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
                     0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s])


def _oklab_to_lsrgb(lab):
    L, a, b = lab
    l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3
    m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3
    s = (L - 0.0894841775 * a - 1.2914855480 * b) ** 3
    return np.array([4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
                     -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
                     -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s])


def _in_gamut(rgb, eps=1e-6):
    return bool(np.all(rgb >= -eps) and np.all(rgb <= 1 + eps))


def gamut_map_css4(lrgb):
    """CSS Color 4 section 13.2 (binary search in OKLCh, JND 0.02); input/output linear sRGB."""
    if _in_gamut(lrgb):
        return np.clip(lrgb, 0, 1), False
    lab = _lsrgb_to_oklab(lrgb)
    L = lab[0]
    if L >= 1:
        return np.array([1.0, 1.0, 1.0]), True
    if L <= 0:
        return np.array([0.0, 0.0, 0.0]), True
    C = float(np.hypot(lab[1], lab[2]))
    h = float(np.arctan2(lab[2], lab[1]))
    JND, EPS = 0.02, 0.0001

    def at(chroma):
        return _oklab_to_lsrgb(np.array([L, chroma * np.cos(h), chroma * np.sin(h)]))

    def de_ok(x, y):
        return float(np.linalg.norm(_lsrgb_to_oklab(x) - _lsrgb_to_oklab(y)))

    clipped = np.clip(at(C), 0, 1)
    if de_ok(clipped, at(C)) < JND:
        return clipped, True
    lo, hi, min_in_gamut = 0.0, C, True
    current = at(C)
    while hi - lo > EPS:
        chroma = (lo + hi) / 2
        current = at(chroma)
        if min_in_gamut and _in_gamut(current):
            lo = chroma
            continue
        clipped = np.clip(current, 0, 1)
        e = de_ok(clipped, current)
        if e < JND:
            if JND - e < EPS:
                return clipped, True
            min_in_gamut = False
            lo = chroma
        else:
            hi = chroma
    return np.clip(current, 0, 1), True


def parse_spec(spec):
    """'5R 4/15' or 'N 3.5/' -> canonical string colour-science accepts."""
    s = spec.strip()
    m = re.fullmatch(r"N\s*(\d+(?:\.\d+)?)\s*(?:/\s*(?:0(?:\.0+)?)?)?", s)
    if m:
        return f"N{float(m.group(1)):g}"
    m = re.fullmatch(r"(\d+(?:\.\d+)?)\s*(RP|YR|GY|BG|PB|R|Y|G|B|P)\s*(\d+(?:\.\d+)?)\s*/\s*(\d+(?:\.\d+)?)", s)
    if not m:
        raise ValueError(f"bad Munsell spec {spec!r}")
    hue, fam, value, chroma = m.groups()
    return f"{float(hue):g}{fam} {float(value):g}/{float(chroma):g}"


def munsell_to_xyY(spec):
    """xyY (Illuminant C, Y relative to the perfect diffuser, 0..~1.03); also the chroma used."""
    canon = parse_spec(spec)
    m = re.fullmatch(r"([\d.]+[A-Z]+) ([\d.]+)/([\d.]+)", canon)
    if not m:
        return np.asarray(colour.munsell_colour_to_xyY(canon), dtype=float), None
    head, value, chroma = m.group(1), float(m.group(2)), float(m.group(3))
    c = chroma
    while c > 0:
        try:
            xyY = np.asarray(colour.munsell_colour_to_xyY(f"{head} {value:g}/{c:g}"), dtype=float)
            return xyY, c
        except Exception:
            c = round(c - 0.1, 1)
    return np.asarray(colour.munsell_colour_to_xyY(f"N{value:g}"), dtype=float), 0.0


def munsell_to_srgb(spec):
    """Returns (hex, info dict)."""
    xyY, chroma_used = munsell_to_xyY(spec)
    XYZ_C = colour.xyY_to_XYZ(xyY)
    XYZ_D65 = colour.adaptation.chromatic_adaptation_VonKries(
        XYZ_C, colour.xy_to_XYZ(C_XY), colour.xy_to_XYZ(D65_XY), transform="Bradford")
    lrgb = M_XYZ_TO_LSRGB @ np.asarray(XYZ_D65, dtype=float)
    mapped, was_mapped = gamut_map_css4(lrgb)
    srgb = _lin_to_srgb(mapped)
    rgb8 = [int(round(float(v) * 255)) for v in np.clip(srgb, 0, 1)]
    hx = "#%02x%02x%02x" % tuple(rgb8)
    return hx, {"xyY_C": [round(float(v), 5) for v in xyY], "gamut_mapped": was_mapped,
                "chroma_used": chroma_used}


def main(argv):
    write = "--write" in argv
    paths = [a for a in argv if a != "--write"]
    if not paths:
        sys.exit(__doc__)
    changed = 0
    for path in paths:
        doc = json.loads(open(path, encoding="utf-8").read())
        for item in doc["colors"]:
            if "munsell" not in item:
                continue
            hx, info = munsell_to_srgb(item["munsell"])
            if hx != item["hex"] or bool(info["gamut_mapped"]) != bool(item.get("gamut_mapped")):
                changed += 1
                print(f"{path}: {item['name']}: {item['munsell']} -> {hx} (file has {item['hex']})")
                item["hex"] = hx
                if info["gamut_mapped"]:
                    item["gamut_mapped"] = True
                else:
                    item.pop("gamut_mapped", None)
        if write:
            with open(path, "w", encoding="utf-8") as f:
                f.write(json.dumps(doc, ensure_ascii=False, indent=1))
    print(f"{changed} difference(s)" + (" written" if write and changed else ""))
    return 1 if changed and not write else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

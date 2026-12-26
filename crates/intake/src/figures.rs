//! Figures written in a product name. Only what is written with its unit is read.

const FOOT_UM: i64 = 304_800;
const INCH_UM: i64 = 25_400;

/// Text with every foot mark as `'` and inch mark as `"`.
fn marks(name: &str) -> String {
    name.to_lowercase()
        .replace("''", "\"")
        .replace(['’', '′', '‘'], "'")
        .replace(['”', '“', '″'], "\"")
        .replace("''", "\"")
        .replace('×', "x")
        .replace(" pouces", "\"")
        .replace(" po ", "\" ")
        .replace(" inch", "\"")
        .replace(" pieds", "'")
        .replace(" pi", "'")
        .replace(" ft", "'")
}

/// A decimal number at the start of `s`, in thousandths, and what follows.
fn number(s: &str) -> Option<(i64, &str)> {
    let whole: String = s.chars().take_while(char::is_ascii_digit).collect();
    if whole.is_empty() || whole.len() > 6 {
        return None;
    }
    let mut rest = &s[whole.len()..];
    let mut milli = whole.parse::<i64>().ok()? * 1000;
    if let Some(d) = rest.strip_prefix(['.', ',']) {
        let dec: String = d.chars().take_while(char::is_ascii_digit).collect();
        if !dec.is_empty() {
            milli += format!("{dec:0<3}")[..3].parse::<i64>().ok()?;
            rest = &d[dec.len()..];
        }
    }
    Some((milli, rest))
}

/// One side of a size: its value and unit (`None` when no mark is written).
fn side(s: &str) -> Option<(i64, Option<i64>, &str)> {
    let (v, rest) = number(s)?;
    let Some(after) = rest.trim_start().strip_prefix('\'') else {
        return Some(match rest.strip_prefix('"') {
            Some(after) => (v * INCH_UM / 1000, Some(INCH_UM), after),
            None => (v, None, rest),
        });
    };
    let um = v * FOOT_UM / 1000;
    if let Some((i, r)) = number(after.trim_start_matches([' ', '-']))
        && let Some(r) = r.strip_prefix('"')
    {
        return Some((um + i * INCH_UM / 1000, Some(FOOT_UM), r));
    }
    Some((um, Some(FOOT_UM), after))
}

/// `9' x 16'`, `4.5 x 16'`, `6'9" x 12'`: (width, height) in micrometres, the larger side
/// being the width. A side without a mark takes the other one's; no mark at all is a ratio.
pub fn feet_size(name: &str) -> Option<(i64, i64)> {
    let t = marks(name);
    let starts = t.char_indices().filter(|(i, c)| {
        c.is_ascii_digit()
            && !t[..*i].ends_with(|p: char| p.is_ascii_digit() || p == '.' || p == ',')
    });
    for (i, _) in starts {
        let Some((a, ua, rest)) = side(&t[i..]) else {
            continue;
        };
        let rest = rest.trim_start();
        let Some(rest) = rest.strip_prefix('x') else {
            continue;
        };
        let Some((b, ub, after)) = side(rest.trim_start()) else {
            continue;
        };
        // "2 x 10' x 17'": two screens, not a side of 2.
        let more = after.trim_start().strip_prefix('x').map(str::trim_start);
        if ua.is_none() && more.is_some_and(|m| m.starts_with(|c: char| c.is_ascii_digit())) {
            continue;
        }
        let (a, b) = match (ua, ub) {
            (Some(_), Some(_)) => (a, b),
            (Some(u), None) => (a, b * u / 1000),
            (None, Some(u)) => (a * u / 1000, b),
            (None, None) => continue,
        };
        if a > 0 && b > 0 {
            return Some((a.max(b), a.min(b)));
        }
    }
    None
}

/// The diagonal of a display (`55"`, `55''`), whole inches.
pub fn diagonal_inches(name: &str) -> Option<u32> {
    let t = marks(name);
    let (before, _) = t.split_once('"')?;
    let digits: String = before
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    digits.parse().ok().filter(|d| (10..=200).contains(d))
}

/// A lens throw ratio in thousandths (min, max): `1.3@1.8`, `1.16 - 1.49:1`, `0.67:1`.
pub fn throw_range(name: &str) -> Option<(u32, u32)> {
    let t = name.to_lowercase();
    let ok = |v: i64| (100..=20_000).contains(&v).then_some(v as u32);
    let starts = t.char_indices().filter(|(i, c)| {
        c.is_ascii_digit() && !t[..*i].ends_with(|p: char| p.is_alphanumeric() || p == '.')
    });
    for (i, _) in starts {
        let Some((a, rest)) = number(&t[i..]) else {
            continue;
        };
        let decimal = |s: &str, r: &str| s[..s.len() - r.len()].contains(['.', ',']);
        let a_dec = decimal(&t[i..], rest);
        let r = rest.trim_start();
        let r = r.strip_prefix(":1").map_or(r, str::trim_start);
        let sep = ["@", "-", "–", "à ", "a ", "to "]
            .iter()
            .find_map(|s| r.strip_prefix(s));
        if let Some(b_txt) = sep.map(str::trim_start)
            && let Some((b, b_rest)) = number(b_txt)
            && (a_dec || decimal(b_txt, b_rest))
            && let (Some(a), Some(b)) = (ok(a), ok(b))
            && a <= b
        {
            return Some((a, b));
        }
        if a_dec && rest.trim_start().starts_with(":1") {
            return ok(a).map(|a| (a, a));
        }
    }
    // "Lentille 0.67 pour projecteur": the figure right after the word is the ratio.
    let after = ["lentille ", "lens ", "objectif "]
        .iter()
        .find_map(|w| t.strip_prefix(w))?;
    let (v, rest) = number(after.trim_start())?;
    let written = &after.trim_start()[..after.trim_start().len() - rest.len()];
    (written.contains(['.', ',']) && (rest.is_empty() || rest.starts_with(' ')))
        .then(|| ok(v).map(|v| (v, v)))
        .flatten()
}

/// Pixels implied by a format word (`4K`, `WUXGA`, `HD`). An assumption to confirm: a name
/// does not state the raster.
pub fn pixels(name: &str) -> Option<(u32, u32)> {
    let t = cablepath_pullsheet::normalize(name);
    let has = |w: &str| t.split(' ').any(|x| x == w);
    if has("4k") || has("uhd") {
        Some((3840, 2160))
    } else if has("wuxga") {
        Some((1920, 1200))
    } else if has("hd") || has("1080p") || has("fhd") {
        Some((1920, 1080))
    } else {
        None
    }
}

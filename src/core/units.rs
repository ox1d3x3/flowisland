//! "10 km in miles", "72 f to c", "255 in hex": turning one measure into another.

/// Name as it is shown, what it may be typed as, and how much of the base unit one is.
type Unit = (&'static str, &'static [&'static str], f64);
/// The units of one kind, and what each turns into where nothing was asked for.
type Kind = (&'static [Unit], &'static [(&'static str, &'static str)]);

const KINDS: &[Kind] = &[
    (&[
        ("mm", &["millimetre", "millimeter", "millimetres", "millimeters"], 0.001),
        ("cm", &["centimetre", "centimeter", "centimetres", "centimeters"], 0.01),
        ("m", &["metre", "meter", "metres", "meters"], 1.0),
        ("km", &["kilometre", "kilometer", "kilometres", "kilometers", "kms"], 1000.0),
        ("in", &["inch", "inches", "\""], 0.0254),
        ("ft", &["foot", "feet", "'"], 0.3048),
        ("yd", &["yard", "yards"], 0.9144),
        ("mi", &["mile", "miles"], 1609.344),
        ("nmi", &["nautical"], 1852.0),
    ], &[("mm", "in"), ("cm", "in"), ("m", "ft"), ("km", "mi"), ("in", "cm"), ("ft", "m"), ("yd", "m"), ("mi", "km"), ("nmi", "km")]),
    (&[
        ("mg", &["milligram", "milligrams"], 1e-6),
        ("g", &["gram", "grams"], 0.001),
        ("kg", &["kilo", "kilos", "kilogram", "kilograms", "kgs"], 1.0),
        ("t", &["tonne", "tonnes", "ton", "tons"], 1000.0),
        ("oz", &["ounce", "ounces"], 0.028349523125),
        ("lb", &["lbs", "pound", "pounds"], 0.45359237),
        ("st", &["stone", "stones"], 6.35029318),
    ], &[("g", "oz"), ("kg", "lb"), ("t", "lb"), ("oz", "g"), ("lb", "kg"), ("st", "kg")]),
    (&[
        ("ml", &["millilitre", "milliliter", "millilitres", "milliliters"], 0.001),
        ("l", &["litre", "liter", "litres", "liters"], 1.0),
        ("gal", &["gallon", "gallons"], 3.785411784),
        ("qt", &["quart", "quarts"], 0.946352946),
        ("pt", &["pint", "pints"], 0.473176473),
        ("cup", &["cups"], 0.2365882365),
        ("fl oz", &["floz"], 0.0295735295625),
        ("tbsp", &["tablespoon", "tablespoons"], 0.01478676478125),
        ("tsp", &["teaspoon", "teaspoons"], 0.00492892159375),
    ], &[("ml", "fl oz"), ("l", "gal"), ("gal", "l"), ("qt", "l"), ("pt", "ml"), ("cup", "ml"), ("fl oz", "ml"), ("tbsp", "ml"), ("tsp", "ml")]),
    (&[
        ("m/s", &["mps"], 1.0),
        ("km/h", &["kmh", "kph", "kmph"], 1.0 / 3.6),
        ("mph", &["mi/h"], 0.44704),
        ("knots", &["knot", "kn", "kt", "kts"], 0.514444444444444),
    ], &[("m/s", "km/h"), ("km/h", "mph"), ("mph", "km/h"), ("knots", "km/h")]),
    (&[
        ("B", &["byte", "bytes"], 1.0),
        ("KB", &["kilobyte", "kilobytes"], 1e3),
        ("MB", &["megabyte", "megabytes"], 1e6),
        ("GB", &["gigabyte", "gigabytes"], 1e9),
        ("TB", &["terabyte", "terabytes"], 1e12),
        ("KiB", &["kibibyte"], 1024.0),
        ("MiB", &["mebibyte"], 1_048_576.0),
        ("GiB", &["gibibyte"], 1_073_741_824.0),
        ("TiB", &["tebibyte"], 1_099_511_627_776.0),
    ], &[("MB", "MiB"), ("GB", "GiB"), ("TB", "TiB"), ("KiB", "KB"), ("MiB", "MB"), ("GiB", "GB"), ("TiB", "TB")]),
    (&[
        ("m²", &["m2", "sqm"], 1.0),
        ("ft²", &["ft2", "sqft"], 0.09290304),
        ("km²", &["km2", "sqkm"], 1e6),
        ("ha", &["hectare", "hectares"], 1e4),
        ("acres", &["acre"], 4046.8564224),
    ], &[("m²", "ft²"), ("ft²", "m²"), ("km²", "ha"), ("ha", "acres"), ("acres", "ha")]),
    (&[
        ("ms", &["millisecond", "milliseconds"], 0.001),
        ("s", &["sec", "secs", "second", "seconds"], 1.0),
        ("min", &["mins", "minute", "minutes"], 60.0),
        ("h", &["hr", "hrs", "hour", "hours"], 3600.0),
        ("days", &["d", "day"], 86_400.0),
        ("weeks", &["week", "wk"], 604_800.0),
        ("years", &["year", "yr"], 31_557_600.0),
    ], &[]), // "10 min" alone is a timer.
    (&[
        ("kPa", &[], 1e3),
        ("bar", &["bars"], 1e5),
        ("psi", &[], 6894.757293168),
        ("atm", &[], 101_325.0),
    ], &[("kPa", "psi"), ("bar", "psi"), ("psi", "bar"), ("atm", "bar")]),
    (&[
        ("kJ", &[], 1.0),
        ("kcal", &["cal", "calories"], 4.184),
        ("kWh", &[], 3600.0),
    ], &[("kJ", "kcal"), ("kcal", "kJ"), ("kWh", "kJ")]),
];

/// The amount and its unit, ready to be shown. None if it is no such question.
pub fn turn(q: &str) -> Option<(f64, &'static str)> {
    let (v, rest) = amount(q.trim())?;
    let low = rest.to_lowercase();
    // "in" is both a unit and the word between two.
    let words: Vec<&str> = low.split_whitespace().collect();
    let (from, to) = match words.iter().enumerate().skip(1).find(|w| matches!(*w.1, "to" | "in" | "as" | "=" | "->" | "into")) {
        Some((i, _)) => (words[..i].join(" "), words[i + 1..].join(" ")),
        None if words.len() == 2 && low != "fl oz" => (words[0].into(), words[1].into()), // "10 km miles"
        None => (low.clone(), String::new()),
    };
    if let Some(a) = heat(v, &from, &to) {
        return Some(a);
    }
    for (units, usual) in KINDS {
        let of = |s: &str| units.iter().find(|u| u.0.to_lowercase() == s || u.1.contains(&s));
        let Some(a) = of(&from) else { continue };
        let b = if to.is_empty() { of(&usual.iter().find(|u| u.0 == a.0)?.1.to_lowercase())? } else { of(&to)? };
        return (a.0 != b.0).then(|| (v * a.2 / b.2, b.0));
    }
    None
}

fn heat(v: f64, from: &str, to: &str) -> Option<(f64, &'static str)> {
    let of = |s: &str| match s.trim_start_matches('°').trim_start_matches("degrees").trim() {
        "c" | "celsius" => Some('c'),
        "f" | "fahrenheit" => Some('f'),
        "k" | "kelvin" => Some('k'),
        _ => None,
    };
    let a = of(from)?;
    let b = if to.is_empty() { if a == 'c' { 'f' } else { 'c' } } else { of(to)? };
    let c = match a { 'c' => v, 'f' => (v - 32.0) / 1.8, _ => v - 273.15 };
    match b {
        _ if a == b => None,
        'c' => Some((c, "°C")),
        'f' => Some((c * 1.8 + 32.0, "°F")),
        _ => Some((c + 273.15, "K")),
    }
}

/// The number a text begins with.
fn amount(q: &str) -> Option<(f64, &str)> {
    let n = q.char_indices().find(|(i, c)| !(c.is_ascii_digit() || matches!(c, '.' | ',') || *i == 0 && *c == '-')).map_or(q.len(), |c| c.0);
    let s = &q[..n];
    // Thousands in "1,250", and otherwise decimals.
    let s = match s.rsplit_once(',') {
        Some((_, f)) if f.len() != 3 && !s.contains('.') => s.replace(',', "."),
        _ => s.replace(',', ""),
    };
    Some((s.parse().ok()?, q[n..].trim())).filter(|a| !a.1.is_empty())
}

/// "255 in hex", "0xff", "0b101 to hex".
pub fn base(q: &str) -> Option<String> {
    let low = q.trim().to_lowercase();
    let mut w = low.split_whitespace();
    let first = w.next()?;
    let to = match (w.next(), w.next(), w.next()) {
        (None, ..) => None,
        (Some("in" | "to" | "as"), Some(t), None) => Some(t),
        _ => return None,
    };
    let (n, known) = if let Some(h) = first.strip_prefix("0x") {
        (u64::from_str_radix(h, 16).ok()?, true)
    } else if let Some(b) = first.strip_prefix("0b") {
        (u64::from_str_radix(b, 2).ok()?, true)
    } else {
        (first.parse().ok()?, false)
    };
    Some(match to {
        None if known => n.to_string(),
        Some("dec" | "decimal") if known => n.to_string(),
        Some("hex" | "hexadecimal") => format!("0x{n:X}"),
        Some("bin" | "binary") => format!("0b{n:b}"),
        Some("oct" | "octal") => format!("0o{n:o}"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_measures() {
        for (q, v, u) in [
            ("10 km in miles", 6.21371, "mi"), ("10km", 6.21371, "mi"), ("5 in to cm", 12.7, "cm"), ("5 in in cm", 12.7, "cm"), ("72 f to c", 22.2222, "°C"), ("-40 c", -40.0, "°F"), ("20°c", 68.0, "°F"),
            ("1,5 kg in g", 1500.0, "g"), ("1,500 g to kg", 1.5, "kg"), ("2 gb in mb", 2000.0, "MB"), ("1 tb", 0.909495, "TiB"), ("100 kmh in mph", 62.1371, "mph"), ("90 min to h", 1.5, "h"), ("8 fl oz in ml", 236.588, "ml"), ("3 acres in ha", 1.21406, "ha"), ("10 in cm", 25.4, "cm"), ("10 miles km", 16.09344, "km"),
        ] {
            let (a, b) = turn(q).unwrap_or_else(|| panic!("{q}"));
            assert!((a - v).abs() < 1e-3 && b == u, "{q}: {a} {b}");
        }
        for q in ["10", "km", "10 min", "10 apples", "10 km to kg", "10 m to m", "5 in the morning", "", "7 zip", "1.2.3 km", "-"] {
            assert_eq!(turn(q), None, "{q}");
        }
    }

    #[test]
    fn turns_bases() {
        for (q, a) in [("255 in hex", "0xFF"), ("0xff", "255"), ("0b101 to hex", "0x5"), ("10 in binary", "0b1010"), ("0x10 in decimal", "16")] {
            assert_eq!(base(q).as_deref(), Some(a), "{q}");
        }
        for q in ["255", "hex", "0x", "0xgg", "255 in", "10 in cm", "10 in decimal", "99999999999999999999999 in hex"] {
            assert_eq!(base(q), None, "{q}");
        }
    }
}

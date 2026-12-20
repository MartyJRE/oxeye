//! Locale-independent re-implementations of the `java.lang` parsing routines the Java app relies on,
//! so that accepted/rejected inputs match exactly.

/// `String.split(" ")`: keeps leading and inner empty strings, drops trailing ones.
pub fn java_split_space(s: &str) -> Vec<&str> {
    if !s.contains(' ') {
        return vec![s];
    }
    let mut parts: Vec<&str> = s.split(' ').collect();
    while parts.last().is_some_and(|p| p.is_empty()) {
        parts.pop();
    }
    parts
}

/// `Integer.parseInt(s)` for ASCII input.
pub fn parse_java_int(s: &str) -> Option<i32> {
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<i32>().ok()
}

/// `Double.parseDouble(s)`: trims chars <= U+0020, accepts `NaN`, `Infinity`, hex floats and `d`/`f` suffixes.
pub fn parse_java_double(s: &str) -> Option<f64> {
    let t = s.trim_matches(|c: char| c <= ' ');
    let (negative, body) = match t.as_bytes().first()? {
        b'-' => (true, &t[1..]),
        b'+' => (false, &t[1..]),
        _ => (false, t),
    };
    let magnitude = match body {
        "NaN" => return Some(f64::NAN),
        "Infinity" => f64::INFINITY,
        _ if body.starts_with("0x") || body.starts_with("0X") => parse_hex_float(&body[2..])?,
        _ => parse_decimal(body)?,
    };
    Some(if negative { -magnitude } else { magnitude })
}

fn strip_type_suffix(s: &str) -> &str {
    s.strip_suffix(['f', 'F', 'd', 'D']).unwrap_or(s)
}

fn parse_decimal(body: &str) -> Option<f64> {
    let body = strip_type_suffix(body);
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(i) => (&body[..i], Some(&body[i + 1..])),
        None => (body, None),
    };
    let (int_part, frac_part) = match mantissa.split_once('.') {
        Some((i, f)) => (i, f),
        None => (mantissa, ""),
    };
    if !all_ascii_digits(int_part) || !all_ascii_digits(frac_part) {
        return None;
    }
    if int_part.is_empty() && frac_part.is_empty() {
        return None;
    }
    let mut normalized = format!(
        "{}.{}",
        if int_part.is_empty() { "0" } else { int_part },
        if frac_part.is_empty() { "0" } else { frac_part }
    );
    if let Some(exp) = exponent {
        let exp_digits = exp.strip_prefix(['+', '-']).unwrap_or(exp);
        if exp_digits.is_empty() || !all_ascii_digits(exp_digits) {
            return None;
        }
        normalized.push('e');
        normalized.push_str(exp);
    }
    normalized.parse::<f64>().ok()
}

fn all_ascii_digits(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_digit())
}

/// Parses the part after `0x`: `hex [. hex] p [+-] digits [fFdD]`, with at least one hex digit overall.
fn parse_hex_float(rest: &str) -> Option<f64> {
    let rest = strip_type_suffix(rest);
    let p = rest.find(['p', 'P'])?;
    let (mantissa, exp) = (&rest[..p], &rest[p + 1..]);
    let exp_digits = exp.strip_prefix(['+', '-']).unwrap_or(exp);
    if exp_digits.is_empty() || !all_ascii_digits(exp_digits) {
        return None;
    }
    let (int_part, frac_part) = match mantissa.split_once('.') {
        Some((i, f)) => (i, f),
        None => (mantissa, ""),
    };
    if int_part.is_empty() && frac_part.is_empty() {
        return None;
    }
    if !int_part.bytes().all(|b| b.is_ascii_hexdigit())
        || !frac_part.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return None;
    }
    let mut bits: u64 = 0;
    let mut sticky = false;
    // Binary exponent adjustment: each dropped integer digit adds 4, each kept fraction digit subtracts 4.
    let mut exp2: i64 = 0;
    for (digit, is_fraction) in int_part
        .bytes()
        .map(|b| (b, false))
        .chain(frac_part.bytes().map(|b| (b, true)))
    {
        let v = (digit as char).to_digit(16).unwrap() as u64;
        if bits >> 56 == 0 {
            bits = (bits << 4) | v;
            if is_fraction {
                exp2 -= 4;
            }
        } else {
            sticky |= v != 0;
            if !is_fraction {
                exp2 += 4;
            }
        }
    }
    if bits == 0 {
        return Some(0.0);
    }
    if sticky {
        bits |= 1;
    }
    let explicit_exp: i64 = exp.parse::<i64>().unwrap_or(if exp.starts_with('-') {
        -100_000
    } else {
        100_000
    });
    let total = (exp2 + explicit_exp).clamp(-5000, 5000) as i32;
    Some(ldexp(bits as f64, total))
}

fn ldexp(mut x: f64, mut exp: i32) -> f64 {
    while exp > 1000 {
        x *= 2f64.powi(1000);
        exp -= 1000;
        if x.is_infinite() {
            return x;
        }
    }
    while exp < -1000 {
        x *= 2f64.powi(-1000);
        exp += 1000;
        if x == 0.0 {
            return x;
        }
    }
    x * 2f64.powi(exp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_matches_java() {
        assert_eq!(java_split_space(""), vec![""]);
        assert_eq!(java_split_space(" "), Vec::<&str>::new());
        assert_eq!(java_split_space("a b "), vec!["a", "b"]);
        assert_eq!(java_split_space(" a"), vec!["", "a"]);
        assert_eq!(java_split_space("a  b"), vec!["a", "", "b"]);
    }

    #[test]
    fn double_accepts_java_forms() {
        for (s, v) in [
            ("1.5", 1.5),
            ("-1.5", -1.5),
            ("+2", 2.0),
            (".5", 0.5),
            ("5.", 5.0),
            ("1e3", 1000.0),
            ("1.5f", 1.5),
            ("2D", 2.0),
            (" 7\t", 7.0),
            ("0x1p3", 8.0),
            ("0x1.8p1", 3.0),
            ("-0x.8P0", -0.5),
            ("Infinity", f64::INFINITY),
            ("-Infinity", f64::NEG_INFINITY),
        ] {
            assert_eq!(parse_java_double(s), Some(v), "{s}");
        }
        assert!(parse_java_double("NaN").unwrap().is_nan());
    }

    #[test]
    fn double_rejects_what_java_rejects() {
        for s in [
            "",
            " ",
            ".",
            "e5",
            "1e",
            "1e+",
            "nan",
            "inf",
            "infinity",
            "NAN",
            "1_0",
            "0x1",
            "0xp1",
            "1,5",
            "--1",
            "1.5ff",
            "NaNf",
            "Infinityd",
            "１",
            "1 2",
        ] {
            assert_eq!(parse_java_double(s), None, "{s}");
        }
    }

    #[test]
    fn int_matches_java() {
        assert_eq!(parse_java_int("-5"), Some(-5));
        assert_eq!(parse_java_int("+5"), Some(5));
        assert_eq!(parse_java_int("2147483647"), Some(i32::MAX));
        assert_eq!(parse_java_int("2147483648"), None);
        for s in ["", "+", "-", "1.0", " 1", "1 ", "0x1", "1e1"] {
            assert_eq!(parse_java_int(s), None, "{s}");
        }
    }
}

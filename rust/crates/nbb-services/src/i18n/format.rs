//! The subset of `java.util.Formatter` that `I18n.get(key, args...)` relies on:
//! `%s %S %d %f %n %%` with argument indices, flags, width and precision.

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    Str(String),
    Int(i64),
    Float(f64),
}

impl From<&str> for Arg {
    fn from(s: &str) -> Self {
        Arg::Str(s.to_owned())
    }
}
impl From<String> for Arg {
    fn from(s: String) -> Self {
        Arg::Str(s)
    }
}
impl From<i32> for Arg {
    fn from(v: i32) -> Self {
        Arg::Int(v as i64)
    }
}
impl From<i64> for Arg {
    fn from(v: i64) -> Self {
        Arg::Int(v)
    }
}
impl From<f64> for Arg {
    fn from(v: f64) -> Self {
        Arg::Float(v)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormatError {
    UnknownConversion(String),
    MissingArgument(String),
    ConversionMismatch { conversion: char, arg: &'static str },
    IllegalFlags(String),
    MissingWidth(String),
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FormatError::UnknownConversion(s) => write!(f, "Conversion = '{s}'"),
            FormatError::MissingArgument(s) => write!(f, "Format specifier '{s}'"),
            FormatError::ConversionMismatch { conversion, arg } => write!(f, "{conversion} != {arg}"),
            FormatError::IllegalFlags(s) => write!(f, "Flags = '{s}'"),
            FormatError::MissingWidth(s) => write!(f, "Format specifier '{s}'"),
        }
    }
}

impl std::error::Error for FormatError {}

/// Separators of the locale `String.format` runs under (Java uses the JVM default locale).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumberLocale {
    pub decimal_separator: char,
    pub grouping_separator: char,
}

impl NumberLocale {
    pub const US: NumberLocale = NumberLocale { decimal_separator: '.', grouping_separator: ',' };
}

pub fn format(template: &str, args: &[Arg]) -> Result<String, FormatError> {
    format_with(NumberLocale::US, template, args)
}

pub fn format_with(locale: NumberLocale, template: &str, args: &[Arg]) -> Result<String, FormatError> {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    let mut next_ordinary = 0usize;
    let mut last_index: Option<usize> = None;
    while let Some(pos) = rest.find('%') {
        out.push_str(&rest[..pos]);
        let spec = parse_spec(&rest[pos..])?;
        rest = &rest[pos + spec.len..];
        match spec.conversion {
            'n' => {
                out.push('\n');
                continue;
            }
            '%' => {
                out.push_str(&pad(&spec, "%".to_owned()));
                continue;
            }
            _ => {}
        }
        let index = if spec.relative {
            last_index.ok_or_else(|| FormatError::MissingArgument(spec.text.clone()))?
        } else if let Some(i) = spec.index {
            i - 1
        } else {
            let i = next_ordinary;
            next_ordinary += 1;
            i
        };
        last_index = Some(index);
        let arg = args.get(index).ok_or_else(|| FormatError::MissingArgument(spec.text.clone()))?;
        let body = match spec.conversion {
            's' | 'S' => format_string(&spec, arg, locale),
            'd' => format_int(&spec, arg, locale)?,
            'f' => format_float(&spec, arg, locale)?,
            _ => return Err(FormatError::UnknownConversion(spec.conversion.to_string())),
        };
        out.push_str(&body);
    }
    out.push_str(rest);
    Ok(out)
}

/// One `%...` specifier, as matched by `java.util.Formatter`'s own grammar.
#[derive(Debug, Clone, Default)]
pub struct Spec {
    pub text: String,
    pub len: usize,
    pub index: Option<usize>,
    pub relative: bool,
    pub left_justify: bool,
    pub alternate: bool,
    pub plus: bool,
    pub leading_space: bool,
    pub zero_pad: bool,
    pub group: bool,
    pub paren: bool,
    pub width: Option<usize>,
    pub precision: Option<usize>,
    pub date_time: Option<char>,
    pub conversion: char,
}

/// Parses the specifier at the start of `s` (which starts with `%`).
pub fn parse_spec(s: &str) -> Result<Spec, FormatError> {
    let chars: Vec<char> = s.chars().collect();
    let mut i = 1;
    let mut spec = Spec::default();

    let digits_end =
        |from: usize| chars[from..].iter().position(|c| !c.is_ascii_digit()).map_or(chars.len(), |p| from + p);
    let end = digits_end(i);
    if end > i && end < chars.len() && chars[end] == '$' && chars[i] != '0' {
        spec.index = chars[i..end].iter().collect::<String>().parse().ok();
        i = end + 1;
    } else if chars.get(i) == Some(&'<') {
        spec.relative = true;
        i += 1;
    }
    let flags_start = i;
    while let Some(&c) = chars.get(i) {
        match c {
            '-' => spec.left_justify = true,
            '#' => spec.alternate = true,
            '+' => spec.plus = true,
            ' ' => spec.leading_space = true,
            '0' => spec.zero_pad = true,
            ',' => spec.group = true,
            '(' => spec.paren = true,
            _ => break,
        }
        i += 1;
    }
    let flags_text: String = chars[flags_start..i].iter().collect();
    let end = digits_end(i);
    if end > i {
        spec.width = chars[i..end].iter().collect::<String>().parse().ok();
        i = end;
    }
    if chars.get(i) == Some(&'.') {
        let end = digits_end(i + 1);
        if end > i + 1 {
            spec.precision = chars[i + 1..end].iter().collect::<String>().parse().ok();
            i = end;
        } else {
            return Err(FormatError::UnknownConversion(".".to_owned()));
        }
    }
    if matches!(chars.get(i), Some('t' | 'T')) && chars.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic()) {
        spec.date_time = Some(chars[i]);
        i += 1;
    }
    let Some(&conversion) = chars.get(i).filter(|c| c.is_ascii_alphabetic() || **c == '%') else {
        let shown = chars.get(i).map_or_else(|| "%".to_owned(), |c| c.to_string());
        return Err(FormatError::UnknownConversion(shown));
    };
    spec.conversion = conversion;
    spec.len = chars[..=i].iter().map(|c| c.len_utf8()).sum();
    spec.text = chars[..=i].iter().collect();

    if spec.left_justify && spec.width.is_none() {
        return Err(FormatError::MissingWidth(spec.text.clone()));
    }
    if spec.left_justify && spec.zero_pad {
        return Err(FormatError::IllegalFlags(flags_text));
    }
    if spec.plus && spec.leading_space {
        return Err(FormatError::IllegalFlags(flags_text));
    }
    if spec.zero_pad && spec.width.is_none() {
        return Err(FormatError::MissingWidth(spec.text.clone()));
    }
    Ok(spec)
}

fn arg_kind(arg: &Arg) -> &'static str {
    match arg {
        Arg::Str(_) => "java.lang.String",
        Arg::Int(_) => "java.lang.Integer",
        Arg::Float(_) => "java.lang.Double",
    }
}

fn pad(spec: &Spec, body: String) -> String {
    let len = body.chars().count();
    match spec.width {
        Some(w) if w > len => {
            let fill = " ".repeat(w - len);
            if spec.left_justify {
                body + &fill
            } else {
                fill + &body
            }
        }
        _ => body,
    }
}

fn format_string(spec: &Spec, arg: &Arg, locale: NumberLocale) -> String {
    let mut s = match arg {
        Arg::Str(s) => s.clone(),
        Arg::Int(v) => v.to_string(),
        Arg::Float(v) => java_double_to_string(*v, locale),
    };
    if let Some(p) = spec.precision {
        s = s.chars().take(p).collect();
    }
    if spec.conversion == 'S' {
        s = s.to_uppercase();
    }
    pad(spec, s)
}

fn group_digits(digits: &str, sep: char) -> String {
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(c);
    }
    out
}

/// Applies sign flags, zero padding and width to an unsigned digit string.
fn finish_number(spec: &Spec, negative: bool, magnitude: String, zero_pad_allowed: bool) -> String {
    let (prefix, suffix) = if negative {
        if spec.paren {
            ("(", ")")
        } else {
            ("-", "")
        }
    } else if spec.plus {
        ("+", "")
    } else if spec.leading_space {
        (" ", "")
    } else {
        ("", "")
    };
    let mut body = magnitude;
    if spec.zero_pad && zero_pad_allowed {
        let used = prefix.len() + suffix.len() + body.chars().count();
        if let Some(w) = spec.width.filter(|w| *w > used) {
            body = "0".repeat(w - used) + &body;
        }
    }
    pad(spec, format!("{prefix}{body}{suffix}"))
}

fn format_int(spec: &Spec, arg: &Arg, locale: NumberLocale) -> Result<String, FormatError> {
    let Arg::Int(v) = arg else {
        return Err(FormatError::ConversionMismatch { conversion: 'd', arg: arg_kind(arg) });
    };
    if spec.precision.is_some() {
        return Err(FormatError::UnknownConversion("d".to_owned()));
    }
    let mut digits = v.unsigned_abs().to_string();
    if spec.group {
        digits = group_digits(&digits, locale.grouping_separator);
    }
    Ok(finish_number(spec, *v < 0, digits, true))
}

fn format_float(spec: &Spec, arg: &Arg, locale: NumberLocale) -> Result<String, FormatError> {
    let Arg::Float(v) = arg else {
        return Err(FormatError::ConversionMismatch { conversion: 'f', arg: arg_kind(arg) });
    };
    if v.is_nan() {
        return Ok(pad(spec, "NaN".to_owned()));
    }
    if v.is_infinite() {
        return Ok(finish_number(spec, *v < 0.0, "Infinity".to_owned(), false));
    }
    let precision = spec.precision.unwrap_or(6);
    let negative = v.is_sign_negative();
    let (mut int_part, frac_part) = fixed_digits(v.abs(), precision);
    if spec.group {
        int_part = group_digits(&int_part, locale.grouping_separator);
    }
    let mut body = int_part;
    if precision > 0 || spec.alternate {
        body.push(locale.decimal_separator);
    }
    body.push_str(&frac_part);
    Ok(finish_number(spec, negative, body, true))
}

/// Fixed-point digits of the shortest round-trip representation, rounded half up, as
/// `sun.misc.FormattedFloatingDecimal` does (so `0.15` with one decimal gives `0.2`).
fn fixed_digits(v: f64, precision: usize) -> (String, String) {
    let sci = format!("{v:e}");
    let (mantissa, exp) = sci.split_once('e').expect("exponent");
    let exp: i32 = exp.parse().expect("exponent");
    let digits: Vec<u8> = mantissa.bytes().filter(u8::is_ascii_digit).map(|b| b - b'0').collect();

    let int_len = (exp + 1).max(0) as usize;
    let mut int_digits: Vec<u8> = Vec::new();
    let mut frac_digits: Vec<u8> = Vec::new();
    if exp >= 0 {
        for i in 0..int_len {
            int_digits.push(digits.get(i).copied().unwrap_or(0));
        }
        frac_digits.extend(digits.iter().skip(int_len));
    } else {
        int_digits.push(0);
        frac_digits.extend(std::iter::repeat_n(0, (-exp - 1) as usize));
        frac_digits.extend(&digits);
    }
    if v == 0.0 {
        int_digits = vec![0];
        frac_digits.clear();
    }

    let round_up = frac_digits.get(precision).is_some_and(|d| *d >= 5);
    frac_digits.resize(precision, 0);
    if round_up {
        let mut carry = true;
        for d in frac_digits.iter_mut().rev().chain(int_digits.iter_mut().rev()) {
            if !carry {
                break;
            }
            if *d == 9 {
                *d = 0;
            } else {
                *d += 1;
                carry = false;
            }
        }
        if carry {
            int_digits.insert(0, 1);
        }
    }
    let to_s = |d: &[u8]| d.iter().map(|d| (b'0' + d) as char).collect::<String>();
    (to_s(&int_digits), to_s(&frac_digits))
}

/// `Double.toString`.
pub fn java_double_to_string(v: f64, locale: NumberLocale) -> String {
    let _ = locale;
    if v.is_nan() {
        return "NaN".to_owned();
    }
    if v.is_infinite() {
        return if v < 0.0 { "-Infinity" } else { "Infinity" }.to_owned();
    }
    if v == 0.0 {
        return if v.is_sign_negative() { "-0.0" } else { "0.0" }.to_owned();
    }
    let sign = if v < 0.0 { "-" } else { "" };
    let a = v.abs();
    if (1e-3..1e7).contains(&a) {
        let s = format!("{a}");
        return if s.contains('.') { format!("{sign}{s}") } else { format!("{sign}{s}.0") };
    }
    let sci = format!("{a:e}");
    let (mantissa, exp) = sci.split_once('e').expect("exponent");
    let mantissa = if mantissa.contains('.') { mantissa.to_owned() } else { format!("{mantissa}.0") };
    format!("{sign}{mantissa}E{exp}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_conversions() {
        assert_eq!(format("%s: %d (%.1f%%)", &["a".into(), 3.into(), 12.34.into()]).unwrap(), "a: 3 (12.3%)");
        assert_eq!(format("%2$s %1$s %<s", &["a".into(), "b".into()]).unwrap(), "b a a");
        assert_eq!(format("%.0f|%.0f|%.0f", &[0.5.into(), 1.5.into(), 2.5.into()]).unwrap(), "1|2|3");
        assert_eq!(format("%.1f", &[0.15.into()]).unwrap(), "0.2");
    }

    #[test]
    fn errors() {
        assert!(matches!(format("%d", &[]), Err(FormatError::MissingArgument(_))));
        assert!(matches!(format("%d", &[1.5.into()]), Err(FormatError::ConversionMismatch { .. })));
        assert!(matches!(format("%f", &[1.into()]), Err(FormatError::ConversionMismatch { .. })));
        assert!(matches!(format("100%", &[]), Err(FormatError::UnknownConversion(_))));
        assert!(matches!(format("%q", &[1.into()]), Err(FormatError::UnknownConversion(_))));
    }
}

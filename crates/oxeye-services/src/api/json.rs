//! A minimal writer that reproduces `org.json` 20230227 `JSONObject.toString()` byte for byte.
//!
//! `JSONObject` stores its entries in a `java.util.HashMap`, so keys come out in hash-bucket order, not insertion
//! order. [`Object`] reproduces that order. Numbers follow `JSONObject.numberToString` (`Double.toString` with the
//! trailing `.0` stripped), strings follow `JSONObject.quote`, and `put(key, null)` removes the key.

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Double(f64),
    /// A Java `Float`, printed with `Float.toString`.
    Float(f32),
    Str(String),
    Obj(Object),
    Arr(Vec<Value>),
}

impl From<bool> for Value {
    fn from(v: bool) -> Self {
        Value::Bool(v)
    }
}
impl From<i32> for Value {
    fn from(v: i32) -> Self {
        Value::Int(v.into())
    }
}
impl From<f64> for Value {
    fn from(v: f64) -> Self {
        Value::Double(v)
    }
}
impl From<f32> for Value {
    fn from(v: f32) -> Self {
        Value::Float(v)
    }
}
impl From<&str> for Value {
    fn from(v: &str) -> Self {
        Value::Str(v.to_owned())
    }
}
impl From<String> for Value {
    fn from(v: String) -> Self {
        Value::Str(v)
    }
}
impl From<Object> for Value {
    fn from(v: Object) -> Self {
        Value::Obj(v)
    }
}
impl From<Vec<Value>> for Value {
    fn from(v: Vec<Value>) -> Self {
        Value::Arr(v)
    }
}
impl<T: Into<Value>> From<Option<T>> for Value {
    fn from(v: Option<T>) -> Self {
        v.map_or(Value::Null, Into::into)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Object {
    entries: Vec<(String, Value)>,
}

impl Object {
    pub fn new() -> Self {
        Self::default()
    }

    /// `JSONObject.put`: a null value removes the key.
    pub fn put(&mut self, key: &str, value: impl Into<Value>) -> &mut Self {
        let value = value.into();
        let position = self.entries.iter().position(|(k, _)| k == key);
        match (position, value) {
            (Some(i), Value::Null) => {
                self.entries.remove(i);
            }
            (None, Value::Null) => {}
            (Some(i), value) => self.entries[i].1 = value,
            (None, value) => self.entries.push((key.to_owned(), value)),
        }
        self
    }

    /// The entries in `HashMap` iteration order: by bucket (`hash ^ hash >>> 16` masked with the table size), ties in
    /// insertion order.
    fn in_java_order(&self) -> Vec<&(String, Value)> {
        let mut capacity = 16usize;
        while self.entries.len() > capacity * 3 / 4 {
            capacity *= 2;
        }
        let mut ordered: Vec<(usize, &(String, Value))> =
            self.entries.iter().map(|e| (bucket(&e.0, capacity), e)).collect();
        ordered.sort_by_key(|(bucket, _)| *bucket);
        ordered.into_iter().map(|(_, e)| e).collect()
    }
}

fn bucket(key: &str, capacity: usize) -> usize {
    let mut hash: i32 = 0;
    for unit in key.encode_utf16() {
        hash = hash.wrapping_mul(31).wrapping_add(i32::from(unit));
    }
    let hash = hash as u32;
    ((hash ^ (hash >> 16)) as usize) & (capacity - 1)
}

/// `Value::toString(0)`. `None` where Java throws a `JSONException` (non-finite numbers).
pub fn to_string(value: &Value) -> Option<String> {
    let mut out = String::new();
    write_value(&mut out, value)?;
    Some(out)
}

fn write_value(out: &mut String, value: &Value) -> Option<()> {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Int(i) => out.push_str(&i.to_string()),
        Value::Double(d) => {
            if !d.is_finite() {
                return None;
            }
            out.push_str(&number_to_string(java_double_to_string(*d)));
        }
        Value::Float(f) => {
            if !f.is_finite() {
                return None;
            }
            out.push_str(&number_to_string(java_float_to_string(*f)));
        }
        Value::Str(s) => quote(out, s),
        Value::Obj(object) => {
            out.push('{');
            for (i, (key, value)) in object.in_java_order().into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                quote(out, key);
                out.push(':');
                write_value(out, value)?;
            }
            out.push('}');
        }
        Value::Arr(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_value(out, item)?;
            }
            out.push(']');
        }
    }
    Some(())
}

/// `JSONObject.numberToString`: drops trailing zeros of a plain decimal.
fn number_to_string(mut s: String) -> String {
    if s.contains('.') && !s.contains('E') && !s.contains('e') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    s
}

/// `JSONObject.quote`.
fn quote(out: &mut String, s: &str) {
    out.push('"');
    let mut previous = '\0';
    for c in s.chars() {
        match c {
            '\\' | '"' => {
                out.push('\\');
                out.push(c);
            }
            '/' => {
                if previous == '<' {
                    out.push('\\');
                }
                out.push('/');
            }
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if c < ' ' || ('\u{80}'..'\u{a0}').contains(&c) || ('\u{2000}'..'\u{2100}').contains(&c) => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
        previous = c;
    }
    out.push('"');
}

/// `Double.toString` (the shortest representation, as of JDK 19).
pub fn java_double_to_string(v: f64) -> String {
    if v == 0.0 {
        return if v.is_sign_negative() { "-0.0" } else { "0.0" }.into();
    }
    java_format(v < 0.0, &format!("{:e}", v.abs()), v.abs() >= 1e-3 && v.abs() < 1e7)
}

/// `Float.toString`.
pub fn java_float_to_string(v: f32) -> String {
    if v == 0.0 {
        return if v.is_sign_negative() { "-0.0" } else { "0.0" }.into();
    }
    java_format(v < 0.0, &format!("{:e}", v.abs()), v.abs() >= 1e-3 && v.abs() < 1e7)
}

/// `scientific` is Rust's `{:e}` output (`1.2345e-5`).
fn java_format(negative: bool, scientific: &str, plain: bool) -> String {
    let (mantissa, exponent) = scientific.split_once('e').expect("exponent");
    let exponent: i32 = exponent.parse().expect("exponent");
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let mut s = String::new();
    if negative {
        s.push('-');
    }
    if plain {
        if exponent >= 0 {
            let int_len = exponent as usize + 1;
            if digits.len() <= int_len {
                s.push_str(&digits);
                s.push_str(&"0".repeat(int_len - digits.len()));
                s.push_str(".0");
            } else {
                s.push_str(&digits[..int_len]);
                s.push('.');
                s.push_str(&digits[int_len..]);
            }
        } else {
            s.push_str("0.");
            s.push_str(&"0".repeat((-exponent - 1) as usize));
            s.push_str(&digits);
        }
    } else {
        s.push_str(&digits[..1]);
        s.push('.');
        s.push_str(if digits.len() > 1 { &digits[1..] } else { "0" });
        s.push('E');
        s.push_str(&exponent.to_string());
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doubles_print_like_java() {
        assert_eq!(java_double_to_string(1.0), "1.0");
        assert_eq!(java_double_to_string(1579.2960908582024), "1579.2960908582024");
        assert_eq!(java_double_to_string(0.001), "0.001");
        assert_eq!(java_double_to_string(0.000123), "1.23E-4");
        assert_eq!(java_double_to_string(1e7), "1.0E7");
        assert_eq!(java_double_to_string(12345678.5), "1.23456785E7");
        assert_eq!(java_double_to_string(-0.0), "-0.0");
        assert_eq!(java_float_to_string(-77.34375), "-77.34375");
        assert_eq!(java_float_to_string(0.1), "0.1");
    }

    #[test]
    fn numbers_drop_trailing_zeros_only_in_plain_notation() {
        assert_eq!(number_to_string("400.0".into()), "400");
        assert_eq!(number_to_string("-0.0".into()), "-0");
        assert_eq!(number_to_string("1.0E7".into()), "1.0E7");
    }

    #[test]
    fn keys_come_out_in_hash_map_order() {
        let mut o = Object::new();
        o.put("boatAngle", 1.5f32).put("boatState", "VALID");
        assert_eq!(to_string(&o.into()).unwrap(), r#"{"boatAngle":1.5,"boatState":"VALID"}"#);
        let mut o = Object::new();
        o.put("boatAngle", Value::Null).put("boatState", "NONE");
        assert_eq!(to_string(&o.into()).unwrap(), r#"{"boatState":"NONE"}"#);
    }

    #[test]
    fn strings_escape_like_org_json() {
        let mut o = Object::new();
        o.put("a", "<span style=\"c\">1</span>\n\u{1}");
        assert_eq!(to_string(&o.into()).unwrap(), r#"{"a":"<span style=\"c\">1<\/span>\n\u0001"}"#);
    }
}

#![allow(dead_code)]

use std::cell::Cell;

use serde_json::Value;

pub const REL_TOL: f64 = 1e-9;
pub const ABS_FLOOR: f64 = 1e-12;

pub fn load(name: &str) -> Value {
    let path = format!("{}/../../fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {path}: {e}"));
    serde_json::from_str(&text).unwrap()
}

/// Number from a fixture, including the `"NaN"`/`"Infinity"` strings.
pub fn num(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap(),
        Value::String(s) => match s.as_str() {
            "NaN" => f64::NAN,
            "Infinity" => f64::INFINITY,
            "-Infinity" => f64::NEG_INFINITY,
            other => panic!("not a number: {other}"),
        },
        other => panic!("not a number: {other}"),
    }
}

pub fn int(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("not an int: {v}"))
}

/// Tracks the largest relative error |a - e| / max(|e|, ABS_FLOOR / REL_TOL) seen.
pub struct Checker {
    pub file: &'static str,
    max_rel: Cell<f64>,
    max_at: std::cell::RefCell<String>,
    pub compared: Cell<usize>,
}

impl Checker {
    pub fn new(file: &'static str) -> Self {
        Self { file, max_rel: Cell::new(0.0), max_at: Default::default(), compared: Cell::new(0) }
    }

    pub fn rel_error(actual: f64, expected: f64) -> f64 {
        if actual.is_nan() && expected.is_nan() {
            return 0.0;
        }
        if actual == expected {
            return 0.0;
        }
        if actual.is_nan() || expected.is_nan() || actual.is_infinite() || expected.is_infinite() {
            return f64::INFINITY;
        }
        (actual - expected).abs() / expected.abs().max(ABS_FLOOR / REL_TOL)
    }

    pub fn is_close(actual: f64, expected: f64) -> bool {
        Self::rel_error(actual, expected) <= REL_TOL
    }

    pub fn close(&self, id: &str, what: &str, actual: f64, expected: &Value) {
        self.close_f(id, what, actual, num(expected));
    }

    pub fn close_f(&self, id: &str, what: &str, actual: f64, expected: f64) {
        let rel = Self::rel_error(actual, expected);
        self.compared.set(self.compared.get() + 1);
        if rel > self.max_rel.get() {
            self.max_rel.set(rel);
            *self.max_at.borrow_mut() = format!("{id}: {what} (expected {expected:e})");
        }
        assert!(rel <= REL_TOL, "{}: {id}: {what}: actual {actual:e}, expected {expected:e} (rel {rel:e})", self.file);
    }

    pub fn eq<T: PartialEq + std::fmt::Debug>(&self, id: &str, what: &str, actual: T, expected: T) {
        assert_eq!(actual, expected, "{}: {id}: {what}", self.file);
    }

    /// Compares `[x, z, weight]` triples in order; a coordinate mismatch is accepted only between
    /// (near-)tied weights, where libm ulp differences may reorder chunks.
    pub fn chunk_list(&self, id: &str, what: &str, actual: &[(i32, i32, f64)], expected: &Value) {
        let expected = expected.as_array().unwrap();
        self.eq(id, &format!("{what} length"), actual.len(), expected.len());
        for (i, e) in expected.iter().enumerate() {
            let (ex, ez, ew) = (int(&e[0]) as i32, int(&e[1]) as i32, num(&e[2]));
            let a = actual[i];
            self.close_f(id, &format!("{what}[{i}] weight"), a.2, ew);
            if (a.0, a.1) != (ex, ez) {
                let found = actual.iter().find(|c| (c.0, c.1) == (ex, ez));
                match found {
                    Some(c) => assert!(
                        Self::is_close(c.2, ew),
                        "{}: {id}: {what}[{i}]: chunk ({ex}, {ez}) has weight {} instead of {ew}",
                        self.file,
                        c.2
                    ),
                    None => assert!(
                        Self::is_close(actual.last().unwrap().2, ew),
                        "{}: {id}: {what}[{i}]: expected chunk ({ex}, {ez}), got ({}, {})",
                        self.file,
                        a.0,
                        a.1
                    ),
                }
            }
        }
    }

    pub fn report(&self) {
        eprintln!(
            "{}: {} values compared, max relative error {:e} at {}",
            self.file,
            self.compared.get(),
            self.max_rel.get(),
            self.max_at.borrow()
        );
    }
}

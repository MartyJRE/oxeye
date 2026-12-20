//! Java numeric semantics and `ninjabrainbot.util.Coords`.

use crate::math;
use std::cmp::Ordering;

/// Java's `Math.round(double)`: floor(x + 1/2) computed exactly, NaN to 0, saturating.
pub fn java_round(x: f64) -> i64 {
    if x.is_nan() {
        return 0;
    }
    let f = x.floor();
    // x - floor(x) is exact, unlike x + 0.5 which rounds for 0.49999999999999994.
    (if x - f >= 0.5 { f + 1.0 } else { f }) as i64
}

/// Java's `Math.round(float)`.
pub fn java_round_f32(x: f32) -> i32 {
    if x.is_nan() {
        return 0;
    }
    let f = x.floor();
    (if x - f >= 0.5 { f + 1.0 } else { f }) as i32
}

/// Java's `Double.compare`: -0.0 < 0.0 and every NaN is equal and above +inf.
pub fn java_double_compare(a: f64, b: f64) -> Ordering {
    if a < b {
        return Ordering::Less;
    }
    if a > b {
        return Ordering::Greater;
    }
    let bits = |v: f64| if v.is_nan() { 0x7ff8_0000_0000_0000_i64 } else { v.to_bits() as i64 };
    bits(a).cmp(&bits(b))
}

/// Java's `Math.min(double, double)`, which propagates NaN unlike `f64::min`.
pub fn java_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a < b || (a == b && a.is_sign_negative()) {
        a
    } else {
        b
    }
}

/// Java's `Math.max(double, double)`.
pub fn java_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b || (a == b && a.is_sign_positive()) {
        a
    } else {
        b
    }
}

pub fn get_phi(x: f64, z: f64) -> f64 {
    -math::atan2(x, z)
}

pub fn get_x(r: f64, phi: f64) -> f64 {
    -r * math::sin(phi)
}

pub fn get_z(r: f64, phi: f64) -> f64 {
    r * math::cos(phi)
}

pub fn dist2(x1: f64, z1: f64, x2: f64, z2: f64) -> f64 {
    let dx = x2 - x1;
    let dz = z2 - z1;
    dx * dx + dz * dz
}

pub fn dist(x1: f64, z1: f64, x2: f64, z2: f64) -> f64 {
    dist2(x1, z1, x2, z2).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_round_matches_half_up() {
        assert_eq!(java_round(2.5), 3);
        assert_eq!(java_round(-2.5), -2);
        assert_eq!(java_round(-2.6), -3);
        assert_eq!(java_round(0.49999999999999994), 0);
        assert_eq!(java_round(f64::NAN), 0);
        assert_eq!(java_round(1e300), i64::MAX);
        assert_eq!(java_round_f32(0.49999997), 0);
        assert_eq!(java_round_f32(-0.5), 0);
        assert_eq!(java_round_f32(9.5), 10);
    }

    #[test]
    fn double_compare_matches_java() {
        assert_eq!(java_double_compare(-0.0, 0.0), Ordering::Less);
        assert_eq!(java_double_compare(f64::NAN, f64::INFINITY), Ordering::Greater);
        assert_eq!(java_double_compare(-f64::NAN, f64::NAN), Ordering::Equal);
        assert_eq!(java_double_compare(1.0, 2.0), Ordering::Less);
    }
}

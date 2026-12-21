//! Distribution functions and estimators behind the standard deviation calibration.

use crate::math;

/// The regularised lower incomplete gamma function P(a, x).
pub fn gamma_p(a: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let ln_gamma_a = ln_gamma(a);
    if x < a + 1.0 {
        let (mut term, mut sum, mut n) = (1.0 / a, 1.0 / a, a);
        for _ in 0..500 {
            n += 1.0;
            term *= x / n;
            sum += term;
            if term.abs() < sum.abs() * 1e-15 {
                break;
            }
        }
        sum * math::exp(-x + a * math::ln(x) - ln_gamma_a)
    } else {
        let tiny = 1e-300;
        let (mut b, mut c, mut d) = (x + 1.0 - a, 1.0 / tiny, 1.0 / (x + 1.0 - a));
        let mut h = d;
        for i in 1..500 {
            let an = -f64::from(i) * (f64::from(i) - a);
            b += 2.0;
            d = an * d + b;
            if d.abs() < tiny {
                d = tiny;
            }
            c = b + an / c;
            if c.abs() < tiny {
                c = tiny;
            }
            d = 1.0 / d;
            let delta = d * c;
            h *= delta;
            if (delta - 1.0).abs() < 1e-15 {
                break;
            }
        }
        1.0 - math::exp(-x + a * math::ln(x) - ln_gamma_a) * h
    }
}

pub fn ln_gamma(x: f64) -> f64 {
    const COEFFICIENTS: [f64; 6] = [
        76.180_091_729_471_46,
        -86.505_320_329_416_77,
        24.014_098_240_830_91,
        -1.231_739_572_450_155,
        0.120_865_097_386_617_9e-2,
        -0.539_523_938_495_3e-5,
    ];
    let mut y = x;
    let tmp = x + 5.5 - (x + 0.5) * math::ln(x + 5.5);
    let mut series = 1.000_000_000_190_015;
    for c in COEFFICIENTS {
        y += 1.0;
        series += c / y;
    }
    -tmp + math::ln(2.506_628_274_631_000_5 * series / x)
}

/// `ChiSquaredDistribution.of(degrees_of_freedom).inverseCumulativeProbability(p)`.
pub fn chi_squared_quantile(p: f64, degrees_of_freedom: f64) -> f64 {
    let (mut low, mut high) = (0.0, degrees_of_freedom.max(1.0));
    while gamma_p(degrees_of_freedom / 2.0, high / 2.0) < p {
        high *= 2.0;
    }
    for _ in 0..200 {
        let middle = (low + high) / 2.0;
        if gamma_p(degrees_of_freedom / 2.0, middle / 2.0) < p {
            low = middle;
        } else {
            high = middle;
        }
    }
    (low + high) / 2.0
}

/// The continued fraction of the incomplete beta function (Numerical Recipes `betacf`).
fn beta_continued_fraction(a: f64, b: f64, x: f64) -> f64 {
    let tiny = 1e-300;
    let (qab, qap, qam) = (a + b, a + 1.0, a - 1.0);
    let mut c = 1.0;
    let mut d = 1.0 - qab * x / qap;
    if d.abs() < tiny {
        d = tiny;
    }
    d = 1.0 / d;
    let mut h = d;
    for m in 1..1000 {
        let m = f64::from(m);
        let m2 = 2.0 * m;
        let aa = m * (b - m) * x / ((qam + m2) * (a + m2));
        d = 1.0 + aa * d;
        if d.abs() < tiny {
            d = tiny;
        }
        c = 1.0 + aa / c;
        if c.abs() < tiny {
            c = tiny;
        }
        d = 1.0 / d;
        h *= d * c;
        let aa = -(a + m) * (qab + m) * x / ((a + m2) * (qap + m2));
        d = 1.0 + aa * d;
        if d.abs() < tiny {
            d = tiny;
        }
        c = 1.0 + aa / c;
        if c.abs() < tiny {
            c = tiny;
        }
        d = 1.0 / d;
        let delta = d * c;
        h *= delta;
        if (delta - 1.0).abs() < 1e-15 {
            break;
        }
    }
    h
}

/// The regularised incomplete beta function I_x(a, b).
pub fn incomplete_beta(a: f64, b: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let front = math::exp(ln_gamma(a + b) - ln_gamma(a) - ln_gamma(b) + a * math::ln(x) + b * math::ln(1.0 - x));
    if x < (a + 1.0) / (a + b + 2.0) {
        front * beta_continued_fraction(a, b, x) / a
    } else {
        1.0 - front * beta_continued_fraction(b, a, 1.0 - x) / b
    }
}

/// P(|T| ≥ |t|) for Student's t with `degrees_of_freedom`.
pub fn student_t_two_sided_p(t: f64, degrees_of_freedom: f64) -> f64 {
    if !t.is_finite() {
        return 0.0;
    }
    incomplete_beta(degrees_of_freedom / 2.0, 0.5, degrees_of_freedom / (degrees_of_freedom + t * t))
}

pub fn median(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let n = sorted.len();
    Some(if n % 2 == 1 { sorted[n / 2] } else { (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0 })
}

/// Makes the median absolute deviation a consistent estimator of a normal distribution's σ (1 / Φ⁻¹(3/4)).
pub const MAD_TO_SIGMA: f64 = 1.4826;

/// `MAD_TO_SIGMA · median(|x − center|)`.
pub fn robust_sigma_about(values: &[f64], center: f64) -> Option<f64> {
    let deviations: Vec<f64> = values.iter().map(|v| (v - center).abs()).collect();
    median(&deviations).map(|m| MAD_TO_SIGMA * m)
}

pub fn mean(values: &[f64]) -> Option<f64> {
    (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
}

/// A standard deviation estimate with its two-sided confidence interval.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SigmaEstimate {
    pub sigma: f64,
    pub lower: f64,
    pub upper: f64,
}

impl SigmaEstimate {
    pub fn relative_width(&self) -> f64 {
        (self.upper - self.lower) / self.sigma
    }

    pub fn contains(&self, sigma: f64) -> bool {
        self.lower <= sigma && sigma <= self.upper
    }
}

/// The interval factors `sqrt(dof / χ²)` that turn a sum of squares into σ bounds.
fn chi_squared_bounds(sum_of_squares: f64, degrees_of_freedom: f64, level: f64) -> (f64, f64) {
    let alpha = 1.0 - level;
    let lower = (sum_of_squares / chi_squared_quantile(1.0 - alpha / 2.0, degrees_of_freedom)).sqrt();
    let upper = (sum_of_squares / chi_squared_quantile(alpha / 2.0, degrees_of_freedom)).sqrt();
    (lower, upper)
}

/// σ of zero-mean errors, `sqrt(Σe² / (n − 0.5))` as Java's `Calibrator.getSTD`, with the exact χ²(n) interval.
pub fn sigma_about_zero(errors: &[f64], level: f64) -> Option<SigmaEstimate> {
    let n = errors.len();
    if n < 2 {
        return None;
    }
    let sum_of_squares: f64 = errors.iter().map(|e| e * e).sum();
    let sigma = (sum_of_squares / (n as f64 - 0.5)).sqrt();
    let (lower, upper) = chi_squared_bounds(sum_of_squares, n as f64, level);
    Some(SigmaEstimate { sigma, lower, upper })
}

/// σ about the sample mean, `sqrt(Σ(e − ē)² / (n − 1.5))` (Java's comment on the unbiased variant), with the
/// χ²(n − 1) interval.
pub fn sigma_about_mean(errors: &[f64], level: f64) -> Option<SigmaEstimate> {
    let n = errors.len();
    if n < 3 {
        return None;
    }
    let m = mean(errors)?;
    let sum_of_squares: f64 = errors.iter().map(|e| (e - m) * (e - m)).sum();
    let sigma = (sum_of_squares / (n as f64 - 1.5)).sqrt();
    let (lower, upper) = chi_squared_bounds(sum_of_squares, n as f64 - 1.0, level);
    Some(SigmaEstimate { sigma, lower, upper })
}

/// A one-sample t-test of the mean error against zero.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiasTest {
    pub mean: f64,
    pub standard_error: f64,
    pub t: f64,
    pub p_value: f64,
}

pub fn bias_test(errors: &[f64]) -> Option<BiasTest> {
    let n = errors.len();
    if n < 3 {
        return None;
    }
    let m = mean(errors)?;
    let variance = errors.iter().map(|e| (e - m) * (e - m)).sum::<f64>() / (n as f64 - 1.0);
    let standard_error = (variance / n as f64).sqrt();
    let t = if standard_error > 0.0 { m / standard_error } else { f64::INFINITY.copysign(m) };
    let p_value = if m == 0.0 { 1.0 } else { student_t_two_sided_p(t, n as f64 - 1.0) };
    Some(BiasTest { mean: m, standard_error, t, p_value })
}

/// Flags gross errors in two stages. A median/MAD screen (`|e − median| > screen_k · 1.4826 · MAD`, the modified
/// z-score of Iglewicz and Hoaglin) finds candidates without being dragged by them; a value is then flagged when it
/// is more than `k` standard deviations of the unscreened values from their mean. The MAD alone is too noisy at 20
/// to 30 throws (its σ estimate is off by ±26%), so a pure MAD rule at k = 3.5 flags a clean session one time in
/// ten. Nothing is flagged below `min_samples`.
pub fn outlier_flags(errors: &[f64], screen_k: f64, k: f64, min_samples: usize) -> Vec<bool> {
    let none = vec![false; errors.len()];
    if errors.len() < min_samples {
        return none;
    }
    let center = median(errors).unwrap_or(0.0);
    let scale = robust_sigma_about(errors, center).unwrap_or(0.0);
    if scale <= 0.0 {
        return none;
    }
    let rest: Vec<f64> = errors.iter().copied().filter(|e| (e - center).abs() <= screen_k * scale).collect();
    if rest.len() < 3 {
        return none;
    }
    let rest_mean = mean(&rest).unwrap_or(0.0);
    let rest_sigma =
        (rest.iter().map(|e| (e - rest_mean) * (e - rest_mean)).sum::<f64>() / (rest.len() as f64 - 1.0)).sqrt();
    if rest_sigma <= 0.0 {
        return none;
    }
    errors.iter().map(|e| (e - rest_mean).abs() > k * rest_sigma).collect()
}

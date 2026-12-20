//! Port of `ApproximatedDensity`: radial stronghold density with biome snapping folded in.

use crate::math;
use std::f64::consts::PI;
use std::sync::OnceLock;

use crate::stronghold::{Ring, MAX_CHUNK, SNAPPING_RADIUS};
use crate::util::java_round_f32;

use super::prior::offset_weights;

/// Discretisation step size, in chunks.
const DELTA_R: i32 = 1;

struct Tables {
    density: Vec<f64>,
    cumulative_r_space: Vec<f64>,
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(init)
}

fn init() -> Tables {
    let len = (MAX_CHUNK / DELTA_R + 5) as usize;
    let mut density_pre_snapping = vec![0.0; len];
    for ring in Ring::all() {
        let c0 = ring.inner_radius as i32;
        let c1 = ring.outer_radius as i32;
        let mut i = c0;
        while i <= c1 {
            let mut rho =
                f64::from(ring.num_strongholds) / (2.0 * PI * (ring.outer_radius - ring.inner_radius) * f64::from(i));
            if i == c0 || i == c1 {
                rho *= 0.5;
            }
            density_pre_snapping[(i / DELTA_R) as usize] = rho;
            i += DELTA_R;
        }
    }
    let filter_len = (f64::from(SNAPPING_RADIUS / DELTA_R) * 2f64.sqrt()).ceil() as usize + 1;
    let mut filter = vec![0.0; filter_len];
    let mut sum = 0.0;
    let offset_weights = offset_weights();
    for k in -SNAPPING_RADIUS..=SNAPPING_RADIUS {
        let x_offset_weight = offset_weights[(k + SNAPPING_RADIUS) as usize];
        for l in -SNAPPING_RADIUS..=SNAPPING_RADIUS {
            let z_offset_weight = offset_weights[(l + SNAPPING_RADIUS) as usize];
            let w = x_offset_weight * z_offset_weight;
            let n = 200;
            for i in 0..n {
                let phi = 2.0 * PI * f64::from(i) / f64::from(n);
                let r = f64::from(k * k + l * l).sqrt();
                let dr = java_round_f32((r * math::sin(phi)) as f32).unsigned_abs() as usize;
                filter[dr] += f64::from(w);
                // All offsets except dr=0 are double counted
                sum += f64::from(if dr == 0 { w } else { 2 * w });
            }
        }
    }
    for f in &mut filter {
        *f /= sum;
    }
    let mut density = vec![0.0; len];
    let flen = filter_len as i64;
    for (i, d) in density.iter_mut().enumerate() {
        for j in (-flen + 1)..flen {
            let ij = i as i64 + j;
            if ij >= 0 && (ij as usize) < density_pre_snapping.len() {
                *d += density_pre_snapping[ij as usize] * filter[j.unsigned_abs() as usize];
            }
        }
    }
    let mut cumulative_r_space = vec![0.0; len];
    let mut cumsum = 0.0;
    for (i, c) in cumulative_r_space.iter_mut().enumerate() {
        cumsum += density[i] * i as f64 * f64::from(DELTA_R) * 2.0 * PI;
        *c = cumsum;
    }
    Tables { density, cumulative_r_space }
}

/// Linear interpolation in `table` at `k`; `None` past the end (Java's `i1 < length` check).
fn interpolate(table: &[f64], k: f64) -> Option<f64> {
    let i0 = k as i32;
    let t = k - f64::from(i0);
    let i1 = i64::from(i0) + 1;
    if i1 < table.len() as i64 {
        Some((1.0 - t) * table[i0.max(0) as usize] + t * table[i1.max(0) as usize])
    } else {
        None
    }
}

/// Stronghold density at chunk coordinates (per chunk²), after biome snapping.
pub fn density(cx: f64, cz: f64) -> f64 {
    let table = &tables().density;
    let d2 = cx * cx + cz * cz;
    let k = d2.sqrt() / f64::from(DELTA_R);
    interpolate(table, k).unwrap_or(0.0)
}

/// Expected number of strongholds within `r` chunks of the origin.
pub fn cumulative_polar(r: f64) -> f64 {
    if r < 0.0 {
        return 0.0;
    }
    let table = &tables().cumulative_r_space;
    let k = r / f64::from(DELTA_R);
    interpolate(table, k).unwrap_or(table[table.len() - 1])
}

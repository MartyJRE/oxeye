use std::f64::consts::PI;

use crate::divine::DivineContext;
use crate::stronghold::{Chunk, Ring, SNAPPING_RADIUS};
use crate::util::get_phi;

use super::approximated_density;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PriorKind {
    Exact,
    Approximated,
}

/// Stronghold prior on a square grid of chunks: port of `Prior` (exact biome snapping) and
/// `ApproximatedPrior` (snapping folded into [`approximated_density`]).
#[derive(Debug, Clone)]
pub struct Prior {
    kind: PriorKind,
    size1d: i32,
    radius: i32,
    x0: i32,
    z0: i32,
    x1: i32,
    z1: i32,
    chunks: Vec<Chunk>,
}

/// Biome snapping offset weights for chunk offsets -7..=7 (index `offset + 7`).
pub(crate) fn offset_weights() -> [i32; (2 * SNAPPING_RADIUS + 1) as usize] {
    let mut weights = [0; (2 * SNAPPING_RADIUS + 1) as usize];
    for i in -26..=30 {
        let chunk_offset: i32 = i >> 2;
        weights[(-chunk_offset + SNAPPING_RADIUS) as usize] += 1;
    }
    weights
}

impl Prior {
    /// Exact prior (`new Prior(...)`), centred at the given chunk with the given radius in chunks.
    pub fn new(center_x: i32, center_z: i32, radius: i32, divine_context: &DivineContext) -> Self {
        Self::construct(PriorKind::Exact, center_x, center_z, radius, divine_context)
    }

    /// `new ApproximatedPrior(...)`.
    pub fn approximated(center_x: i32, center_z: i32, radius: i32, divine_context: &DivineContext) -> Self {
        Self::construct(PriorKind::Approximated, center_x, center_z, radius, divine_context)
    }

    fn construct(kind: PriorKind, center_x: i32, center_z: i32, radius: i32, divine_context: &DivineContext) -> Self {
        let mut prior = Self { kind, size1d: 0, radius: 0, x0: 0, z0: 0, x1: 0, z1: 0, chunks: Vec::new() };
        match kind {
            PriorKind::Exact => prior.set_initial_size(center_x, center_z, radius),
            PriorKind::Approximated => prior.set_size(center_x, center_z, radius),
        }
        prior.chunks = prior.new_chunk_grid();
        prior.set_initial_weights(divine_context);
        if kind == PriorKind::Exact {
            prior.smooth_weights();
        }
        prior
    }

    pub fn chunks(&self) -> &[Chunk] {
        &self.chunks
    }

    pub fn into_chunks(self) -> Vec<Chunk> {
        self.chunks
    }

    fn new_chunk_grid(&self) -> Vec<Chunk> {
        let mut chunks = Vec::with_capacity((self.size1d * self.size1d) as usize);
        for i in self.x0..=self.x1 {
            for j in self.z0..=self.z1 {
                chunks.push(Chunk::new(i, j));
            }
        }
        chunks
    }

    fn discretisation_points_per_chunk_side(&self) -> i32 {
        match self.kind {
            PriorKind::Exact => 5,
            PriorKind::Approximated => 2,
        }
    }

    fn margin(&self) -> i32 {
        match self.kind {
            PriorKind::Exact => 0,
            PriorKind::Approximated => SNAPPING_RADIUS,
        }
    }

    fn set_initial_weights(&mut self, divine_context: &DivineContext) {
        let n = self.discretisation_points_per_chunk_side();
        for ring in Ring::all() {
            let c0 = ring.inner_radius as i32 - self.margin();
            let c1 = ring.outer_radius as i32 + self.margin();
            let x_start = if -c1 > self.x0 { -c1 } else { self.x0 };
            let x_end = if c1 < self.x1 { c1 } else { self.x1 };
            let z_start = if -c1 > self.z0 { -c1 } else { self.z0 };
            let z_end = if c1 < self.z1 { c1 } else { self.z1 };
            let inner_threshold = (f64::from(c0 - 1) / 2f64.sqrt()) as i32 - 10;
            for i in x_start..=x_end {
                let mut j = z_start;
                while j <= z_end {
                    // Skip ahead if inside inner part of ring
                    if j > -inner_threshold + 1
                        && j < inner_threshold - 1
                        && i < inner_threshold
                        && i > -inner_threshold
                    {
                        j = inner_threshold - 1;
                        if !self.in_bounds(i, j) {
                            j += 1;
                            continue;
                        }
                    }
                    // Approximate integral by discretising the chunk into n*n points (centered at (0,0), not (8,8))
                    let mut weight = 0.0;
                    if n == 1 {
                        weight = self.stronghold_density(f64::from(i), f64::from(j), ring, divine_context);
                    } else {
                        for k in 0..n {
                            let x = f64::from(i) - 0.5 + f64::from(k) / (f64::from(n) - 1.0);
                            for l in 0..n {
                                let z = f64::from(j) - 0.5 + f64::from(l) / (f64::from(n) - 1.0);
                                weight += self.stronghold_density(x, z, ring, divine_context);
                            }
                        }
                    }
                    weight /= f64::from(n) * f64::from(n);
                    let idx = self.idx(i, j);
                    self.chunks[idx].weight += weight;
                    j += 1;
                }
            }
        }
    }

    /// Simulates biome snapping to smooth the weights.
    fn smooth_weights(&mut self) {
        let offset_weights = offset_weights();
        let ow = |k: i32| offset_weights[(k + SNAPPING_RADIUS) as usize];
        let mut offset_weight_sum = 0.0;
        for k in -SNAPPING_RADIUS..=SNAPPING_RADIUS {
            for l in -SNAPPING_RADIUS..=SNAPPING_RADIUS {
                offset_weight_sum += f64::from(ow(k) * ow(l));
            }
        }
        let old_chunks = std::mem::take(&mut self.chunks);
        let old_size1d = self.size1d;
        let old_x0 = self.x0;
        let old_z0 = self.z0;
        self.set_size((self.x0 + self.x1) / 2, (self.z0 + self.z1) / 2, self.radius);
        let mut chunks = self.new_chunk_grid();
        for i in self.x0..=self.x1 {
            for j in self.z0..=self.z1 {
                let mut w = 0.0;
                for k in -SNAPPING_RADIUS..=SNAPPING_RADIUS {
                    let x_offset_weight = f64::from(ow(k));
                    for l in -SNAPPING_RADIUS..=SNAPPING_RADIUS {
                        let z_offset_weight = f64::from(ow(l));
                        // Java indexes the old grid z-major here although the grid is x-major, which mirrors
                        // the snapping kernel across the diagonal through the centre. Kept to match Java.
                        let idx2 = old_size1d * (j + l - old_z0) + i + k - old_x0;
                        w += old_chunks[idx2 as usize].weight * x_offset_weight * z_offset_weight / offset_weight_sum;
                    }
                }
                let idx = self.idx(i, j);
                chunks[idx].weight = w;
            }
        }
        self.chunks = chunks;
    }

    /// Density (pdf) of strongholds at chunk coords (cx, cz), in the given ring.
    fn stronghold_density(&self, cx: f64, cz: f64, ring: &Ring, divine_context: &DivineContext) -> f64 {
        match self.kind {
            PriorKind::Exact => {
                let d2 = cx * cx + cz * cz;
                if d2 > ring.inner_radius * ring.inner_radius && d2 < ring.outer_radius * ring.outer_radius {
                    let phi = get_phi(cx, cz);
                    let pdf_phi = if ring.ring == 0 {
                        divine_context.density_at_angle_before_snapping(phi)
                    } else {
                        1.0 / (2.0 * PI)
                    };
                    let pdf_r = f64::from(ring.num_strongholds) / ((ring.outer_radius - ring.inner_radius) * d2.sqrt());
                    return pdf_r * pdf_phi;
                }
                0.0
            }
            PriorKind::Approximated => {
                let d2 = cx * cx + cz * cz;
                let mut relative_weight = 1.0;
                if ring.ring == 0 && divine_context.has_divine() {
                    relative_weight *= divine_snapping_weight(cx, cz, divine_context);
                }
                // Post snapping circle radii (don't have to be exact, tighter margins only affect performance)
                let c0_ps = ring.inner_radius - f64::from(2 * SNAPPING_RADIUS);
                let c1_ps = ring.outer_radius + f64::from(2 * SNAPPING_RADIUS);
                if d2 < c0_ps * c0_ps || d2 > c1_ps * c1_ps {
                    return 0.0;
                }
                relative_weight * approximated_density::density(cx, cz)
            }
        }
    }

    fn set_initial_size(&mut self, center_x: i32, center_z: i32, radius: i32) {
        self.radius = radius;
        self.x0 = center_x - radius - SNAPPING_RADIUS;
        self.z0 = center_z - radius - SNAPPING_RADIUS;
        self.x1 = center_x + radius + SNAPPING_RADIUS;
        self.z1 = center_z + radius + SNAPPING_RADIUS;
        self.size1d = 2 * (radius + SNAPPING_RADIUS) + 1;
    }

    fn set_size(&mut self, center_x: i32, center_z: i32, radius: i32) {
        self.radius = radius;
        self.x0 = center_x - radius;
        self.z0 = center_z - radius;
        self.x1 = center_x + radius;
        self.z1 = center_z + radius;
        self.size1d = 2 * radius + 1;
    }

    fn in_bounds(&self, i: i32, j: i32) -> bool {
        i >= self.x0 && i <= self.x1 && j >= self.z0 && j <= self.z1
    }

    fn idx(&self, i: i32, j: i32) -> usize {
        ((j - self.z0) + (i - self.x0) * self.size1d) as usize
    }
}

/// Relative first-ring density from the divine fossil, averaged over the snapping square
/// (shared by `ApproximatedPrior` and `RayApproximatedPrior`).
pub(crate) fn divine_snapping_weight(cx: f64, cz: f64, divine_context: &DivineContext) -> f64 {
    let m = SNAPPING_RADIUS;
    let mut w = 0.0;
    for i in -m..=m {
        for j in -m..=m {
            w += divine_context.density_at_angle_before_snapping(get_phi(cx + f64::from(i), cz + f64::from(j)));
        }
    }
    w /= f64::from((2 * m + 1) * (2 * m + 1));
    w * 2.0 * PI
}

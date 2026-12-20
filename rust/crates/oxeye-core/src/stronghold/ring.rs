use std::sync::OnceLock;

use super::{DIST_PARAM, NUM_RINGS, NUM_STRONGHOLDS, SNAPPING_RADIUS};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ring {
    pub num_strongholds: i32,
    pub ring: usize,
    /// Radii before snapping, in chunks.
    pub inner_radius: f64,
    pub outer_radius: f64,
    pub inner_radius_post_snapping: f64,
    pub outer_radius_post_snapping: f64,
}

impl Ring {
    fn new(num_strongholds: i32, ring: usize) -> Self {
        let dist = DIST_PARAM as f64;
        let center = (4 + ring as i32 * 6) as f64;
        let inner_radius = dist * (center - 0.5 * 2.5);
        let outer_radius = dist * (center + 0.5 * 2.5);
        let snapping = (SNAPPING_RADIUS as f64 + 1.0) * std::f64::consts::SQRT_2;
        Self {
            num_strongholds,
            ring,
            inner_radius,
            outer_radius,
            inner_radius_post_snapping: inner_radius - snapping,
            outer_radius_post_snapping: outer_radius + snapping,
        }
    }

    /// All rings, in order (port of `RingIterator`).
    pub fn all() -> &'static [Ring; NUM_RINGS] {
        static RINGS: OnceLock<[Ring; NUM_RINGS]> = OnceLock::new();
        RINGS.get_or_init(|| {
            let mut strongholds_in_ring = 1;
            let mut current_strongholds = 0;
            std::array::from_fn(|ring| {
                strongholds_in_ring += 2 * strongholds_in_ring / (ring as i32 + 1);
                strongholds_in_ring = strongholds_in_ring.min(NUM_STRONGHOLDS - current_strongholds);
                current_strongholds += strongholds_in_ring;
                Ring::new(strongholds_in_ring, ring)
            })
        })
    }

    pub fn get(i: usize) -> &'static Ring {
        &Self::all()[i]
    }

    /// The ring containing the given chunk radius, after snapping.
    pub fn containing(chunk_r: f64) -> Option<&'static Ring> {
        Self::all().iter().find(|r| r.in_ring(chunk_r))
    }

    /// The closest and second-closest ring centres to the given chunk coordinates.
    pub fn closest_rings(cx: f64, cz: f64) -> (&'static Ring, &'static Ring) {
        let r = (cx * cx + cz * cz).sqrt();
        let rings = Self::all();
        let mut closest = &rings[0];
        let mut next_closest = &rings[1];
        let mut closest_dist = (closest.center_radius() - r).abs();
        let mut next_closest_dist = (next_closest.center_radius() - r).abs();
        if next_closest_dist < closest_dist {
            std::mem::swap(&mut closest, &mut next_closest);
            std::mem::swap(&mut closest_dist, &mut next_closest_dist);
        }
        for ring in &rings[2..] {
            let dist = (ring.center_radius() - r).abs();
            if dist < closest_dist {
                next_closest = closest;
                next_closest_dist = closest_dist;
                closest = ring;
                closest_dist = dist;
            } else if dist < next_closest_dist {
                next_closest = ring;
                next_closest_dist = dist;
            }
        }
        (closest, next_closest)
    }

    pub fn center_radius(&self) -> f64 {
        (self.outer_radius + self.inner_radius) / 2.0
    }

    pub fn in_ring(&self, chunk_r: f64) -> bool {
        chunk_r >= self.inner_radius_post_snapping && chunk_r <= self.outer_radius_post_snapping
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_sizes_match_minecraft() {
        let sizes: Vec<i32> = Ring::all().iter().map(|r| r.num_strongholds).collect();
        assert_eq!(sizes, [3, 6, 10, 15, 21, 28, 36, 9]);
    }
}

use crate::util::{java_max, java_min};

/// Piecewise-constant density on `[min_x, min_x + length)`.
#[derive(Debug, Clone, PartialEq)]
pub struct DiscretizedDensity {
    discretized_density: Vec<f64>,
    min_x: f64,
    length: f64,
}

impl DiscretizedDensity {
    pub fn new(min_x: f64, max_x: f64) -> Self {
        let length = max_x - min_x;
        Self { discretized_density: vec![1.0 / length], min_x, length }
    }

    /// Sets the density to 0 everywhere, and redefines the number of discretization points.
    pub fn reset(&mut self, discretization_points: usize) {
        self.discretized_density = vec![0.0; discretization_points];
    }

    pub fn set_uniform(&mut self) {
        self.discretized_density.fill(1.0);
        self.normalize();
    }

    /// Adds density at the given x (has to be normalized after).
    pub fn add_density_at(&mut self, x: f64, density: f64) {
        let index = self.clamped_index(x);
        self.discretized_density[index] += density;
    }

    /// Adds density uniformly on the given interval (has to be normalized after).
    /// Total density added is proportional to the length of the interval.
    pub fn add_density(&mut self, min_x: f64, max_x: f64, density: f64) {
        let len = self.discretized_density.len() as i64;
        let index0 = (self.find_index_from_x(min_x) as i64).max(0);
        let index1 = (self.find_index_from_x(max_x) as i64 + 1).min(len);
        for i in index0..index1 {
            let min = java_max(min_x, self.x_from_index(i as i32));
            let max = java_min(max_x, self.x_from_index(i as i32 + 1));
            if max > min {
                self.discretized_density[i as usize] += density * (max - min);
            }
        }
    }

    /// Makes the integral equal to 1.
    pub fn normalize(&mut self) {
        let n = self.discretized_density.len() as f64;
        let mut integral = 0.0;
        for d in &self.discretized_density {
            integral += d * self.length / n;
        }
        for d in &mut self.discretized_density {
            *d /= integral;
        }
    }

    /// Java throws for x at or beyond the upper bound; the index is clamped here instead.
    pub fn density(&self, x: f64) -> f64 {
        self.discretized_density[self.clamped_index(x)]
    }

    fn clamped_index(&self, x: f64) -> usize {
        let i = self.find_index_from_x(x);
        (i.max(0) as usize).min(self.discretized_density.len() - 1)
    }

    fn find_index_from_x(&self, x: f64) -> i32 {
        (self.discretized_density.len() as f64 * (x - self.min_x) / self.length) as i32
    }

    fn x_from_index(&self, i: i32) -> f64 {
        self.min_x + self.length * f64::from(i) / self.discretized_density.len() as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interval_ending_just_before_bin_boundary_does_not_add_negative_density() {
        let mut density = DiscretizedDensity::new(0.0, 2.0 * std::f64::consts::PI);
        density.reset(48);
        // One ulp below the lower boundary of bin 27, which still rounds into bin 27
        density.add_density(0.0, 3.534291735288517, 1.0);
        assert!(density.density(3.6) >= 0.0, "density was {}", density.density(3.6));
    }
}

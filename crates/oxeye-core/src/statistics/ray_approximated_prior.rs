use crate::divine::DivineContext;
use crate::math;
use crate::position::OverworldRay;
use crate::stronghold::{Chunk, Ring, MAX_CHUNK};
use crate::version::McVersion;

use super::approximated_density;
use super::prior::divine_snapping_weight;

/// Prior computed only for chunks close to a ray: port of `RayApproximatedPrior`.
#[derive(Debug, Clone)]
pub struct RayApproximatedPrior {
    chunks: Vec<Chunk>,
}

impl RayApproximatedPrior {
    /// `tolerance` is the half-width of the cone around the ray, in radians.
    pub fn new(ray: &impl OverworldRay, tolerance: f64, divine_context: &DivineContext, version: McVersion) -> Self {
        Self { chunks: construct(ray, tolerance, divine_context, version, 2) }
    }

    /// With `samples` density points per chunk side instead of 2.
    #[doc(hidden)]
    pub fn with_samples(
        ray: &impl OverworldRay,
        tolerance: f64,
        divine_context: &DivineContext,
        version: McVersion,
        samples: i32,
    ) -> Self {
        Self { chunks: construct(ray, tolerance, divine_context, version, samples) }
    }

    /// One degree tolerance.
    pub fn with_default_tolerance(ray: &impl OverworldRay, divine_context: &DivineContext, version: McVersion) -> Self {
        Self::new(ray, 1.0 / 180.0 * std::f64::consts::PI, divine_context, version)
    }

    pub fn chunks(&self) -> &[Chunk] {
        &self.chunks
    }

    pub fn into_chunks(self) -> Vec<Chunk> {
        self.chunks
    }
}

fn construct(
    r: &impl OverworldRay,
    tolerance: f64,
    divine_context: &DivineContext,
    version: McVersion,
    n: i32,
) -> Vec<Chunk> {
    let range = 5000.0 / 16.0;
    let mut chunks = Vec::new();
    let phi = r.horizontal_angle() / 180.0 * std::f64::consts::PI;
    // direction vector
    let dx = -math::sin(phi);
    let dz = math::cos(phi);
    // boundary vectors
    let ux = -math::sin(phi - tolerance);
    let uz = math::cos(phi - tolerance);
    let vx = -math::sin(phi + tolerance);
    let vz = math::cos(phi + tolerance);
    let major_x = math::cos(phi) * math::cos(phi) < 0.5;
    let major_positive = if major_x { -math::sin(phi) > 0.0 } else { math::cos(phi) > 0.0 };
    // Subtract the stronghold chunk coord to center the grid at (8,8) (or (0,0) in 1.19).
    let coord = f64::from(version.stronghold_chunk_coord());
    let (o_major, o_minor) =
        if major_x { (r.x_in_overworld(), r.z_in_overworld()) } else { (r.z_in_overworld(), r.x_in_overworld()) };
    let origin_major = (o_major - coord) / 16.0;
    let origin_minor = (o_minor - coord) / 16.0;
    let iter_start_major = get_iter_start_major(origin_major, origin_minor, ux, uz, vx, vz, major_x, major_positive);
    let uk = if major_x { uz / ux } else { ux / uz };
    let vk = if major_x { vz / vx } else { vx / vz };
    let right_positive = if major_positive { vk - uk > 0.0 } else { uk - vk > 0.0 };
    let mut i = (if major_positive { iter_start_major.ceil() } else { iter_start_major.floor() }) as i32;
    let max_chunk = MAX_CHUNK;
    while (if major_x { (f64::from(i) - iter_start_major) / dx } else { (f64::from(i) - iter_start_major) / dz })
        < range
    {
        let minor_u = origin_minor + uk * (f64::from(i) - origin_major);
        let minor_v = origin_minor + vk * (f64::from(i) - origin_major);
        let mut j = (if right_positive { minor_u.ceil() } else { minor_u.floor() }) as i32;
        j = j.clamp(-max_chunk, max_chunk);
        while (if right_positive { f64::from(j) < minor_v } else { f64::from(j) > minor_v })
            && j <= max_chunk
            && j >= -max_chunk
        {
            let (cx, cz) = if major_x { (i, j) } else { (j, i) };
            let mut weight = 0.0;
            for k in 0..n {
                let x = f64::from(cx) - 0.5 + f64::from(k) / (f64::from(n) - 1.0);
                for l in 0..n {
                    let z = f64::from(cz) - 0.5 + f64::from(l) / (f64::from(n) - 1.0);
                    weight += stronghold_density(x, z, divine_context);
                }
            }
            weight /= f64::from(n) * f64::from(n);
            chunks.push(Chunk::with_weight(cx, cz, weight));
            j = j.wrapping_add(if right_positive { 1 } else { -1 });
        }
        i = i.wrapping_add(if major_positive { 1 } else { -1 });
    }
    chunks
}

fn stronghold_density(cx: f64, cz: f64, divine_context: &DivineContext) -> f64 {
    let mut relative_weight = 1.0;
    let chunk_r = (cx * cx + cz * cz).sqrt();
    if chunk_r <= Ring::get(0).outer_radius_post_snapping && divine_context.has_divine() {
        relative_weight *= divine_snapping_weight(cx, cz, divine_context);
    }
    relative_weight * approximated_density::density(cx, cz)
}

/// The major coord at which to start looking for chunks. If the player is outside the 8th ring
/// this is necessary because the nearest stronghold might be very far away.
#[allow(clippy::too_many_arguments)]
fn get_iter_start_major(
    o_major: f64,
    o_minor: f64,
    ux: f64,
    uz: f64,
    vx: f64,
    vz: f64,
    major_x: bool,
    major_positive: bool,
) -> f64 {
    let max_chunk = f64::from(MAX_CHUNK);
    if o_major * o_major + o_minor * o_minor <= f64::from(MAX_CHUNK * MAX_CHUNK) {
        return o_major;
    }
    let ox = if major_x { o_major } else { o_minor };
    let oz = if major_x { o_minor } else { o_major };
    // (0,0) is in the frustum if it is to the right of u and to the left of v
    let u_orth_mag = orthogonal_component(-ox, -oz, ux, uz);
    let v_orth_mag = orthogonal_component(-ox, -oz, vx, vz);
    if u_orth_mag > 0.0 && v_orth_mag < 0.0 {
        let o_mag = (ox * ox + oz * oz).sqrt();
        let ix = ox / o_mag * max_chunk;
        let iz = oz / o_mag * max_chunk;
        let m1 = o_major + project_and_get_major_component(ix - ox, iz - oz, ux, uz, major_x);
        let m2 = o_major + project_and_get_major_component(ix - ox, iz - oz, vx, vz, major_x);
        return if major_positive ^ (m1 > m2) { m1 } else { m2 };
    }
    let i_u_major = find_circle_intersection(ox, oz, ux, uz, max_chunk, major_x);
    let i_v_major = find_circle_intersection(ox, oz, vx, vz, max_chunk, major_x);
    if i_u_major != 0.0 || i_v_major != 0.0 {
        if i_u_major != 0.0 && i_v_major != 0.0 {
            return if major_positive ^ (i_u_major > i_v_major) { i_u_major } else { i_v_major };
        }
        if i_u_major != 0.0 {
            return i_u_major;
        }
        return i_v_major;
    }
    o_major
}

/// Magnitude of the vector pointing orthogonally from unit vector u to a (positive = right).
fn orthogonal_component(ax: f64, az: f64, ux: f64, uz: f64) -> f64 {
    let u_par_mag = ux * ax + uz * az;
    let u_orth_x = ux * u_par_mag - ax;
    let u_orth_z = uz * u_par_mag - az;
    uz * u_orth_x - ux * u_orth_z
}

fn project_and_get_major_component(ax: f64, az: f64, ux: f64, uz: f64, major_x: bool) -> f64 {
    let proj_mag = ax * ux + az * uz;
    if major_x {
        ux * proj_mag
    } else {
        uz * proj_mag
    }
}

fn find_circle_intersection(ox: f64, oz: f64, ux: f64, uz: f64, r: f64, major_x: bool) -> f64 {
    let o_dot_u = ox * ux + oz * uz;
    let a = o_dot_u * o_dot_u + r * r - ox * ox - oz * oz;
    if a < 0.0 {
        return 0.0;
    }
    let b = -o_dot_u - a.sqrt();
    if major_x {
        ox + b * ux
    } else {
        oz + b * uz
    }
}

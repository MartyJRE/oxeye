//! Port of `model.datastate.statistics`.

pub mod approximated_density;
mod discretized_density;
mod posterior;
mod prior;
mod ray_approximated_prior;

pub use discretized_density::DiscretizedDensity;
pub use posterior::{Approximations, Posterior, ThrowOutlier};
pub use prior::Prior;
pub use ray_approximated_prior::RayApproximatedPrior;

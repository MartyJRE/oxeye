mod common;

use common::{int, load, num, Checker};
use oxeye_core::divine::{DivineContext, DivineResult, Fossil};
use oxeye_core::statistics::{approximated_density, Prior, RayApproximatedPrior};
use oxeye_core::stronghold::{
    max_distance, Chunk, Ring, DIST_PARAM, MAX_CHUNK, NUM_RINGS, NUM_STRONGHOLDS, SNAPPING_RADIUS,
};
use oxeye_core::util::{get_phi, get_x, get_z, java_double_compare};
use oxeye_core::version::McVersion;
use serde_json::Value;

struct Ray {
    x: f64,
    z: f64,
    angle: f64,
}

impl oxeye_core::position::OverworldPosition for Ray {
    fn x_in_overworld(&self) -> f64 {
        self.x
    }
    fn z_in_overworld(&self) -> f64 {
        self.z
    }
}

impl oxeye_core::position::OverworldRay for Ray {
    fn horizontal_angle(&self) -> f64 {
        self.angle
    }
}

fn version(v: &Value) -> McVersion {
    serde_json::from_value(v.clone()).unwrap()
}

fn divine(fossil: &Value) -> DivineContext {
    DivineContext::new(fossil.as_i64().map(|x| Fossil::new(x as i32)))
}

fn triples(chunks: &[Chunk]) -> Vec<(i32, i32, f64)> {
    chunks.iter().map(|c| (c.x, c.z, c.weight)).collect()
}

/// Summary fields shared by prior_ray.json and prior_grid.json (`PriorFixtures.summarize`).
fn check_summary(ck: &Checker, id: &str, chunks: &[Chunk], s: &Value) {
    ck.eq(id, "num_chunks", chunks.len() as i64, int(&s["num_chunks"]));
    let nonzero = chunks.iter().filter(|c| c.weight != 0.0).count() as i64;
    ck.eq(id, "num_nonzero", nonzero, int(&s["num_nonzero"]));
    let sum: f64 = chunks.iter().fold(0.0, |acc, c| acc + c.weight);
    ck.close(id, "weight_sum", sum, &s["weight_sum"]);
    let all = triples(chunks);
    let n = all.len().min(3);
    let first: Vec<_> = all[..n].to_vec();
    let last: Vec<_> = all.iter().rev().take(n).copied().collect();
    ck.chunk_list(id, "first_in_iteration_order", &first, &s["first_in_iteration_order"]);
    ck.chunk_list(id, "last_in_iteration_order", &last, &s["last_in_iteration_order"]);
    let mut sorted = all.clone();
    sorted.sort_by(|a, b| java_double_compare(b.2, a.2).then(a.0.cmp(&b.0)).then(a.1.cmp(&b.1)));
    let top_n = s["top"].as_array().unwrap().len();
    ck.chunk_list(id, "top", &sorted[..top_n.min(sorted.len())], &s["top"]);
}

#[test]
fn replay_prior_ray() {
    let ck = Checker::new("prior_ray.json");
    let root = load("prior_ray.json");
    for s in root["scenarios"].as_array().unwrap() {
        let id = s["id"].as_str().unwrap();
        let ray = Ray { x: num(&s["x"]), z: num(&s["z"]), angle: num(&s["angle_deg"]) };
        let prior = RayApproximatedPrior::new(
            &ray,
            num(&s["tolerance_rad"]),
            &divine(&s["fossil_x"]),
            version(&s["mc_version"]),
        );
        check_summary(&ck, id, prior.chunks(), s);
    }
    ck.report();
}

#[test]
fn replay_prior_grid() {
    let ck = Checker::new("prior_grid.json");
    let root = load("prior_grid.json");
    for s in root["scenarios"].as_array().unwrap() {
        let id = s["id"].as_str().unwrap();
        let (cx, cz, r) = (int(&s["center_x"]) as i32, int(&s["center_z"]) as i32, int(&s["radius"]) as i32);
        let div = divine(&s["fossil_x"]);
        let prior = match s["kind"].as_str().unwrap() {
            "Prior" => Prior::new(cx, cz, r, &div),
            "ApproximatedPrior" => Prior::approximated(cx, cz, r, &div),
            other => panic!("unknown kind {other}"),
        };
        for (k, p) in s["probes"].as_array().unwrap().iter().enumerate() {
            let (px, pz) = (int(&p[0]) as i32, int(&p[1]) as i32);
            let found = prior.chunks().iter().find(|c| c.x == px && c.z == pz);
            match (&p[2], found) {
                (Value::Null, None) => {}
                (w, Some(c)) if !w.is_null() => ck.close(id, &format!("probe {k}"), c.weight, w),
                _ => panic!("{id}: probe {k} presence mismatch"),
            }
        }
        check_summary(&ck, id, prior.chunks(), s);
    }
    ck.report();
}

#[test]
fn replay_constants() {
    let ck = Checker::new("constants.json");
    let c = load("constants.json");
    ck.eq("constants", "snapping_radius", i64::from(SNAPPING_RADIUS), int(&c["snapping_radius"]));
    ck.eq("constants", "dist_param", i64::from(DIST_PARAM), int(&c["dist_param"]));
    ck.eq("constants", "num_strongholds", i64::from(NUM_STRONGHOLDS), int(&c["num_strongholds"]));
    ck.eq("constants", "num_rings", NUM_RINGS as i64, int(&c["num_rings"]));
    ck.eq("constants", "max_chunk", i64::from(MAX_CHUNK), int(&c["max_chunk"]));
    ck.eq(
        "constants",
        "coord_pre119",
        i64::from(McVersion::Pre119.stronghold_chunk_coord()),
        int(&c["stronghold_chunk_coord_pre119"]),
    );
    ck.eq(
        "constants",
        "coord_post119",
        i64::from(McVersion::Post119.stronghold_chunk_coord()),
        int(&c["stronghold_chunk_coord_post119"]),
    );
    for (i, r) in c["rings"].as_array().unwrap().iter().enumerate() {
        let ring = Ring::get(i);
        let id = format!("ring {i}");
        ck.eq(&id, "ring", ring.ring as i64, int(&r["ring"]));
        ck.eq(&id, "num_strongholds", i64::from(ring.num_strongholds), int(&r["num_strongholds"]));
        ck.close(&id, "inner_radius", ring.inner_radius, &r["inner_radius"]);
        ck.close(&id, "outer_radius", ring.outer_radius, &r["outer_radius"]);
        ck.close(&id, "inner_radius_post_snapping", ring.inner_radius_post_snapping, &r["inner_radius_post_snapping"]);
        ck.close(&id, "outer_radius_post_snapping", ring.outer_radius_post_snapping, &r["outer_radius_post_snapping"]);
        ck.close(&id, "center_radius", ring.center_radius(), &r["center_radius"]);
    }
    for (i, m) in c["max_distance"].as_array().unwrap().iter().enumerate() {
        ck.close(&format!("max_distance {i}"), "value", max_distance(num(&m[0]), num(&m[1])), &m[2]);
    }
    for (i, d) in c["approximated_density"].as_array().unwrap().iter().enumerate() {
        ck.close(
            &format!("approximated_density {i}"),
            "value",
            approximated_density::density(num(&d[0]), num(&d[1])),
            &d[2],
        );
    }
    for (i, d) in c["cumulative_polar"].as_array().unwrap().iter().enumerate() {
        ck.close(&format!("cumulative_polar {i}"), "value", approximated_density::cumulative_polar(num(&d[0])), &d[1]);
    }
    for d in c["divine"].as_array().unwrap() {
        let fossil = Fossil::new(int(&d["fossil_x"]) as i32);
        let id = format!("divine fossil {}", fossil.x);
        let ctx = DivineContext::new(Some(fossil));
        ck.close(&id, "relative_density", ctx.relative_density(), &d["relative_density"]);
        for (k, a) in d["angular_density"].as_array().unwrap().iter().enumerate() {
            ck.close(&id, &format!("angular_density {k}"), ctx.density_at_angle_before_snapping(num(&a[0])), &a[1]);
        }
        for (k, p) in d["closest_coords"].as_array().unwrap().iter().enumerate() {
            let pos = ctx.closest_coords(num(&p[0]), num(&p[1]), num(&p[2]));
            ck.close(&id, &format!("closest_coords {k} x"), pos.x, &p[3]);
            ck.close(&id, &format!("closest_coords {k} z"), pos.z, &p[4]);
        }
        let res = DivineResult::new(fossil);
        let coords =
            |v: &Value| -> Vec<(i64, i64)> { v.as_array().unwrap().iter().map(|p| (int(&p[0]), int(&p[1]))).collect() };
        let pairs = |v: &[oxeye_core::divine::DivineCoord]| -> Vec<(i64, i64)> {
            v.iter().map(|c| (i64::from(c.x), i64::from(c.z))).collect()
        };
        ck.eq(&id, "safe", pairs(&res.safe), coords(&d["safe"]));
        ck.eq(&id, "highroll", pairs(&res.highroll), coords(&d["highroll"]));
    }
    let none = DivineContext::new(None);
    ck.close("divine none", "relative_density", none.relative_density(), &c["divine_none_relative_density"]);
    ck.close("divine none", "density_at_1", none.density_at_angle_before_snapping(1.0), &c["divine_none_density_at_1"]);
    let h = &c["coords_helper"];
    ck.close("coords", "get_phi", get_phi(1.0, 2.0), &h[0]);
    ck.close("coords", "get_x", get_x(3.0, 0.5), &h[1]);
    ck.close("coords", "get_z", get_z(3.0, 0.5), &h[2]);
    ck.report();
}

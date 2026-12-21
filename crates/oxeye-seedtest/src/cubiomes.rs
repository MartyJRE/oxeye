//! Ground truth from the vendored cubiomes: stronghold positions with Minecraft's biome check, and spawn.

use oxeye_core::version::McVersion;

/// A Minecraft version the harness can generate worlds for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GameVersion {
    pub label: &'static str,
    /// The cubiomes enum constant the shim maps this version to.
    pub cubiomes: &'static str,
    code: i32,
}

pub const VERSIONS: [GameVersion; 7] = [
    GameVersion { label: "1.16", cubiomes: "MC_1_16_1", code: 116 },
    GameVersion { label: "1.17", cubiomes: "MC_1_17_1", code: 117 },
    GameVersion { label: "1.18", cubiomes: "MC_1_18_2", code: 118 },
    GameVersion { label: "1.19", cubiomes: "MC_1_19_4", code: 119 },
    GameVersion { label: "1.20", cubiomes: "MC_1_20_6", code: 120 },
    GameVersion { label: "1.21", cubiomes: "MC_1_21_1", code: 121 },
    GameVersion { label: "1.21.4", cubiomes: "MC_1_21_WD", code: 1214 },
];

impl GameVersion {
    pub fn parse(s: &str) -> Option<GameVersion> {
        let s = s.trim();
        let s = s.strip_suffix(".1").filter(|v| *v == "1.16" || *v == "1.17" || *v == "1.21").unwrap_or(s);
        VERSIONS.iter().copied().find(|v| v.label == s)
    }

    /// The eye-target convention oxeye and Ninjabrain Bot use for this version.
    pub fn mc(self) -> McVersion {
        McVersion::from_version_string(self.label).expect("known version")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stronghold {
    /// Chunk of the start piece.
    pub chunk: (i32, i32),
    /// Block of the portal-room staircase, (4, 4) in the chunk, as cubiomes reports it.
    pub staircase: (i32, i32),
    /// The ring position before the biome check moved it.
    pub ring_chunk: (i32, i32),
}

impl Stronghold {
    pub fn from_chunk(chunk: (i32, i32), ring_chunk: (i32, i32)) -> Self {
        Self { chunk, staircase: (chunk.0 * 16 + 4, chunk.1 * 16 + 4), ring_chunk }
    }

    /// The block an eye of ender flies towards: the chunk's (8, 8) block before 1.19, its (0, 0) block after.
    pub fn eye_target(&self, version: McVersion) -> (f64, f64) {
        let offset = version.stronghold_chunk_coord();
        (f64::from(self.chunk.0 * 16 + offset), f64::from(self.chunk.1 * 16 + offset))
    }
}

pub fn available() -> bool {
    cfg!(cubiomes)
}

#[cfg(cubiomes)]
mod ffi {
    use std::ffi::c_int;

    extern "C" {
        pub fn seedtest_strongholds(
            version_code: c_int,
            seed: u64,
            count: c_int,
            staircase_xz: *mut c_int,
            approx_xz: *mut c_int,
        ) -> c_int;
        pub fn seedtest_estimate_spawn(version_code: c_int, seed: u64, x: *mut c_int, z: *mut c_int) -> c_int;
    }
}

/// The first `count` strongholds of the world in generation order (ring by ring). `None` without cubiomes.
#[cfg(cubiomes)]
pub fn strongholds(version: GameVersion, seed: u64, count: usize) -> Option<Vec<Stronghold>> {
    let mut staircase = vec![0; 2 * count];
    let mut approx = vec![0; 2 * count];
    // SAFETY: both buffers hold `2 * count` ints, which is all the shim writes.
    let n = unsafe {
        ffi::seedtest_strongholds(version.code, seed, count as i32, staircase.as_mut_ptr(), approx.as_mut_ptr())
    };
    if n < 0 {
        return None;
    }
    Some(
        (0..n as usize)
            .map(|i| {
                let s = (staircase[2 * i], staircase[2 * i + 1]);
                Stronghold {
                    chunk: (s.0 >> 4, s.1 >> 4),
                    staircase: s,
                    ring_chunk: (approx[2 * i] >> 4, approx[2 * i + 1] >> 4),
                }
            })
            .collect(),
    )
}

#[cfg(not(cubiomes))]
pub fn strongholds(_version: GameVersion, _seed: u64, _count: usize) -> Option<Vec<Stronghold>> {
    None
}

/// cubiomes' `estimateSpawn`: the biome search of the spawn algorithm without the grass refinement.
#[cfg(cubiomes)]
pub fn estimate_spawn(version: GameVersion, seed: u64) -> Option<(i32, i32)> {
    let (mut x, mut z) = (0, 0);
    // SAFETY: the shim writes one int to each pointer.
    let r = unsafe { ffi::seedtest_estimate_spawn(version.code, seed, &mut x, &mut z) };
    (r == 0).then_some((x, z))
}

#[cfg(not(cubiomes))]
pub fn estimate_spawn(_version: GameVersion, _seed: u64) -> Option<(i32, i32)> {
    None
}

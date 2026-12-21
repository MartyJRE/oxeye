//! Builds the vendored cubiomes. If no working C compiler is found the crate still builds, without the
//! `cubiomes` cfg, and the harness reports that ground truth is unavailable instead of failing the workspace build.

use std::path::Path;

/// quadbase.c and util.c (quad-hut search, file and thread helpers) are vendored but not needed.
const SOURCES: [&str; 6] = ["noise.c", "biomes.c", "layers.c", "biomenoise.c", "generator.c", "finders.c"];

fn main() {
    println!("cargo::rustc-check-cfg=cfg(cubiomes)");
    println!("cargo:rerun-if-changed=csrc/shim.c");
    println!("cargo:rerun-if-changed=vendor/cubiomes");
    let vendor = Path::new("vendor/cubiomes");
    let mut build = cc::Build::new();
    build
        .include(vendor)
        .files(SOURCES.iter().map(|s| vendor.join(s)))
        .file("csrc/shim.c")
        .warnings(false)
        // Ground truth generation is the slow part even in debug test runs.
        .opt_level(3)
        // cubiomes relies on wrapping signed arithmetic (its makefile passes -fwrapv); MSVC does not optimise on
        // signed overflow, so it needs no equivalent.
        .flag_if_supported("-fwrapv");
    if build.get_compiler().is_like_msvc() {
        // Anonymous structs in unions and C99 headers.
        build.flag_if_supported("/std:c11");
    }
    match build.try_compile("cubiomes") {
        Ok(()) => println!("cargo:rustc-cfg=cubiomes"),
        Err(e) => println!("cargo:warning=cubiomes could not be built, seed tests are disabled: {e}"),
    }
}

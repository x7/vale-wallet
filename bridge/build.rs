use std::fs;
use std::path::{Path, PathBuf};

fn sources(dir: &Path, ext: &str) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .expect("core sources missing")
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().is_some_and(|x| x == ext))
        .collect();
    files.sort();

    files
}

fn main() {
    let core = Path::new("../core");
    let secp = core.join("third_party/secp256k1");
    let mono = core.join("third_party/monocypher");

    cc::Build::new()
        .file(secp.join("src/secp256k1.c"))
        .file(secp.join("src/precomputed_ecmult.c"))
        .file(secp.join("src/precomputed_ecmult_gen.c"))
        .include(secp.join("include"))
        .define("ENABLE_MODULE_RECOVERY", "1")
        .define("ECMULT_WINDOW_SIZE", "15")
        .define("COMB_BLOCKS", "43")
        .define("COMB_TEETH", "6")
        .warnings(false)
        .compile("secp256k1_vendored");

    cc::Build::new()
        .file(core.join("src/curve.c"))
        .file(mono.join("monocypher-ed25519.c"))
        .include(&mono)
        .warnings(false)
        .compile("monocypher_vendored");

    cxx_build::bridge("src/lib.rs")
        .files(sources(&core.join("src"), "cpp"))
        .file("cpp/ffi.cpp")
        .include(core.join("include"))
        .include(secp.join("include"))
        .include(&mono)
        .define("SECP256K1_STATIC", None)
        .std("c++20")
        .compile("vale_core");

    println!("cargo:rerun-if-changed=src/lib.rs");
    println!("cargo:rerun-if-changed=cpp");
    println!("cargo:rerun-if-changed=../core/src");
    println!("cargo:rerun-if-changed=../core/include");
}

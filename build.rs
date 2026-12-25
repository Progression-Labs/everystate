//! Names this build by what it was made from: `everystate::SOURCES`, a hash of every file under `src/`
//! and `lib/`, and `everystate::TOOLCHAIN`, the compiler. The version stands still between releases,
//! and a git pin says nothing of local edits.
use std::path::{Path, PathBuf};

fn files(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            files(&path, found);
        } else {
            found.push(path);
        }
    }
}

fn main() {
    let mut found = Vec::new();
    for dir in ["src", "lib"] {
        println!("cargo:rerun-if-changed={dir}");
        files(Path::new(dir), &mut found);
    }
    found.sort();
    // FNV-1a over each file's name, length and bytes.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for path in found {
        let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let head = format!("{}\0{}\0", path.display(), bytes.len());
        for byte in head.as_bytes().iter().chain(&bytes) {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    println!("cargo:rustc-env=EVERYSTATE_SOURCES={hash:016x}");
    let rustc = std::env::var_os("RUSTC").expect("cargo names the compiler");
    let said = std::process::Command::new(&rustc).arg("-V").output().unwrap_or_else(|e| panic!("{}: {e}", rustc.display()));
    let version = String::from_utf8(said.stdout).expect("a compiler version in UTF-8");
    assert!(said.status.success() && !version.trim().is_empty(), "{} -V said nothing", rustc.display());
    println!("cargo:rustc-env=EVERYSTATE_TOOLCHAIN={}", version.trim());
}

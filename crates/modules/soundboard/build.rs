//! Mikrofon efektinin DLL'ini (crates/apo) derler; modül onu içinde taşır, kurulumda Program Files'a
//! yazar. Cargo bir crate'in DLL'ini başka bir crate'e veremediği için burada ayrıca çağrılır, kendi
//! hedef klasörüyle: aynısı kullanılsa dıştaki cargo'nun kilidini sonsuza dek beklerdi. Hep `release`
//! derlenir ki geliştirme ve yayın aynı DLL'i taşısın.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let root = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../..");
    for p in ["crates/apo", "Cargo.toml", "Cargo.lock"] {
        println!("cargo:rerun-if-changed={}", root.join(p).display());
    }
    let target = env::var("TARGET").unwrap();
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    // OUT_DIR = target/<hedef>/<profil>/build/soundboard-*/out
    let dir = out.ancestors().nth(4).unwrap().join("apo");
    let status = Command::new(env::var("CARGO").unwrap())
        .current_dir(&root)
        .args(["build", "--release", "--package", "apo", "--target", &target, "--target-dir"])
        .arg(&dir)
        // Dıştaki derlemenin (clippy, test) ayarları DLL'i değiştirmesin.
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env_remove("RUSTC_WORKSPACE_WRAPPER")
        .status()
        .expect("cargo çalıştırılamadı");
    assert!(status.success(), "mikrofon efekti (crates/apo) derlenemedi");
    println!("cargo:rustc-env=APO_DLL={}", dir.join(&target).join("release/lyrebird_apo.dll").display());
}

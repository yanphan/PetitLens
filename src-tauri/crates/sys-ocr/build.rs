//! Links the static Tesseract and Leptonica built by `scripts/build-tesseract.ps1`.
//! Looks in $TESSERACT_DIR, else src-tauri/vendor/tesseract.

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=TESSERACT_DIR");
    let dir = std::env::var_os("TESSERACT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap())
                .join("../../vendor/tesseract")
        });
    let lib_dir = dir.join("lib");
    println!("cargo:rerun-if-changed={}", dir.join("VERSION").display());

    let libs: Vec<String> = std::fs::read_dir(&lib_dir)
        .map(|entries| {
            entries
                .filter_map(|e| e.ok())
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| n.ends_with(".lib"))
                .collect()
        })
        .unwrap_or_default();
    let find = |prefix: &str| {
        libs.iter()
            .find(|n| n.starts_with(prefix))
            .map(|n| n.trim_end_matches(".lib").to_owned())
    };
    let (Some(tesseract), Some(leptonica)) = (find("tesseract"), find("leptonica")) else {
        panic!(
            "static Tesseract not found in {}. Run `powershell -ExecutionPolicy Bypass -File scripts/build-tesseract.ps1` \
             from the repository root (a few minutes, once), or set TESSERACT_DIR.",
            lib_dir.display()
        );
    };

    println!("cargo:rustc-link-search=native={}", lib_dir.display());
    println!("cargo:rustc-link-lib=static={tesseract}");
    println!("cargo:rustc-link-lib=static={leptonica}");
    // Windows libraries Tesseract and Leptonica call into.
    for sys in ["ws2_32", "user32", "advapi32"] {
        println!("cargo:rustc-link-lib=dylib={sys}");
    }
}

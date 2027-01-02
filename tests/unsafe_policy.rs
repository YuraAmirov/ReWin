//! Only `src/platform.rs` may opt out of the crate-wide `unsafe_code = "deny"` lint.

use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn only_platform_module_may_allow_unsafe_code() {
    let mut files = Vec::new();
    rust_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );

    let mut allowing: Vec<String> = files
        .iter()
        .filter(|path| {
            std::fs::read_to_string(path)
                .unwrap()
                .contains("#![allow(unsafe_code)]")
        })
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    allowing.sort();

    assert_eq!(allowing, ["platform.rs"]);
}

//! Put the Python files of CBF in the program, and on Windows its icon and version.
//!
//! It also asks Git which CBF this is, so that the window can show it.
//!
//! For CBF it writes a table with the path and the text of every file in `vendor/cbf/src`, which
//! `src/model/worker.rs` gives to the Python inside the program.
//!
//! ---
//! architecture: [ARCH-PYTHON-01, ARCH-WINDOW-01]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

fn main() {
    let root =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("vendor/cbf/src");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", root.display());
    assert!(
        root.join("cbf/__init__.py").is_file(),
        "CBF is missing; run: git submodule update --init"
    );
    let mut files = Vec::new();
    collect(&root, &mut files);
    files.sort();
    let mut table = String::from("&[\n");
    for file in &files {
        let parts = file.strip_prefix(&root).unwrap().iter();
        let name = parts.map(|part| part.to_str().unwrap()).collect::<Vec<_>>();
        let name = name.join("/");
        table.push_str(&format!("    ({name:?}, include_str!({file:?})),\n"));
    }
    table.push(']');
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("cbf_files.rs"), table).unwrap();
    tell_version(&root);

    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/icon.ico");
        let mut resource = winresource::WindowsResource::new();
        // The name and the version come from `Cargo.toml`.
        resource.set_icon("assets/icon.ico").set("ProductName", "CBF Editor");
        resource.compile().unwrap();
    }
}

/// Give the program the day and the commit of CBF. CBF has no version numbers yet that differ.
fn tell_version(cbf: &Path) {
    let git = |arguments: &[&str]| {
        let output = Command::new("git").current_dir(cbf).args(arguments).output().ok()?;
        let text = String::from_utf8(output.stdout).ok()?;
        output.status.success().then(|| text.trim().to_owned())
    };
    // Another commit can have the same files, and must still show its own number.
    if let Some(head) = git(&["rev-parse", "--path-format=absolute", "--git-path", "HEAD"])
    {
        println!("cargo:rerun-if-changed={head}");
    }
    let version = git(&["log", "-1", "--format=%cs (%h)", "--abbrev=7"]);
    let version = version.expect("Git knows the commit of vendor/cbf");
    println!("cargo:rustc-env=CBF_VERSION={version}");
}

fn collect(folder: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect(&path, files);
        } else if path.extension().is_some_and(|ending| ending == "py") {
            files.push(path);
        }
    }
}

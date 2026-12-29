//! Check that every file says what it is for, and refers to a page that exists.
//!
//! ---
//! architecture: [ARCH-HEADERS-01]

use std::fs;
use std::path::{Path, PathBuf};

fn files(folder: &str, ending: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join(folder)];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|end| end == ending) {
                found.push(path);
            }
        }
    }
    found
}

fn pages() -> Vec<String> {
    let pages = files("docs/architecture", "md");
    let id = |path: PathBuf| {
        let text = fs::read_to_string(&path).unwrap();
        let line = text.lines().find_map(|line| line.strip_prefix("id: "));
        line.unwrap_or_else(|| panic!("{} has no id", path.display())).to_owned()
    };
    pages.into_iter().map(id).collect()
}

/// Whoever opens a file must see at once why it exists, and where to read about the choice
/// behind it. A reference to a page that is gone would send them nowhere.
#[test]
fn every_file_explains_itself() {
    let pages = pages();
    let mut sources = files("src", "rs");
    sources.extend(files("src", "py"));
    sources.extend(files("tests", "rs"));
    sources.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("build.rs"));
    for path in sources {
        let text = fs::read_to_string(&path).unwrap();
        let place = path.display();
        assert!(text.starts_with("//! ") || text.starts_with("\"\"\""), "{place}: no text");
        let line = text.lines().find_map(|line| {
            line.trim_start_matches("//! ").strip_prefix("architecture: [")
        });
        let line = line.unwrap_or_else(|| panic!("{place}: no reference"));
        for id in line.trim_end_matches(']').split(", ") {
            assert!(pages.iter().any(|page| page == id), "{place}: {id} does not exist");
        }
    }
}

/// A test that fails must tell what goes wrong for the user, so every test has a text.
#[test]
fn every_test_has_an_explanation() {
    for path in files("src", "rs").into_iter().chain(files("tests", "rs")) {
        let text = fs::read_to_string(&path).unwrap();
        let lines: Vec<_> = text.lines().map(str::trim).collect();
        for pair in lines.windows(2).filter(|pair| pair[1] == "#[test]") {
            assert!(pair[0].starts_with("///"), "{}: {pair:?}", path.display());
        }
    }
}

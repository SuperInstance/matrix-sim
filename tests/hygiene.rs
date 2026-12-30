use std::fs;
use std::path::{Path, PathBuf};

fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("read_dir") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            collect_rs(&path, out);
        } else if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

#[test]
fn src_has_no_128_bit_integers() {
    let mut files = Vec::new();
    collect_rs(Path::new("src"), &mut files);
    assert!(!files.is_empty());
    for file in &files {
        let text = fs::read_to_string(file).expect("read");
        for needle in ["i128", "u128", "__int128"] {
            assert!(
                !text.contains(needle),
                "{} contains {}",
                file.display(),
                needle
            );
        }
    }
}

#[test]
fn no_unsafe_and_no_std_core() {
    let lib = fs::read_to_string("src/lib.rs").expect("read lib.rs");
    assert!(lib.contains("#![no_std]"));
    assert!(lib.contains("#![forbid(unsafe_code)]"));
    let mut files = Vec::new();
    collect_rs(Path::new("src"), &mut files);
    for file in &files {
        let text = fs::read_to_string(file).expect("read");
        assert!(!text.contains("unsafe {"), "{} uses unsafe", file.display());
        if file.components().any(|c| c.as_os_str() == "bin") {
            continue;
        }
        // Core modules (everything except the host binary) must not pull in std.
        assert!(
            !text.contains("use std::") && !text.contains("extern crate std"),
            "{} uses std",
            file.display()
        );
    }
}

#[test]
fn zero_external_dependencies() {
    let toml = fs::read_to_string("Cargo.toml").expect("read Cargo.toml");
    let has_dep_table = toml.lines().any(|line| {
        let t = line.trim();
        !t.starts_with('#')
            && (t.starts_with("[dependencies")
                || t.starts_with("[build-dependencies")
                || t.starts_with("[dev-dependencies"))
    });
    assert!(
        !has_dep_table,
        "Cargo.toml must not declare dependency tables"
    );
    // A crates.io mention is only allowed in the metadata fields that point
    // at the published crate, never as a dependency source.
    for line in toml.lines() {
        let t = line.trim();
        if t.starts_with('#') {
            continue;
        }
        if t.contains("crates.io") {
            assert!(
                t.starts_with("homepage =") || t.starts_with("documentation ="),
                "Cargo.toml must not depend on crates.io: {}",
                line
            );
        }
    }
    let lock = Path::new("Cargo.lock");
    if lock.exists() {
        let text = fs::read_to_string(lock).expect("read Cargo.lock");
        let pkgs: Vec<&str> = text
            .lines()
            .filter(|l| l.trim_start().starts_with("name = "))
            .collect();
        assert_eq!(
            pkgs,
            vec!["name = \"matrix-sim\""],
            "only this crate may be locked"
        );
    }
}

#[test]
fn deliverables_present() {
    // Files that ship in the published package.
    for name in ["README.md", "RESULTS.md"] {
        assert!(Path::new(name).exists(), "missing {}", name);
        let len = fs::metadata(name).expect("metadata").len();
        assert!(len > 0, "empty {}", name);
    }
    // `off-duty.md` is an internal session note and `frames/` holds
    // regenerable PNG/ASCII strips (`cargo run --release -- emit`); both are
    // excluded from the published package, so they are only checked when the
    // source checkout provides them.
    let optional = [
        "off-duty.md",
        "frames/mode_a_fixture_strip.png",
        "frames/mode_b_fixture_strip.png",
        "frames/mode_c_fixture_strip.png",
    ];
    for name in optional {
        let path = Path::new(name);
        if !path.exists() {
            continue;
        }
        let len = fs::metadata(name).expect("metadata").len();
        assert!(len > 0, "empty {}", name);
    }
    // PNG signature check on the three mode strips
    for name in [
        "frames/mode_a_fixture_strip.png",
        "frames/mode_b_fixture_strip.png",
        "frames/mode_c_fixture_strip.png",
    ] {
        let path = Path::new(name);
        if !path.exists() {
            continue;
        }
        let bytes = fs::read(name).expect("read png");
        assert_eq!(
            &bytes[..8],
            &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]
        );
    }
}

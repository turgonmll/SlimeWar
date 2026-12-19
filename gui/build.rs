//! Builds the sprites from ../assets into the program, so the game is a
//! single file (plus the engine) on both Linux and Windows, and reads Claude
//! Net's version from ../claude-ai/Cargo.toml for the AI menu.
use std::fmt::Write;
use std::path::{Path, PathBuf};

fn walk(dir: &Path, root: &Path, out: &mut Vec<(String, PathBuf)>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            walk(&p, root, out);
        } else if p.extension().is_some_and(|e| e == "png") {
            let name = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            out.push((name, p.canonicalize().unwrap()));
        }
    }
}

fn main() {
    // read when the build runs, so moving the project folder is fine
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../assets");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut files = Vec::new();
    walk(&root, &root, &mut files);
    let mut code = String::from("pub static FILES: &[(&str, &[u8])] = &[\n");
    for (name, path) in files {
        println!("cargo:rerun-if-changed={}", path.display());
        writeln!(code, "    ({name:?}, include_bytes!({:?})),", path.display().to_string()).unwrap();
    }
    code.push_str("];\n");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("assets.rs");
    std::fs::write(out, code).unwrap();

    // Claude Net's version, shown next to its name in the AI menu
    let toml = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../claude-ai/Cargo.toml");
    println!("cargo:rerun-if-changed={}", toml.display());
    let text = std::fs::read_to_string(&toml).unwrap();
    let version = text
        .lines()
        .find_map(|l| l.strip_prefix("version = ").map(|v| v.trim().trim_matches('"').to_string()))
        .expect("version in claude-ai/Cargo.toml");
    println!("cargo:rustc-env=CLAUDE_NET_VERSION={version}");
}

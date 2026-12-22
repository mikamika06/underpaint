use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn walk(dir: &Path, base: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
    entries.sort();
    for p in entries {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with('.') {
            continue;
        }
        if p.is_dir() {
            walk(&p, base, out);
        } else if let Ok(rel) = p.strip_prefix(base) {
            let rel = rel.to_string_lossy().replace('\\', "/");
            if rel.ends_with(".map") {
                continue;
            }
            out.push((rel, p.clone()));
        }
    }
}

fn lit(p: &Path) -> String {
    format!("{:?}", p.to_string_lossy())
}

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = manifest.join("..").join("..");
    let dist = match std::env::var("UNDERPAINT_EDITOR_DIST") {
        Ok(d) if !d.is_empty() => PathBuf::from(d),
        _ => root.join("editor").join("dist"),
    };
    let guide_dir = root.join("docs").join("guide");
    println!("cargo:rerun-if-env-changed=UNDERPAINT_EDITOR_DIST");
    println!("cargo:rerun-if-changed=build.rs");
    for p in [&dist, &guide_dir] {
        if p.exists() {
            println!("cargo:rerun-if-changed={}", p.display());
        } else if let Some(parent) = p.parent() {
            println!("cargo:rerun-if-changed={}", parent.display());
        }
    }
    for f in ["AGENTS.md", "docs/FORMAT.md"] {
        println!("cargo:rerun-if-changed={}", root.join(f).display());
    }

    let mut files = Vec::new();
    if dist.join("index.html").exists() {
        walk(&dist, &dist, &mut files);
    }
    let mut guides = Vec::new();
    walk(&guide_dir, &guide_dir, &mut guides);
    guides.retain(|(n, _)| n.ends_with(".md") && !n.contains('/'));

    let mut s = String::new();
    s.push_str("pub static EDITOR: &[(&str, &[u8])] = &[\n");
    for (rel, p) in &files {
        let _ = writeln!(s, "    ({:?}, include_bytes!({})),", rel, lit(p));
    }
    s.push_str("];\n");
    s.push_str("pub static GUIDES: &[(&str, &str)] = &[\n");
    for (rel, p) in &guides {
        let name = rel.trim_end_matches(".md");
        let _ = writeln!(s, "    ({:?}, include_str!({})),", name, lit(p));
    }
    s.push_str("];\n");
    let _ = writeln!(s, "pub static AGENTS: &str = include_str!({});", lit(&root.join("AGENTS.md")));
    let _ = writeln!(s, "pub static FORMAT: &str = include_str!({});", lit(&root.join("docs").join("FORMAT.md")));
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("embedded.rs");
    std::fs::write(out, s).unwrap();
}

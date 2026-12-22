use std::path::{Path, PathBuf};
use underpaint_core::{Engine, Scene};

pub const TARGETS: &[&str] = &["html"];

pub fn slug(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    let s = s.trim_matches('-').to_string();
    if s.is_empty() {
        "screen".into()
    } else {
        s
    }
}

fn put(dir: &Path, name: &str, data: &[u8], out: &mut Vec<PathBuf>) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
    let p = dir.join(name);
    crate::doc::write_atomic(&p, data).map_err(|e| format!("{}: {}", p.display(), e))?;
    out.push(p);
    Ok(())
}

pub fn export(_eng: &Engine, list: &[&Scene], target: &str, dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    match target {
        "html" | "css" => {
            for s in list {
                let d = dir.join(slug(&s.name));
                let html = underpaint_core::html::export(s, "InterVariable.ttf", true);
                put(&d, "index.html", html.as_bytes(), &mut out)?;
                put(&d, "InterVariable.ttf", underpaint_core::text::FONT_DATA, &mut out)?;
            }
            Ok(out)
        }
        "react" | "tailwind" | "swiftui" => Err(format!("export to {} is not in this build yet; targets: {}", target, TARGETS.join(", "))),
        other => Err(format!("unknown export target `{}`; targets: html, react, swiftui", other)),
    }
}

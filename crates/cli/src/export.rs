use std::path::{Path, PathBuf};
use underpaint_core::export::{self as core_export, Input, Options, Target};
use underpaint_core::{Engine, Loaded, Scene};

pub const TARGETS: &[&str] = &["html", "react", "css", "tailwind"];

pub fn export(eng: &Engine, loaded: &Loaded, list: &[&Scene], target: &str, dir: &Path) -> Result<Vec<PathBuf>, String> {
    export_with(eng, loaded, list, target, dir, &Options::default())
}

pub fn export_with(eng: &Engine, loaded: &Loaded, list: &[&Scene], target: &str, dir: &Path, opts: &Options) -> Result<Vec<PathBuf>, String> {
    let t = match Target::parse(target) {
        Some(t) => t,
        None if target.eq_ignore_ascii_case("swiftui") => return Err(format!("export to swiftui is not in this build yet; targets: {}", TARGETS.join(", "))),
        None => return Err(format!("unknown export target `{}`; targets: {}", target, TARGETS.join(", "))),
    };
    let input = Input { engine: eng, loaded, scenes: list.to_vec(), load: None };
    let files = core_export::export(&input, t, opts)?;
    let mut out = Vec::new();
    for f in &files {
        let p = dir.join(&f.path);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {}", parent.display(), e))?;
        }
        crate::doc::write_atomic(&p, f.as_bytes()).map_err(|e| format!("{}: {}", p.display(), e))?;
        out.push(p);
    }
    Ok(out)
}

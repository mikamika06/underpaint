use crate::doc;
use std::path::{Path, PathBuf};
use underpaint_core::{ast, diff};

pub const DIR: &str = ".underpaint";
const LISTED: usize = 40;

fn copy_path(file: &str) -> Option<PathBuf> {
    let p = Path::new(file);
    Some(doc::base_of(file).join(DIR).join("seen").join(p.file_name()?))
}

pub fn has(file: &str) -> bool {
    copy_path(file).map(|p| p.exists()).unwrap_or(false)
}

pub fn remember(file: &str, text: &str) {
    let Some(copy) = copy_path(file) else { return };
    let Some(dir) = copy.parent() else { return };
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let ignore = doc::base_of(file).join(DIR).join(".gitignore");
    if !ignore.exists() {
        let _ = std::fs::write(ignore, "*\n");
    }
    let _ = doc::write_atomic(&copy, text.as_bytes());
}

fn line_changes(old: &str, new: &str) -> Vec<String> {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    let mut out: Vec<String> = a[head..a.len() - tail].iter().enumerate().map(|(i, l)| format!("old line {} removed: {}", head + i + 1, l.trim())).collect();
    out.extend(b[head..b.len() - tail].iter().enumerate().map(|(i, l)| format!("line {} is now: {}", head + i + 1, l.trim())));
    out
}

pub fn changes(file: &str, current: &str) -> Option<String> {
    let seen = std::fs::read_to_string(copy_path(file)?).ok()?;
    if seen == current || doc::canonical(&seen) == doc::canonical(current) {
        return None;
    }
    let mut list = match (ast::parse(&seen), ast::parse(current)) {
        (Ok(a), Ok(b)) => diff::diff_docs(&a, &b),
        _ => line_changes(&seen, current),
    };
    if list.is_empty() {
        list = line_changes(&doc::canonical(&seen), &doc::canonical(current));
    }
    let more = list.len().saturating_sub(LISTED);
    list.truncate(LISTED);
    let mut out: String = list.iter().map(|l| format!("  - {}\n", l)).collect();
    if more > 0 {
        out.push_str(&format!("  - and {} more\n", more));
    }
    Some(out)
}

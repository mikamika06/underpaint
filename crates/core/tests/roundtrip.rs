use std::path::{Path, PathBuf};
use underpaint_core::{ast, layout_json, Engine};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn up_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if p.is_dir() {
            if !matches!(name, "target" | "node_modules" | ".git" | "dist" | ".box-out") {
                up_files(&p, out);
            }
        } else if name.ends_with(".up") {
            out.push(p);
        }
    }
}

fn comments(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in src.lines() {
        let b = line.as_bytes();
        let mut in_str = false;
        let mut i = 0;
        while i < b.len() {
            if in_str {
                if b[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if b[i] == b'"' {
                    in_str = false;
                }
            } else if b[i] == b'"' {
                in_str = true;
            } else if b[i] == b'/' && i + 1 < b.len() && b[i + 1] == b'/' && (i == 0 || b[i - 1] == b' ' || b[i - 1] == b'\t') {
                out.push(line[i + 2..].trim_end().to_string());
                break;
            }
            i += 1;
        }
    }
    out
}

fn layouts(eng: &Engine, src: &str, base: &Path) -> Vec<String> {
    let loaded = eng.parse(src, Some(base)).expect("parse");
    eng.scenes(&loaded).iter().map(|s| layout_json(s).to_string()).collect()
}

#[test]
fn every_up_file_round_trips() {
    let mut files = Vec::new();
    up_files(&root(), &mut files);
    files.sort();
    assert!(files.len() >= 30, "found only {} .up files", files.len());
    let eng = Engine::new();
    for f in &files {
        let src = std::fs::read_to_string(f).unwrap();
        let d1 = ast::parse(&src).unwrap_or_else(|e| panic!("{}: {}", f.display(), e));
        let p1 = ast::print_doc(&d1);
        let d2 = ast::parse(&p1).unwrap_or_else(|e| panic!("{} printed: {}\n{}", f.display(), e, p1));
        let p2 = ast::print_doc(&d2);
        assert_eq!(p1, p2, "{} is not stable under print(parse(..))", f.display());
        let printed_comments = comments(&p1);
        for c in comments(&src) {
            assert!(printed_comments.contains(&c), "{}: comment `//{}` lost", f.display(), c);
        }
        assert_eq!(ast::doc_from_json(&ast::doc_to_json(&d1)).unwrap(), d1, "{}: JSON form is lossy", f.display());
        let base = f.parent().unwrap();
        assert_eq!(layouts(&eng, &src, base), layouts(&eng, &p1, base), "{}: printing changed the layout", f.display());
    }
}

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

fn twelve_screens() -> String {
    let names = ["01-login", "02-signup", "03-settings", "04-pricing", "05-dashboard", "06-messages", "07-profile", "08-checkout", "09-onboarding", "10-product", "11-notifications", "13-search"];
    let mut parts = Vec::new();
    for (k, n) in names.iter().enumerate() {
        let src = std::fs::read_to_string(root().join("tests/corpus-tuning").join(format!("{}.up", n))).unwrap();
        let lines: Vec<String> = src
            .lines()
            .map(|l| {
                let t = l.trim_start();
                let ind = &l[..l.len() - t.len()];
                let starts_upper = t.chars().next().map(|c| c.is_ascii_uppercase()).unwrap_or(false);
                if let Some(rest) = t.strip_prefix("component ") {
                    let end = rest.find(|c: char| c.is_whitespace()).unwrap_or(rest.len());
                    format!("component {}K{}{}", &rest[..end], k, &rest[end..])
                } else if !ind.is_empty() && starts_upper {
                    let end = t.find(|c: char| c.is_whitespace()).unwrap_or(t.len());
                    format!("{}{}K{}{}", ind, &t[..end], k, &t[end..])
                } else {
                    l.to_string()
                }
            })
            .collect();
        parts.push(lines.join("\n"));
    }
    parts.join("\n")
}

#[test]
#[ignore]
fn bench_render_tree_twelve_screens() {
    let src = twelve_screens();
    let doc = ast::parse(&src).unwrap();
    let eng = Engine::new();
    let base = root().join("tests/corpus-tuning");
    let files = move |s: &str| std::fs::read(base.join(s)).map_err(|e| e.to_string());
    let none = |_: &str| -> Result<Vec<u8>, String> { Err("off".into()) };
    for (label, loader) in [("with images", &files as &underpaint_core::image::Loader), ("without images", &none)] {
        let mut times = Vec::new();
        let mut len = 0;
        for _ in 0..15 {
            let t = std::time::Instant::now();
            let s = underpaint_core::rtree::render_tree(&eng, &doc, doc.pages[0].id, None, loader).unwrap();
            times.push(t.elapsed().as_secs_f64() * 1000.0);
            len = s.len();
        }
        times.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let frames: Vec<&ast::Node> = doc.pages[0].children.iter().collect();
        let t = std::time::Instant::now();
        let screens = underpaint_core::model::resolve_frames(&doc, &frames, None);
        let resolve_ms = t.elapsed().as_secs_f64() * 1000.0;
        let t = std::time::Instant::now();
        let ctx = underpaint_core::layout::LayoutCtx { text: &eng.text, loader };
        let n: usize = screens.iter().map(|s| underpaint_core::layout::build_scene(s, &ctx).nodes.len()).sum();
        let layout_ms = t.elapsed().as_secs_f64() * 1000.0;
        println!("{}: median {:.2} ms, min {:.2} ms, {} nodes, {} KB json, resolve {:.2} ms, layout {:.2} ms", label, times[7], times[0], n, len / 1024, resolve_ms, layout_ms);
    }
}

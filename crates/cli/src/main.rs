mod mcp;

use underpaint_core::{checks, diff, html, icons, layout_json, patch, pick_scene, svg, text::TextSpec, Engine, Loaded, Scene};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::exit;
use std::time::Instant;

pub const GUIDE: &str = include_str!("../../../AGENTS.md");

const HELP: &str = "underpaint: an agent writes a screen, underpaint draws it and lists every overflow, overlap and low-contrast label.

usage:
  underpaint render FILE [-o OUT.png|OUT.svg] [--screen NAME] [--scale N] [--overlay]
  underpaint check  FILE [--json] [--screen NAME] [--only a,b] [--png OUT.png] [--strict]
  underpaint diff   A B [-o OUT.png] [--json] [--screen NAME]
  underpaint patch  FILE OPS.json [--dry-run]
  underpaint layout FILE [--screen NAME]
  underpaint html   FILE [-o OUT.html] [--font-url URL] [--screen NAME]
  underpaint export FILE --to html|react|css|tailwind [-o DIR] [--screen NAME] [--json]
  underpaint fmt    FILE
  underpaint icons  [QUERY]
  underpaint measure \"TEXT\" [--size 16] [--weight 400] [--width W]
  underpaint guide
  underpaint mcp
  underpaint bench  FILE [-n 100]

FILE is a .up screen file (or JSON). `underpaint guide` prints the format.
check exits with 1 when there are errors (with --strict, also on warnings).";

struct Args {
    pos: Vec<String>,
    flags: HashMap<String, String>,
}

impl Args {
    fn parse(v: &[String]) -> Args {
        let takes = ["-o", "--out", "--screen", "--scale", "--only", "--png", "--font-url", "--size", "--weight", "--width", "-n", "--lh", "--to", "-t"];
        let mut pos = Vec::new();
        let mut flags = HashMap::new();
        let mut i = 0;
        while i < v.len() {
            let a = &v[i];
            if a.starts_with('-') && a.len() > 1 && a.parse::<f64>().is_err() {
                if let Some((k, val)) = a.split_once('=') {
                    flags.insert(k.to_string(), val.to_string());
                } else if takes.contains(&a.as_str()) && i + 1 < v.len() {
                    flags.insert(a.clone(), v[i + 1].clone());
                    i += 1;
                } else {
                    flags.insert(a.clone(), String::new());
                }
            } else {
                pos.push(a.clone());
            }
            i += 1;
        }
        Args { pos, flags }
    }
    fn get(&self, names: &[&str]) -> Option<&str> {
        names.iter().find_map(|n| self.flags.get(*n).map(|s| s.as_str()))
    }
    fn has(&self, n: &str) -> bool {
        self.flags.contains_key(n)
    }
}

fn die(msg: &str, code: i32) -> ! {
    eprintln!("underpaint: {}", msg);
    exit(code)
}

pub fn load(eng: &Engine, file: &str) -> Result<Loaded, String> {
    let src = if file == "-" {
        let mut s = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut s).map_err(|e| e.to_string())?;
        s
    } else {
        std::fs::read_to_string(file).map_err(|e| format!("{}: {}", file, e))?
    };
    let base = if file == "-" { std::env::current_dir().ok() } else { Path::new(file).parent().map(|p| if p.as_os_str().is_empty() { PathBuf::from(".") } else { p.to_path_buf() }) };
    eng.parse(&src, base.as_deref()).map_err(|e| format!("{}:{}", file, if e.line > 0 { format!("{}: {}", e.line, e.msg) } else { format!(" {}", e.msg) }))
}

fn scenes_for<'a>(all: &'a [Scene], a: &Args) -> Vec<&'a Scene> {
    match a.get(&["--screen"]) {
        Some(n) => match pick_scene(all, Some(n)) {
            Ok(s) => vec![s],
            Err(e) => die(&e, 2),
        },
        None => {
            if all.is_empty() {
                die("the file has no screen; add one: screen Main w=390 h=844", 2)
            }
            all.iter().collect()
        }
    }
}

fn out_path(file: &str, a: &Args, scene: &Scene, multi: bool, ext: &str) -> PathBuf {
    if let Some(o) = a.get(&["-o", "--out"]) {
        let p = PathBuf::from(o);
        if multi {
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("out").to_string();
            let e = p.extension().and_then(|s| s.to_str()).unwrap_or(ext).to_string();
            return p.with_file_name(format!("{}-{}.{}", stem, scene.name, e));
        }
        return p;
    }
    let p = Path::new(file);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("screen");
    let name = if multi { format!("{}-{}.{}", stem, scene.name, ext) } else { format!("{}.{}", stem, ext) };
    p.with_file_name(name)
}

fn cmd_render(a: &Args) {
    let file = a.pos.get(1).cloned().unwrap_or_else(|| die("render needs a FILE", 2));
    let eng = Engine::new();
    let loaded = load(&eng, &file).unwrap_or_else(|e| die(&e, 2));
    let all = eng.scenes(&loaded);
    let list = scenes_for(&all, a);
    let scale: f32 = a.get(&["--scale"]).and_then(|s| s.parse().ok()).unwrap_or(2.0);
    let multi = list.len() > 1;
    for s in list {
        let report = if a.has("--overlay") { Some(eng.check(s)) } else { None };
        let svg_out = a.get(&["-o", "--out"]).map(|o| o.ends_with(".svg")).unwrap_or(false);
        let out = out_path(&file, a, s, multi, if svg_out { "svg" } else { "png" });
        let t = Instant::now();
        if svg_out {
            let data = svg::export(s, &eng.text, report.as_ref());
            std::fs::write(&out, data).unwrap_or_else(|e| die(&format!("{}: {}", out.display(), e), 2));
        } else {
            let png = eng.render_png(s, scale, report.as_ref());
            std::fs::write(&out, png).unwrap_or_else(|e| die(&format!("{}: {}", out.display(), e), 2));
        }
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let extra = match &report {
            Some(r) => format!(", {} errors, {} warnings", r.errors(), r.warnings()),
            None => String::new(),
        };
        println!("{} -> {} ({}x{}, {:.1} ms{})", s.name, out.display(), s.w, s.h, ms, extra);
    }
}

fn cmd_check(a: &Args) {
    let file = a.pos.get(1).cloned().unwrap_or_else(|| die("check needs a FILE", 2));
    let eng = Engine::new();
    let json_mode = a.has("--json");
    let loaded = match load(&eng, &file) {
        Ok(l) => l,
        Err(e) => {
            if json_mode {
                println!("{}", serde_json::json!({"ok": false, "parse_error": e}));
                exit(2);
            }
            die(&e, 2)
        }
    };
    let all = eng.scenes(&loaded);
    let list = scenes_for(&all, a);
    let only: Option<Vec<String>> = a.get(&["--only"]).map(|s| s.split(',').map(|x| x.trim().to_string()).collect());
    let mut errors = 0;
    let mut warnings = 0;
    let mut reports = Vec::new();
    let multi = list.len() > 1;
    for s in &list {
        let r = checks::run(s, &eng.text, only.as_deref());
        errors += r.errors();
        warnings += r.warnings();
        if let Some(png) = a.get(&["--png"]) {
            let p = if multi { out_path(png, &Args { pos: vec![], flags: HashMap::new() }, s, true, "png") } else { PathBuf::from(png) };
            let data = eng.render_png(s, 2.0, Some(&r));
            std::fs::write(&p, data).unwrap_or_else(|e| die(&format!("{}: {}", p.display(), e), 2));
        }
        reports.push(r);
    }
    if json_mode {
        if reports.len() == 1 {
            println!("{}", serde_json::to_string_pretty(&reports[0].to_json()).unwrap());
        } else {
            let v: Vec<_> = reports.iter().map(|r| r.to_json()).collect();
            println!("{}", serde_json::to_string_pretty(&v).unwrap());
        }
    } else {
        for r in &reports {
            print!("{}", r.to_text());
        }
    }
    if errors > 0 || (a.has("--strict") && warnings > 0) {
        exit(1);
    }
}

fn cmd_diff(a: &Args) {
    let fa = a.pos.get(1).cloned().unwrap_or_else(|| die("diff needs two files", 2));
    let fb = a.pos.get(2).cloned().unwrap_or_else(|| die("diff needs two files", 2));
    let eng = Engine::new();
    let la = load(&eng, &fa).unwrap_or_else(|e| die(&e, 2));
    let lb = load(&eng, &fb).unwrap_or_else(|e| die(&e, 2));
    let sa = eng.scenes(&la);
    let sb = eng.scenes(&lb);
    let name = a.get(&["--screen"]);
    let s1 = pick_scene(&sa, name).unwrap_or_else(|e| die(&e, 2));
    let s2 = pick_scene(&sb, name.or(Some(s1.name.as_str())).filter(|n| sb.iter().any(|s| s.name == *n))).unwrap_or_else(|e| die(&e, 2));
    let r1 = eng.check(s1);
    let r2 = eng.check(s2);
    let mut d = diff::diff_scenes(s1, s2, &r1, &r2);
    let scale = 2.0;
    let p1 = eng.render(s1, scale, None);
    let p2 = eng.render(s2, scale, None);
    let img = diff::pixel_diff(&p1, &p2, &mut d, scale);
    if let Some(o) = a.get(&["-o", "--out"]) {
        std::fs::write(o, underpaint_core::image::encode_png(&img)).unwrap_or_else(|e| die(&format!("{}: {}", o, e), 2));
    }
    if a.has("--json") {
        println!("{}", serde_json::to_string_pretty(&d.to_json()).unwrap());
    } else {
        print!("{}", d.to_text());
    }
}

fn cmd_patch(a: &Args) {
    let file = a.pos.get(1).cloned().unwrap_or_else(|| die("patch needs FILE and OPS.json", 2));
    let ops_file = a.pos.get(2).cloned().unwrap_or_else(|| die("patch needs FILE and OPS.json", 2));
    let src = std::fs::read_to_string(&file).unwrap_or_else(|e| die(&format!("{}: {}", file, e), 2));
    let ops_text = if ops_file == "-" {
        let mut s = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut s).unwrap();
        s
    } else {
        std::fs::read_to_string(&ops_file).unwrap_or_else(|e| die(&format!("{}: {}", ops_file, e), 2))
    };
    let v: serde_json::Value = serde_json::from_str(&ops_text).unwrap_or_else(|e| die(&format!("ops JSON: {}", e), 2));
    let ops = match v {
        serde_json::Value::Array(a) => a,
        o @ serde_json::Value::Object(_) => vec![o],
        _ => die("ops must be a JSON object or array", 2),
    };
    let (out, log) = patch::apply(&src, &ops).unwrap_or_else(|e| die(&e, 2));
    if a.has("--dry-run") {
        print!("{}", out);
        return;
    }
    std::fs::write(&file, &out).unwrap_or_else(|e| die(&format!("{}: {}", file, e), 2));
    for l in log {
        println!("{}", l);
    }
}

fn cmd_layout(a: &Args) {
    let file = a.pos.get(1).cloned().unwrap_or_else(|| die("layout needs a FILE", 2));
    let eng = Engine::new();
    let loaded = load(&eng, &file).unwrap_or_else(|e| die(&e, 2));
    let all = eng.scenes(&loaded);
    let list = scenes_for(&all, a);
    let v: Vec<_> = list.iter().map(|s| layout_json(s)).collect();
    if v.len() == 1 {
        println!("{}", serde_json::to_string_pretty(&v[0]).unwrap());
    } else {
        println!("{}", serde_json::to_string_pretty(&v).unwrap());
    }
}

fn cmd_html(a: &Args) {
    let file = a.pos.get(1).cloned().unwrap_or_else(|| die("html needs a FILE", 2));
    let eng = Engine::new();
    let loaded = load(&eng, &file).unwrap_or_else(|e| die(&e, 2));
    let all = eng.scenes(&loaded);
    let list = scenes_for(&all, a);
    let font = a.get(&["--font-url"]).unwrap_or("InterVariable.ttf").to_string();
    let multi = list.len() > 1;
    for s in list {
        let h = html::export(s, &font, true);
        match a.get(&["-o", "--out"]) {
            Some(_) => {
                let p = out_path(&file, a, s, multi, "html");
                std::fs::write(&p, h).unwrap_or_else(|e| die(&format!("{}: {}", p.display(), e), 2));
            }
            None => print!("{}", h),
        }
    }
}

fn cmd_export(a: &Args) {
    let file = a.pos.get(1).cloned().unwrap_or_else(|| die("export needs a FILE", 2));
    let to = a.get(&["--to", "-t"]).unwrap_or("html");
    let target = underpaint_core::export::Target::parse(to).unwrap_or_else(|| die(&format!("unknown export target `{}`; use html, react, css or tailwind", to), 2));
    let eng = Engine::new();
    let loaded = load(&eng, &file).unwrap_or_else(|e| die(&e, 2));
    let all = eng.scenes(&loaded);
    let scenes = scenes_for(&all, a);
    let input = underpaint_core::export::Input { engine: &eng, loaded: &loaded, scenes };
    let opts = underpaint_core::export::Options { annotate: a.has("--annotate"), inline_assets: a.has("--inline") };
    let files = underpaint_core::export::export(&input, target, &opts).unwrap_or_else(|e| die(&e, 2));
    if a.has("--json") {
        println!("{}", underpaint_core::export::files_json(&files));
        return;
    }
    let dir = match a.get(&["-o", "--out"]) {
        Some(o) => PathBuf::from(o),
        None => {
            let p = Path::new(&file);
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("screen");
            p.with_file_name(format!("{}-{}", stem, target.as_str()))
        }
    };
    let written = underpaint_core::export::write_files(&dir, &files).unwrap_or_else(|e| die(&e, 2));
    println!("{} files -> {}", written.len(), dir.display());
}

fn cmd_fmt(a: &Args) {
    let file = a.pos.get(1).cloned().unwrap_or_else(|| die("fmt needs a FILE", 2));
    let src = std::fs::read_to_string(&file).unwrap_or_else(|e| die(&format!("{}: {}", file, e), 2));
    let doc = underpaint_core::ast::parse(&src).unwrap_or_else(|e| die(&format!("{}:{}: {}", file, e.line, e.msg), 2));
    print!("{}", underpaint_core::ast::print_doc(&doc));
}

fn cmd_icons(a: &Args) {
    let q = a.pos.get(1).map(|s| s.to_ascii_lowercase());
    let names: Vec<String> = icons::names().into_iter().filter(|n| q.as_ref().map(|q| n.contains(q.as_str())).unwrap_or(true)).collect();
    println!("{}", names.join("\n"));
    if q.is_none() {
        let al: Vec<String> = icons::aliases().into_iter().map(|(a, b)| format!("{}={}", a, b)).collect();
        eprintln!("{} icons from Lucide (ISC licence). Aliases: {}", names.len(), al.join(" "));
    }
}

fn cmd_measure(a: &Args) {
    let t = a.pos.get(1).cloned().unwrap_or_else(|| die("measure needs a quoted TEXT", 2));
    let eng = Engine::new();
    let size: f32 = a.get(&["--size"]).and_then(|s| s.parse().ok()).unwrap_or(16.0);
    let weight: f32 = a.get(&["--weight"]).and_then(|s| underpaint_core::value::parse_weight(s).ok()).unwrap_or(400.0);
    let lh: f32 = a.get(&["--lh"]).and_then(|s| s.parse().ok()).unwrap_or_else(|| underpaint_core::model::default_line_height(size));
    let width: Option<f32> = a.get(&["--width"]).and_then(|s| s.parse().ok());
    let spec = TextSpec { text: t, size, weight, tracking: 0.0, line_height: lh, upper: false };
    let tl = eng.text.layout(&spec, width, None);
    println!(
        "{}",
        serde_json::json!({"width": (tl.width * 100.0).round() / 100.0, "natural_width": (tl.natural_width * 100.0).round() / 100.0, "lines": tl.lines.len(), "height": tl.lines.len() as f32 * lh, "line_height": lh})
    );
}

fn cmd_bench(a: &Args) {
    let file = a.pos.get(1).cloned().unwrap_or_else(|| die("bench needs a FILE", 2));
    let n: usize = a.get(&["-n"]).and_then(|s| s.parse().ok()).unwrap_or(50);
    let src = std::fs::read_to_string(&file).unwrap_or_else(|e| die(&e.to_string(), 2));
    let base = Path::new(&file).parent().map(|p| p.to_path_buf());
    let t0 = Instant::now();
    let eng = Engine::new();
    let init = t0.elapsed().as_secs_f64() * 1000.0;
    let mut times = Vec::new();
    let mut parse_layout = Vec::new();
    let mut render_t = Vec::new();
    let mut encode_t = Vec::new();
    let mut check_t = Vec::new();
    for _ in 0..n {
        let t = Instant::now();
        let loaded = eng.parse(&src, base.as_deref()).unwrap_or_else(|e| die(&e.to_string(), 2));
        let scenes = eng.scenes(&loaded);
        let t1 = t.elapsed();
        let s = &scenes[0];
        let pm = eng.render(s, 1.0, None);
        let tr = t.elapsed();
        let png = underpaint_core::image::encode_png(&pm);
        let t2 = t.elapsed();
        let r = eng.check(s);
        let t3 = t.elapsed();
        std::hint::black_box((png.len(), r.defects.len()));
        parse_layout.push(t1.as_secs_f64() * 1000.0);
        render_t.push((tr - t1).as_secs_f64() * 1000.0);
        encode_t.push((t2 - tr).as_secs_f64() * 1000.0);
        check_t.push((t3 - t2).as_secs_f64() * 1000.0);
        times.push(t3.as_secs_f64() * 1000.0);
    }
    let med = |v: &mut Vec<f64>| {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v[v.len() / 2]
    };
    println!(
        "{}",
        serde_json::json!({
            "file": file, "runs": n, "engine_init_ms": init,
            "median_total_ms": med(&mut times), "median_parse_layout_ms": med(&mut parse_layout),
            "median_render_ms": med(&mut render_t), "median_png_encode_ms": med(&mut encode_t), "median_check_ms": med(&mut check_t)
        })
    );
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let a = Args::parse(&argv);
    let cmd = a.pos.first().cloned().unwrap_or_default();
    if a.has("--version") || a.has("-V") || cmd == "version" {
        println!("underpaint {}", underpaint_core::VERSION);
        return;
    }
    match cmd.as_str() {
        "render" => cmd_render(&a),
        "check" | "lint" => cmd_check(&a),
        "diff" => cmd_diff(&a),
        "patch" => cmd_patch(&a),
        "layout" => cmd_layout(&a),
        "html" => cmd_html(&a),
        "export" => cmd_export(&a),
        "fmt" => cmd_fmt(&a),
        "icons" => cmd_icons(&a),
        "measure" => cmd_measure(&a),
        "guide" => print!("{}", GUIDE),
        "mcp" => mcp::serve(),
        "bench" => cmd_bench(&a),
        "" | "help" | "-h" | "--help" => println!("{}", HELP),
        other => {
            if other.ends_with(".up") || other.ends_with(".json") {
                let mut v = vec!["check".to_string()];
                v.extend(argv.iter().cloned());
                cmd_check(&Args::parse(&v));
            } else {
                die(&format!("unknown command `{}`\n\n{}", other, HELP), 2)
            }
        }
    }
}

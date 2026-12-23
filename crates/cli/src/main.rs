mod doc;
mod embed;
mod export;
mod mcp;
mod seen;
mod server;
#[cfg(all(feature = "window", any(target_os = "macos", target_os = "windows", underpaint_gtk)))]
mod window;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::exit;
use std::time::Instant;
use underpaint_core::{diff, icons, layout_json, pick_scene, svg, text::TextSpec, Engine, Loaded, Scene};

const HELP: &str = "underpaint: Figma for AI agents. An agent writes screens in the .up format, underpaint draws them,
lists every defect with a fix, and a human opens the same file in the editor.

usage:
  underpaint render FILE [-o OUT.png|OUT.svg] [--screen A,B] [--page [NAME]] [--scale N] [--overlay] [--width W] [--modes all|light,dark]
  underpaint check  FILE [--json] [--screen A,B] [--only a,b] [--png OUT.png] [--width W] [--strict] [--modes all]
  underpaint export FILE --to html|react|css|tailwind [--screen A,B] [-o DIR] [--annotate] [--inline]
  underpaint open   FILE|DIR [--browser] [--serve] [--port N]
  underpaint patch  FILE OPS.json [--dry-run]
  underpaint fmt    FILE [--write]
  underpaint diff   A B [-o OUT.png] [--json] [--screen NAME]
  underpaint import figma FILE.json [-o OUT.up]
  underpaint layout FILE [--screen NAME] [--width W]
  underpaint guide  [TOPIC]
  underpaint icons  [QUERY]
  underpaint kit | images [QUERY] | fonts
  underpaint measure \"TEXT\" [--size 16] [--weight 400] [--width W]
  underpaint mcp    [--log FILE]
  underpaint bench  FILE [-n 100]

FILE is a .up document (or its JSON form); `-` reads standard input. `underpaint guide` teaches the format.
--modes draws or checks every screen once per token mode; render -o DIR then writes SCREEN.png and SCREEN-MODE.png.
--page renders every screen of a page side by side on the canvas, like a Figma board.
check exits with 1 when there are errors (with --strict, also on warnings) and 2 when the file does not parse.";

pub struct Args {
    pub pos: Vec<String>,
    pub flags: HashMap<String, String>,
}

impl Args {
    pub fn parse(v: &[String]) -> Args {
        let takes = [
            "-o", "--out", "--screen", "--scale", "--only", "--png", "--font-url", "--size", "--weight", "--width", "-n", "--lh", "--to", "--port", "--idle-exit", "--log",
            "--target", "--modes",
        ];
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
                } else if a == "--page" && i + 1 < v.len() && !v[i + 1].starts_with('-') && !looks_like_file(&v[i + 1]) {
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
    pub fn get(&self, names: &[&str]) -> Option<&str> {
        names.iter().find_map(|n| self.flags.get(*n).map(|s| s.as_str()))
    }
    pub fn has(&self, n: &str) -> bool {
        self.flags.contains_key(n)
    }
    fn num(&self, n: &str) -> Option<f32> {
        self.get(&[n]).map(|s| s.parse::<f32>().unwrap_or_else(|_| die(&format!("{} needs a number, got `{}`", n, s), 2)))
    }
}

fn looks_like_file(s: &str) -> bool {
    s.ends_with(".up") || s.ends_with(".json") || s.contains('/') || s.contains('\\')
}

pub fn die(msg: &str, code: i32) -> ! {
    eprintln!("underpaint: {}", msg);
    exit(code)
}

pub fn load(eng: &Engine, file: &str) -> Result<Loaded, String> {
    doc::load(eng, file).map(|(_, l)| l).map_err(|(src, errs)| errs.iter().map(|e| e.show(file, Some(&src))).collect::<Vec<_>>().join("\n"))
}

fn load_or_die(eng: &Engine, file: &str) -> Loaded {
    match doc::load(eng, file) {
        Ok((_, l)) => l,
        Err((src, errs)) => {
            for e in &errs {
                eprintln!("underpaint: {}", e.show(file, Some(&src)));
            }
            if errs.len() > 1 {
                eprintln!("underpaint: {} errors; the file was not drawn", errs.len());
            }
            exit(2)
        }
    }
}

fn need_file(a: &Args, cmd: &str) -> String {
    a.pos.get(1).cloned().unwrap_or_else(|| die(&format!("{} needs a FILE", cmd), 2))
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
    let p = if file == "-" { Path::new("screen.up") } else { Path::new(file) };
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("screen");
    let name = if multi { format!("{}-{}.{}", stem, scene.name, ext) } else { format!("{}.{}", stem, ext) };
    p.with_file_name(name)
}

fn write_or_die(p: &Path, data: &[u8]) {
    if let Some(dir) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(p, data).unwrap_or_else(|e| die(&format!("{}: {}", p.display(), e), 2));
}

fn modes_arg(a: &Args, loaded: &Loaded) -> Option<Vec<Option<String>>> {
    let v = a.get(&["--modes"])?;
    let want: Vec<String> = v.split(',').map(|m| m.trim().to_string()).filter(|m| !m.is_empty()).collect();
    let want = if want.is_empty() { vec!["all".to_string()] } else { want };
    Some(doc::pick_modes(loaded, &want).unwrap_or_else(|e| die(&e, 2)))
}

fn cmd_render(a: &Args) {
    let file = need_file(a, "render");
    let eng = Engine::new();
    let loaded = load_or_die(&eng, &file);
    let all = doc::scenes(&eng, &loaded, a.num("--width"));
    let scale = a.num("--scale").unwrap_or(2.0);
    if let Some(modes) = modes_arg(a, &loaded) {
        let names: Vec<String> = doc::pick_view(&loaded, &all, a.get(&["--page"]), a.get(&["--screen"])).unwrap_or_else(|e| die(&e, 2)).0.iter().map(|s| s.name.clone()).collect();
        let shots = doc::mode_shots(&eng, &loaded, &modes, &names, a.num("--width"), None);
        let fallback = Path::new(if file == "-" { "screen.up" } else { file.as_str() }).with_extension("");
        let out = a.get(&["-o", "--out"]).map(str::to_string).unwrap_or_else(|| fallback.to_string_lossy().to_string());
        println!("{}", doc::write_modes(&eng, &shots, &out, scale).unwrap_or_else(|e| die(&e, 2)));
        if a.has("--overlay") {
            for m in &shots {
                println!("mode {}: {} errors, {} warnings", m.label(), m.reports.iter().map(|r| r.errors()).sum::<usize>(), m.reports.iter().map(|r| r.warnings()).sum::<usize>());
            }
        }
        return;
    }
    if a.has("--page") || a.has("--board") {
        let pages = doc::pages(&loaded, &all);
        let page = doc::pick_page(&pages, a.get(&["--page"])).unwrap_or_else(|e| die(&e, 2));
        let chosen = doc::pick_screens(&all, a.get(&["--screen"])).unwrap_or_else(|e| die(&e, 2));
        let list: Vec<&Scene> = page.screens.iter().map(|&i| &all[i]).filter(|s| chosen.iter().any(|c| std::ptr::eq(*c, *s))).collect();
        if list.is_empty() {
            die(&format!("page {} has no screen to draw", page.name), 2);
        }
        let reports: Option<Vec<_>> = if a.has("--overlay") { Some(list.iter().map(|s| eng.check_loaded(&loaded, s, None)).collect()) } else { None };
        let out = match a.get(&["-o", "--out"]) {
            Some(o) => PathBuf::from(o),
            None => {
                let p = Path::new(if file == "-" { "screen.up" } else { file.as_str() });
                let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("board");
                p.with_file_name(format!("{}-board.png", stem))
            }
        };
        if out.extension().map(|e| e == "svg").unwrap_or(false) {
            die("a page board is drawn as PNG; use -o board.png", 2);
        }
        let t = Instant::now();
        let pm = doc::board(&eng, &list, reports.as_deref(), scale);
        write_or_die(&out, &underpaint_core::image::encode_png(&pm));
        let extra = match &reports {
            Some(r) => format!(", {} errors, {} warnings", r.iter().map(|r| r.errors()).sum::<usize>(), r.iter().map(|r| r.warnings()).sum::<usize>()),
            None => String::new(),
        };
        println!(
            "{} ({} screen{}) -> {} ({}x{} px, {:.1} ms{})",
            page.name,
            list.len(),
            if list.len() == 1 { "" } else { "s" },
            out.display(),
            pm.width(),
            pm.height(),
            t.elapsed().as_secs_f64() * 1000.0,
            extra
        );
        return;
    }
    let list = doc::pick_screens(&all, a.get(&["--screen"])).unwrap_or_else(|e| die(&e, 2));
    let multi = list.len() > 1;
    for s in list {
        let report = if a.has("--overlay") { Some(eng.check_loaded(&loaded, s, None)) } else { None };
        let svg_out = a.get(&["-o", "--out"]).map(|o| o.ends_with(".svg")).unwrap_or(false);
        let out = out_path(&file, a, s, multi, if svg_out { "svg" } else { "png" });
        let t = Instant::now();
        if svg_out {
            write_or_die(&out, svg::export(s, &eng.text, report.as_ref()).as_bytes());
        } else {
            write_or_die(&out, &eng.render_png(s, scale, report.as_ref()));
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
    let file = need_file(a, "check");
    let eng = Engine::new();
    let json_mode = a.has("--json");
    let loaded = match doc::load(&eng, &file) {
        Ok((_, l)) => l,
        Err((src, errs)) => {
            if json_mode {
                let list: Vec<_> = errs.iter().map(|e| serde_json::json!({"line": e.line, "message": e.msg})).collect();
                println!("{}", serde_json::to_string_pretty(&serde_json::json!({"ok": false, "parse_errors": list})).unwrap());
                exit(2);
            }
            for e in &errs {
                eprintln!("underpaint: {}", e.show(&file, Some(&src)));
            }
            exit(2)
        }
    };
    let all = doc::scenes(&eng, &loaded, a.num("--width"));
    let list = doc::pick_screens(&all, a.get(&["--screen"])).unwrap_or_else(|e| die(&e, 2));
    let only: Option<Vec<String>> = a.get(&["--only"]).map(|s| s.split(',').map(|x| x.trim().to_string()).collect());
    let mut errors = 0;
    let mut warnings = 0;
    if let Some(modes) = modes_arg(a, &loaded) {
        let names: Vec<String> = list.iter().map(|s| s.name.clone()).collect();
        let shots = doc::mode_shots(&eng, &loaded, &modes, &names, a.num("--width"), only.as_deref());
        for r in shots.iter().flat_map(|m| &m.reports) {
            errors += r.errors();
            warnings += r.warnings();
        }
        if json_mode {
            let v: serde_json::Map<String, serde_json::Value> = shots.iter().map(|m| (m.label().to_string(), m.reports.iter().map(|r| r.to_json()).collect::<Vec<_>>().into())).collect();
            println!("{}", serde_json::to_string_pretty(&v).unwrap());
        } else {
            for m in &shots {
                println!("mode {}:", m.label());
                for r in &m.reports {
                    print!("{}", r.to_text());
                }
            }
        }
        if errors > 0 || (a.has("--strict") && warnings > 0) {
            exit(1);
        }
        return;
    }
    let mut reports = Vec::new();
    let multi = list.len() > 1;
    for s in &list {
        let r = eng.check_loaded(&loaded, s, only.as_deref());
        errors += r.errors();
        warnings += r.warnings();
        if let Some(png) = a.get(&["--png"]) {
            let p = if multi { out_path(png, &Args { pos: vec![], flags: HashMap::new() }, s, true, "png") } else { PathBuf::from(png) };
            write_or_die(&p, &eng.render_png(s, 2.0, Some(&r)));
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

fn cmd_export(a: &Args) {
    let file = need_file(a, "export");
    let target = a.get(&["--to", "--target"]).unwrap_or("html").to_ascii_lowercase();
    let eng = Engine::new();
    let loaded = load_or_die(&eng, &file);
    let all = doc::scenes(&eng, &loaded, a.num("--width"));
    let list = doc::pick_screens(&all, a.get(&["--screen"])).unwrap_or_else(|e| die(&e, 2));
    let dir = PathBuf::from(a.get(&["-o", "--out"]).unwrap_or("export"));
    let opts = underpaint_core::export::Options { annotate: a.has("--annotate"), inline_assets: a.has("--inline") };
    match export::export_with(&eng, &loaded, &list, &target, &dir, &opts) {
        Ok(files) => {
            for f in files {
                println!("{}", f.display());
            }
        }
        Err(e) => die(&e, 2),
    }
}

fn cmd_diff(a: &Args) {
    let fa = a.pos.get(1).cloned().unwrap_or_else(|| die("diff needs two files", 2));
    let fb = a.pos.get(2).cloned().unwrap_or_else(|| die("diff needs two files", 2));
    let eng = Engine::new();
    let la = load_or_die(&eng, &fa);
    let lb = load_or_die(&eng, &fb);
    let sa = eng.scenes(&la);
    let sb = eng.scenes(&lb);
    let name = a.get(&["--screen"]);
    let s1 = pick_scene(&sa, name).unwrap_or_else(|e| die(&e, 2));
    let s2 = pick_scene(&sb, name.or(Some(s1.name.as_str())).filter(|n| sb.iter().any(|s| s.name == *n))).unwrap_or_else(|e| die(&e, 2));
    let r1 = eng.check_loaded(&la, s1, None);
    let r2 = eng.check_loaded(&lb, s2, None);
    let mut d = diff::diff_scenes(s1, s2, &r1, &r2);
    let scale = 2.0;
    let p1 = eng.render(s1, scale, None);
    let p2 = eng.render(s2, scale, None);
    let img = diff::pixel_diff(&p1, &p2, &mut d, scale);
    if let Some(o) = a.get(&["-o", "--out"]) {
        write_or_die(Path::new(o), &underpaint_core::image::encode_png(&img));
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
    let ops_text = doc::read_text(&ops_file).unwrap_or_else(|e| die(&e, 2));
    let v: serde_json::Value = serde_json::from_str(&ops_text).unwrap_or_else(|e| die(&format!("ops JSON: {}", e), 2));
    let ops = match v {
        serde_json::Value::Array(a) => a,
        o @ serde_json::Value::Object(_) => vec![o],
        _ => die("ops must be a JSON object or array", 2),
    };
    let eng = Engine::new();
    let (out, log) = doc::apply_ops_checked(&eng, &src, &ops, &doc::base_of(&file), &file).unwrap_or_else(|e| die(&format!("nothing was changed: {}", e), 2));
    if a.has("--dry-run") {
        print!("{}", out);
        return;
    }
    doc::write_atomic(Path::new(&file), out.as_bytes()).unwrap_or_else(|e| die(&format!("{}: {}", file, e), 2));
    for l in log {
        println!("{}", l);
    }
}

fn cmd_layout(a: &Args) {
    let file = need_file(a, "layout");
    let eng = Engine::new();
    let loaded = load_or_die(&eng, &file);
    let all = doc::scenes(&eng, &loaded, a.num("--width"));
    let list = doc::pick_screens(&all, a.get(&["--screen"])).unwrap_or_else(|e| die(&e, 2));
    let v: Vec<_> = list.iter().map(|s| layout_json(s)).collect();
    if v.len() == 1 {
        println!("{}", serde_json::to_string_pretty(&v[0]).unwrap());
    } else {
        println!("{}", serde_json::to_string_pretty(&v).unwrap());
    }
}

fn cmd_html(a: &Args) {
    let file = need_file(a, "html");
    let eng = Engine::new();
    let loaded = load_or_die(&eng, &file);
    let all = doc::scenes(&eng, &loaded, a.num("--width"));
    let list = doc::pick_screens(&all, a.get(&["--screen"])).unwrap_or_else(|e| die(&e, 2));
    let font = a.get(&["--font-url"]).unwrap_or("InterVariable.ttf").to_string();
    let multi = list.len() > 1;
    for s in list {
        let h = underpaint_core::html::export(s, &font, true);
        match a.get(&["-o", "--out"]) {
            Some(_) => write_or_die(&out_path(&file, a, s, multi, "html"), h.as_bytes()),
            None => print!("{}", h),
        }
    }
}

fn cmd_fmt(a: &Args) {
    let file = need_file(a, "fmt");
    let src = doc::read_text(&file).unwrap_or_else(|e| die(&e, 2));
    let d = underpaint_core::ast::parse(&src).unwrap_or_else(|e| {
        let err = doc::SrcError { line: e.line, msg: e.msg };
        die(&err.show(&file, Some(&src)), 2)
    });
    let out = underpaint_core::ast::print_doc(&d);
    if a.has("--write") || a.has("-w") {
        if file == "-" {
            die("fmt --write needs a FILE, not standard input", 2);
        }
        if out != src {
            doc::write_atomic(Path::new(&file), out.as_bytes()).unwrap_or_else(|e| die(&format!("{}: {}", file, e), 2));
            println!("{} formatted", file);
        }
    } else {
        print!("{}", out);
    }
}

fn cmd_icons(a: &Args) {
    let q = a.pos[1..].join(" ");
    println!("{}", icons::listing(&q, 16));
}

pub fn guide_text(topic: Option<&str>) -> Result<String, String> {
    match topic.map(|t| t.trim().to_ascii_lowercase()).filter(|t| !t.is_empty()) {
        None => Ok(embed::AGENTS.to_string()),
        Some(t) if t == "agents" || t == "start" => Ok(embed::AGENTS.to_string()),
        Some(t) if t == "reference" || t == "spec" => Ok(embed::FORMAT.to_string()),
        Some(t) => match embed::GUIDES.iter().find(|(n, _)| *n == t) {
            Some((_, text)) => Ok(text.to_string()),
            None => Err(format!("no guide topic `{}`; topics: {}", t, guide_topics().join(", "))),
        },
    }
}

pub fn guide_topics() -> Vec<String> {
    let mut t: Vec<String> = embed::GUIDES.iter().map(|(n, _)| n.to_string()).collect();
    t.push("reference".into());
    t
}

fn cmd_guide(a: &Args) {
    if a.has("--list") {
        let t = guide_topics();
        println!("{}", t.join("\n"));
        return;
    }
    match guide_text(a.pos.get(1).map(|s| s.as_str())) {
        Ok(t) => print!("{}", t),
        Err(e) => die(&e, 2),
    }
}

fn cmd_fonts() {
    println!("Inter\tvariable: wght 100..900, opsz 14..32\tSIL Open Font License\tdefault");
}

fn cmd_measure(a: &Args) {
    let t = a.pos.get(1).cloned().unwrap_or_else(|| die("measure needs a quoted TEXT", 2));
    let eng = Engine::new();
    let size: f32 = a.num("--size").unwrap_or(16.0);
    let weight: f32 = a.get(&["--weight"]).and_then(|s| underpaint_core::value::parse_weight(s).ok()).unwrap_or(400.0);
    let lh: f32 = a.num("--lh").unwrap_or_else(|| underpaint_core::model::default_line_height(size));
    let width: Option<f32> = a.num("--width");
    let spec = TextSpec { text: t, size, weight, tracking: 0.0, line_height: lh, upper: false };
    let tl = eng.text.layout(&spec, width, None);
    println!(
        "{}",
        serde_json::json!({"width": (tl.width * 100.0).round() / 100.0, "natural_width": (tl.natural_width * 100.0).round() / 100.0, "lines": tl.lines.len(), "height": tl.lines.len() as f32 * lh, "line_height": lh})
    );
}

fn cmd_bench(a: &Args) {
    let file = need_file(a, "bench");
    let n: usize = a.get(&["-n"]).and_then(|s| s.parse().ok()).unwrap_or(50).max(1);
    let src = std::fs::read_to_string(&file).unwrap_or_else(|e| die(&e.to_string(), 2));
    let base = doc::base_of(&file);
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
        let loaded = eng.parse(&src, Some(&base)).unwrap_or_else(|e| die(&e.to_string(), 2));
        let scenes = eng.scenes(&loaded);
        let t1 = t.elapsed();
        let Some(s) = scenes.first() else { die("the file has no screen", 2) };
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

fn cmd_import(a: &Args) {
    let kind = a.pos.get(1).map(|s| s.as_str()).unwrap_or("");
    if kind != "figma" {
        die("usage: underpaint import figma FILE.json [-o OUT.up]", 2);
    }
    let file = a.pos.get(2).cloned().unwrap_or_else(|| die("import figma needs a FILE.json (the Figma REST file JSON)", 2));
    let text = doc::read_text(&file).unwrap_or_else(|e| die(&e, 2));
    let out = underpaint_core::import::figma::to_up(&text).unwrap_or_else(|e| die(&format!("{}: {}", file, e), 2));
    match a.get(&["-o", "--out"]) {
        Some(o) => {
            write_or_die(Path::new(o), out.text.as_bytes());
            println!(
                "{} -> {}: {} pages, {} frames, {} components, {} layers",
                file, o, out.pages, out.frames, out.components, out.nodes
            );
            for w in out.warnings.iter().take(20) {
                eprintln!("note: {}", w);
            }
            if !out.images.is_empty() {
                eprintln!(
                    "note: {} image fills point at images/<ref>.png next to {}; Figma serves them from GET /v1/files/KEY/images",
                    out.images.len(),
                    o
                );
            }
        }
        None => print!("{}", out.text),
    }
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let a = Args::parse(&argv);
    let cmd = a.pos.first().cloned().unwrap_or_default();
    if a.has("--version") || a.has("-V") || cmd == "version" {
        println!("underpaint {}", underpaint_core::VERSION);
        return;
    }
    if a.has("-h") || a.has("--help") {
        println!("{}", HELP);
        return;
    }
    match cmd.as_str() {
        "render" => cmd_render(&a),
        "check" | "lint" => cmd_check(&a),
        "export" => cmd_export(&a),
        "open" => server::cmd_open(&a),
        "diff" => cmd_diff(&a),
        "patch" => cmd_patch(&a),
        "layout" => cmd_layout(&a),
        "html" => cmd_html(&a),
        "fmt" => cmd_fmt(&a),
        "import" => cmd_import(&a),
        "icons" => cmd_icons(&a),
        "kit" => print!("{}", underpaint_core::kit::listing()),
        "images" => println!("{}", underpaint_core::library::listing(&a.pos[1..].join(" "))),
        "fonts" => cmd_fonts(),
        "measure" => cmd_measure(&a),
        "guide" => cmd_guide(&a),
        "mcp" => mcp::serve(a.get(&["--log"]).map(PathBuf::from)),
        "bench" => cmd_bench(&a),
        "" | "help" => println!("{}", HELP),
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

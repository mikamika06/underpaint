use std::path::{Path, PathBuf};
use underpaint_core::render::{blur, draw_text_layout};
use underpaint_core::text::TextSpec;
use underpaint_core::tiny_skia::{self, Color, Paint, Pixmap, PixmapPaint, Transform};
use underpaint_core::{layout, model, Engine, Loaded, Rect, Report, Scene};

pub const PAGE_BG: [u8; 3] = [0xE9, 0xE9, 0xEC];
pub const BOARD_GAP: f32 = 80.0;
pub const BOARD_MARGIN: f32 = 72.0;
pub const MODEL_LONG_EDGE: f32 = 1568.0;
pub const MODEL_PIXELS: f32 = 1_150_000.0;

#[derive(Clone, Debug)]
pub struct SrcError {
    pub line: usize,
    pub msg: String,
}

impl SrcError {
    pub fn show(&self, file: &str, src: Option<&str>) -> String {
        let mut s = if self.line > 0 { format!("{}:{}: {}", file, self.line, self.msg) } else { format!("{}: {}", file, self.msg) };
        if let (Some(src), true) = (src, self.line > 0) {
            if let Some(l) = src.lines().nth(self.line - 1) {
                s.push_str(&format!("\n  {:>4} | {}", self.line, l.trim_end()));
            }
        }
        s
    }
}

pub struct Page {
    pub name: String,
    pub screens: Vec<usize>,
}

pub fn base_of(file: &str) -> PathBuf {
    if file == "-" {
        return std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    }
    match Path::new(file).parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

pub fn read_text(file: &str) -> Result<String, String> {
    if file == "-" {
        let mut s = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut s).map_err(|e| e.to_string())?;
        return Ok(s);
    }
    std::fs::read_to_string(file).map_err(|e| format!("{}: {}", file, e))
}

fn indent(l: &str) -> usize {
    l.len() - l.trim_start().len()
}

pub fn parse_all(eng: &Engine, src: &str, base: &Path) -> Result<Loaded, Vec<SrcError>> {
    let first = match eng.parse(src, Some(base)) {
        Ok(l) => return Ok(l),
        Err(e) => e,
    };
    let mut errors = vec![SrcError { line: first.line, msg: first.msg.clone() }];
    let mut lines: Vec<String> = src.lines().map(|l| l.to_string()).collect();
    let mut last = first;
    while errors.len() < 20 && last.line > 0 && last.line <= lines.len() && !last.msg.starts_with("in ") && !last.msg.starts_with("use ") {
        let at = last.line - 1;
        let ind = indent(&lines[at]);
        lines[at] = String::new();
        let mut k = at + 1;
        while k < lines.len() && (lines[k].trim().is_empty() || indent(&lines[k]) > ind) {
            lines[k] = String::new();
            k += 1;
        }
        match underpaint_core::ast::parse(&lines.join("\n")) {
            Ok(_) => break,
            Err(e) => {
                if e.line == last.line {
                    break;
                }
                errors.push(SrcError { line: e.line, msg: e.msg.clone() });
                last = e;
            }
        }
    }
    errors.sort_by_key(|e| e.line);
    Err(errors)
}

pub fn load(eng: &Engine, file: &str) -> Result<(String, Loaded), (String, Vec<SrcError>)> {
    let src = read_text(file).map_err(|e| (String::new(), vec![SrcError { line: 0, msg: e }]))?;
    match parse_all(eng, &src, &base_of(file)) {
        Ok(l) => Ok((src, l)),
        Err(e) => Err((src, e)),
    }
}

pub fn scenes(eng: &Engine, loaded: &Loaded, width: Option<f32>) -> Vec<Scene> {
    let Some(w) = width.filter(|w| w.is_finite() && *w >= 1.0) else {
        return eng.scenes(loaded);
    };
    let base = loaded.base.clone();
    let loader = move |src: &str| -> Result<Vec<u8>, String> {
        let p = match &base {
            Some(b) => b.join(src),
            None => PathBuf::from(src),
        };
        std::fs::read(&p).map_err(|e| format!("{}: {}", src, e))
    };
    let ctx = layout::LayoutCtx { text: &eng.text, loader: &loader };
    model::resolve(&loaded.doc)
        .into_iter()
        .map(|mut s| {
            s.w = w;
            s.root.w = underpaint_core::value::SizeSpec::Fixed(w);
            layout::build_scene(&s, &ctx)
        })
        .collect()
}

pub fn pages(loaded: &Loaded, scenes: &[Scene]) -> Vec<Page> {
    let mut out = Vec::new();
    let mut used = vec![false; scenes.len()];
    for p in &loaded.doc.pages {
        let mut screens = Vec::new();
        for f in &p.children {
            let Some(name) = f.name.as_deref() else { continue };
            if let Some(i) = scenes.iter().enumerate().position(|(i, s)| !used[i] && s.name == name) {
                used[i] = true;
                screens.push(i);
            }
        }
        out.push(Page { name: p.name.clone(), screens });
    }
    let rest: Vec<usize> = (0..scenes.len()).filter(|i| !used[*i]).collect();
    if !rest.is_empty() {
        match out.first_mut() {
            Some(first) => first.screens.extend(rest),
            None => out.push(Page { name: "Page 1".into(), screens: rest }),
        }
    }
    out.retain(|p| !p.screens.is_empty());
    out
}

pub fn pick_view<'a>(loaded: &Loaded, scenes: &'a [Scene], page: Option<&str>, screens: Option<&str>) -> Result<(Vec<&'a Scene>, String), String> {
    let pages = pages(loaded, scenes);
    let page = page.filter(|p| !p.is_empty());
    let screens = screens.filter(|s| !s.is_empty());
    if screens.is_some() && page.is_none() {
        return Ok((pick_screens(scenes, screens)?, String::new()));
    }
    let pg = pick_page(&pages, page)?;
    let mut list: Vec<&Scene> = pg.screens.iter().map(|&i| &scenes[i]).collect();
    if screens.is_some() {
        let chosen = pick_screens(scenes, screens)?;
        list.retain(|s| chosen.iter().any(|c| std::ptr::eq(*c, *s)));
    }
    if list.is_empty() {
        return Err(format!("page {} has none of those screens", pg.name));
    }
    let note = if pages.len() > 1 {
        format!(
            "Page {} ({} of {} pages: {}).",
            pg.name,
            pages.iter().position(|p| std::ptr::eq(p, pg)).unwrap_or(0) + 1,
            pages.len(),
            pages.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ")
        )
    } else {
        String::new()
    };
    Ok((list, note))
}

pub fn pick_page<'a>(pages: &'a [Page], name: Option<&str>) -> Result<&'a Page, String> {
    match name.filter(|n| !n.is_empty()) {
        None => pages.first().ok_or_else(|| "the file has no page".to_string()),
        Some(n) => pages
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(n))
            .ok_or_else(|| format!("no page named {}; pages: {}", n, pages.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", "))),
    }
}

pub fn pick_screens<'a>(scenes: &'a [Scene], names: Option<&str>) -> Result<Vec<&'a Scene>, String> {
    if scenes.is_empty() {
        return Err("the file has no screen; add one: screen Main w=390 h=844".into());
    }
    let Some(names) = names.filter(|n| !n.trim().is_empty()) else {
        return Ok(scenes.iter().collect());
    };
    names
        .split(',')
        .map(|n| n.trim())
        .map(|n| {
            scenes
                .iter()
                .find(|s| s.name == n)
                .or_else(|| scenes.iter().find(|s| s.name.eq_ignore_ascii_case(n)))
                .ok_or_else(|| format!("no screen named {}; screens: {}", n, scenes.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(", ")))
        })
        .collect()
}

pub fn model_scale(w: f32, h: f32, want: f32) -> f32 {
    let w = w.max(1.0);
    let h = h.max(1.0);
    let s = want.min(MODEL_LONG_EDGE / w.max(h)).min((MODEL_PIXELS / (w * h)).sqrt());
    ((s * 100.0).floor() / 100.0).max(0.05)
}

fn solid(c: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(c);
    p.anti_alias = true;
    p
}

pub struct BoardBox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub fn board_layout(list: &[&Scene], title: f32) -> (Vec<BoardBox>, f32, f32) {
    let mut boxes = Vec::new();
    let mut x = BOARD_MARGIN;
    let top = BOARD_MARGIN + title;
    let mut maxh: f32 = 0.0;
    for s in list {
        boxes.push(BoardBox { x, y: top, w: s.w, h: s.h });
        x += s.w + BOARD_GAP;
        maxh = maxh.max(s.h);
    }
    let w = (x - BOARD_GAP + BOARD_MARGIN).max(BOARD_MARGIN * 2.0);
    let h = top + maxh + BOARD_MARGIN;
    (boxes, w, h)
}

pub fn board_size(list: &[&Scene]) -> (f32, f32) {
    let (_, w, h) = board_layout(list, 28.0);
    (w, h)
}

pub fn board(eng: &Engine, list: &[&Scene], reports: Option<&[Report]>, scale: f32) -> Pixmap {
    let title_size = (13.0 / scale).max(13.0);
    let title_gap = title_size * 2.0;
    let (boxes, bw, bh) = board_layout(list, title_gap);
    let scale = underpaint_core::render::fit_scale(bw, bh, scale);
    let pw = (bw * scale).ceil().max(1.0) as u32;
    let ph = (bh * scale).ceil().max(1.0) as u32;
    let mut pm = Pixmap::new(pw, ph).unwrap_or_else(|| Pixmap::new(1, 1).unwrap());
    pm.fill(Color::from_rgba8(PAGE_BG[0], PAGE_BG[1], PAGE_BG[2], 255));
    let ts = Transform::from_scale(scale, scale);
    let k = 4.0;
    let sw = ((pw as f32) / k).ceil().max(1.0) as u32;
    let sh = ((ph as f32) / k).ceil().max(1.0) as u32;
    if let Some(mut shadow) = Pixmap::new(sw, sh) {
        let sts = Transform::from_scale(scale / k, scale / k);
        for b in &boxes {
            if let Some(r) = tiny_skia::Rect::from_xywh(b.x, b.y + 6.0, b.w, b.h) {
                shadow.fill_rect(r, &solid(Color::from_rgba8(15, 15, 30, 34)), sts, None);
            }
        }
        blur(&mut shadow, (14.0 * scale / k).max(0.5));
        let paint = PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..PixmapPaint::default() };
        pm.draw_pixmap(0, 0, shadow.as_ref(), &paint, Transform::from_scale(k, k), None);
    }
    for (i, (s, b)) in list.iter().zip(boxes.iter()).enumerate() {
        let spec = TextSpec { text: s.name.clone(), size: title_size, weight: 500.0, tracking: 0.0, line_height: title_size * 1.3, upper: false };
        let tl = eng.text.layout(&spec, None, None);
        let ty = b.y - title_size * 1.3 - title_size * 0.55;
        draw_text_layout(
            &mut pm,
            &eng.text,
            &tl,
            Rect::new(b.x, ty, tl.width, title_size * 1.3),
            model::TextAlign::Left,
            underpaint_core::value::Color::rgba8(0x6B, 0x6B, 0x73, 255),
            false,
            false,
            ts,
            None,
        );
        let overlay = reports.and_then(|r| r.get(i));
        let shot = eng.render(s, scale, overlay);
        pm.draw_pixmap((b.x * scale).round() as i32, (b.y * scale).round() as i32, shot.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        if let Some(path) = underpaint_core::render::rrect_path(Rect::new(b.x - 0.5, b.y - 0.5, b.w + 1.0, b.h + 1.0), [0.0; 4]) {
            let stroke = tiny_skia::Stroke { width: 1.0 / scale.max(0.01), ..Default::default() };
            pm.stroke_path(&path, &solid(Color::from_rgba8(0, 0, 0, 22)), &stroke, ts, None);
        }
    }
    pm
}

pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let dir = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp = dir.join(format!(".{}.{}.tmp", name, std::process::id()));
    std::fs::write(&tmp, data)?;
    match std::fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

pub fn fnv(data: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in data {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub fn report_line(r: &Report) -> String {
    let (e, w) = (r.errors(), r.warnings());
    format!(
        "{} {}x{}: {} error{}, {} warning{}",
        r.screen,
        r.w.round(),
        r.h.round(),
        e,
        if e == 1 { "" } else { "s" },
        w,
        if w == 1 { "" } else { "s" }
    )
}

pub fn apply_ops(src: &str, ops: &[serde_json::Value]) -> Result<(String, Vec<String>), String> {
    let mut text = src.to_string();
    let mut log = Vec::new();
    for (i, op) in ops.iter().enumerate() {
        let kind = op.get("op").and_then(|v| v.as_str()).unwrap_or("");
        let at = |m: String| format!("op {} ({}): {}", i + 1, if kind.is_empty() { "?" } else { kind }, m);
        if kind == "replace" {
            let find = op.get("find").and_then(|v| v.as_str()).unwrap_or("");
            let with = op.get("with").or_else(|| op.get("replace")).and_then(|v| v.as_str());
            if let (false, Some(with)) = (find.is_empty(), with) {
                let n = text.matches(find).count();
                if n == 1 {
                    text = text.replacen(find, with, 1);
                    log.push(format!("replaced {:?}", short(find)));
                    continue;
                }
                if n > 1 {
                    return Err(at(format!("\"find\" matched {} times; include more of the surrounding text so it matches once", n)));
                }
            }
        }
        let mut d = underpaint_core::ast::parse(&text).map_err(|e| at(format!("the file does not parse at line {}: {}; fix it with replace first", e.line, e.msg)))?;
        let paths_before: Vec<(u32, String)> = d.all_ids().into_iter().filter_map(|id| d.path_of(id).map(|p| (id, p))).collect();
        let applied = underpaint_core::ops::apply(&mut d, std::slice::from_ref(op)).map_err(|errs| at(errs.iter().map(|e| e.msg.clone()).collect::<Vec<_>>().join("; ")))?;
        let name = |id: u32| d.path_of(id).or_else(|| paths_before.iter().find(|(i, _)| *i == id).map(|(_, p)| p.clone())).unwrap_or_else(|| format!("#{}", id));
        let mut parts = Vec::new();
        if !applied.changed.is_empty() {
            parts.push(format!("changed {}", applied.changed.iter().map(|id| name(*id)).collect::<Vec<_>>().join(", ")));
        }
        if !applied.created.is_empty() {
            parts.push(format!("added {}", applied.created.iter().take(6).map(|id| name(*id)).collect::<Vec<_>>().join(", ")));
        }
        if !applied.removed.is_empty() {
            parts.push(format!("removed {} node(s)", applied.removed.len()));
        }
        log.push(format!("{}: {}", kind, if parts.is_empty() { "no change".into() } else { parts.join("; ") }));
        text = underpaint_core::ast::print_doc(&d);
    }
    Ok((text, log))
}

fn short(s: &str) -> String {
    let one: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > 60 {
        format!("{}...", one.chars().take(57).collect::<String>())
    } else {
        one
    }
}

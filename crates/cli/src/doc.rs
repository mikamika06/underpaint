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

pub fn parse_all(eng: &Engine, src: &str, base: &Path) -> Result<Loaded, Vec<SrcError>> {
    let (loaded, errs) = eng.parse_all(src, Some(base));
    if errs.is_empty() {
        return Ok(loaded);
    }
    Err(errs.into_iter().map(|e| SrcError { line: e.line, msg: e.msg }).collect())
}

pub fn load(eng: &Engine, file: &str) -> Result<(String, Loaded), (String, Vec<SrcError>)> {
    let src = read_text(file).map_err(|e| (String::new(), vec![SrcError { line: 0, msg: e }]))?;
    match parse_all(eng, &src, &base_of(file)) {
        Ok(l) => Ok((src, l)),
        Err(e) => Err((src, e)),
    }
}

pub fn scenes(eng: &Engine, loaded: &Loaded, width: Option<f32>) -> Vec<Scene> {
    scenes_in(eng, loaded, width, None)
}

pub fn scenes_in(eng: &Engine, loaded: &Loaded, width: Option<f32>, mode: Option<&str>) -> Vec<Scene> {
    let width = width.filter(|w| w.is_finite() && *w >= 1.0);
    if width.is_none() && mode.is_none() {
        return eng.scenes(loaded);
    }
    let base = loaded.base.clone();
    let loader = move |src: &str| -> Result<Vec<u8>, String> {
        let p = match &base {
            Some(b) => b.join(src),
            None => PathBuf::from(src),
        };
        std::fs::read(&p).map_err(|e| format!("{}: {}", src, e))
    };
    let ctx = layout::LayoutCtx { text: &eng.text, loader: &loader };
    let frames: Vec<_> = loaded.doc.screens().collect();
    model::resolve_frames(&loaded.doc, &frames, mode)
        .into_iter()
        .map(|mut s| {
            if let Some(w) = width {
                s.w = w;
                s.root.w = underpaint_core::value::SizeSpec::Fixed(w);
            }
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

pub fn board_layout(rows: &[Vec<&Scene>], title: f32) -> (Vec<BoardBox>, f32, f32) {
    let mut boxes = Vec::new();
    let mut top = BOARD_MARGIN + title;
    let mut right: f32 = BOARD_MARGIN * 2.0;
    let mut bottom = top + BOARD_MARGIN;
    for row in rows {
        let mut x = BOARD_MARGIN;
        let mut maxh: f32 = 0.0;
        for s in row {
            boxes.push(BoardBox { x, y: top, w: s.w, h: s.h });
            x += s.w + BOARD_GAP;
            maxh = maxh.max(s.h);
        }
        right = right.max(x - BOARD_GAP + BOARD_MARGIN);
        bottom = top + maxh + BOARD_MARGIN;
        top += maxh + BOARD_GAP + title;
    }
    (boxes, right, bottom)
}

pub fn board_size(rows: &[Vec<&Scene>]) -> (f32, f32) {
    let (_, w, h) = board_layout(rows, 28.0);
    (w, h)
}

pub struct Card<'a> {
    pub scene: &'a Scene,
    pub title: String,
    pub report: Option<&'a Report>,
}

pub fn board(eng: &Engine, list: &[&Scene], reports: Option<&[Report]>, scale: f32) -> Pixmap {
    let row = list.iter().enumerate().map(|(i, s)| Card { scene: s, title: s.name.clone(), report: reports.and_then(|r| r.get(i)) }).collect();
    board_rows(eng, &[row], scale)
}

pub fn board_rows(eng: &Engine, rows: &[Vec<Card>], scale: f32) -> Pixmap {
    let title_size = (13.0 / scale).max(13.0);
    let title_gap = title_size * 2.0;
    let shapes: Vec<Vec<&Scene>> = rows.iter().map(|r| r.iter().map(|c| c.scene).collect()).collect();
    let (boxes, bw, bh) = board_layout(&shapes, title_gap);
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
    for (card, b) in rows.iter().flatten().zip(boxes.iter()) {
        let s = card.scene;
        let spec = TextSpec { text: card.title.clone(), size: title_size, weight: 500.0, tracking: 0.0, line_height: title_size * 1.3, upper: false };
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
        let shot = eng.render(s, scale, card.report);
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

pub fn apply_ops(eng: &Engine, src: &str, ops: &[serde_json::Value], base: &Path) -> Result<(String, Vec<String>), String> {
    let mut text = src.to_string();
    let mut log = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    for (i, op) in ops.iter().enumerate() {
        match apply_one(eng, &text, op, i, base) {
            Ok((next, lines)) => {
                text = next;
                log.extend(lines);
            }
            Err((m, stop)) => {
                failed.push(m);
                if stop {
                    break;
                }
            }
        }
    }
    match failed.len() {
        0 => Ok((canonical(&text), log)),
        1 => Err(failed.remove(0)),
        n => {
            let mut m = format!("{} of {} edits failed; the others were fine, so send them again with these fixed:", n, ops.len());
            for f in failed.iter().take(12) {
                m.push('\n');
                m.push_str(f);
            }
            if n > 12 {
                m.push_str(&format!("\n…and {} more", n - 12));
            }
            Err(m)
        }
    }
}

fn apply_one(eng: &Engine, text: &str, op: &serde_json::Value, i: usize, base: &Path) -> Result<(String, Vec<String>), (String, bool)> {
    let kind = op.get("op").and_then(|v| v.as_str()).unwrap_or("");
    let at = |m: String| (format!("op {} ({}): {}", i + 1, if kind.is_empty() { "?" } else { kind }, m), false);
    if kind == "replace" {
        let find = op.get("find").and_then(|v| v.as_str()).unwrap_or("");
        let with = op.get("with").or_else(|| op.get("replace")).and_then(|v| v.as_str());
        if let (false, Some(with)) = (find.is_empty(), with) {
            let n = text.matches(find).count();
            if n == 1 {
                return Ok((text.replacen(find, with, 1), vec![format!("replaced {:?}", short(find))]));
            }
            if n > 1 {
                return Err(at(format!("\"find\" matched {} times; include more of the surrounding text so it matches once", n)));
            }
            let spans = loose_matches(text, find);
            return match spans.as_slice() {
                [(a, b)] => {
                    let mut t = text.to_string();
                    t.replace_range(*a..*b, with);
                    Ok((t, vec![format!("replaced {:?} (matched ignoring the column spacing)", short(find))]))
                }
                [] => match indent_matches(text, find).as_slice() {
                    [(a, b, delta)] => {
                        let mut t = text.to_string();
                        t.replace_range(*a..*b, &reindent(with, *delta, find.starts_with([' ', '\t'])));
                        Ok((t, vec![format!("replaced {:?} (matched ignoring the indentation)", short(find))]))
                    }
                    [] => Err(at(format!("\"find\" matched 0 times. Closest lines:{}", closest_lines(text, find)))),
                    many => Err(at(format!("\"find\" matched 0 times exactly and {} times ignoring the indentation; include more of the surrounding text", many.len()))),
                },
                _ => Err(at(format!("\"find\" matched 0 times exactly and {} times ignoring the column spacing; include more of the surrounding text", spans.len()))),
            };
        }
    }
    let mut d = underpaint_core::ast::parse(text).map_err(|e| {
        let (m, _) = at(format!("the file does not parse at line {}: {}; fix it with replace first", e.line, e.msg));
        (m, true)
    })?;
    let paths_before: Vec<(u32, String)> = d.all_ids().into_iter().filter_map(|id| d.path_of(id).map(|p| (id, p))).collect();
    if matches!(kind, "set" | "unset" | "text") {
        let (full, _) = eng.parse_all(text, Some(base));
        underpaint_core::advise::check_op(&d, &full.doc.components, op).map_err(&at)?;
    }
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
    let mut log = Vec::new();
    if applied.notes.is_empty() || !parts.is_empty() {
        log.push(format!("{}: {}", kind, if parts.is_empty() { "no change".into() } else { parts.join("; ") }));
    }
    log.extend(applied.notes.iter().cloned());
    Ok((underpaint_core::ast::print_doc(&d), log))
}

pub fn canonical(text: &str) -> String {
    match underpaint_core::ast::parse(text) {
        Ok(d) => underpaint_core::ast::print_doc(&d),
        Err(_) => text.to_string(),
    }
}

pub fn apply_ops_checked(eng: &Engine, src: &str, ops: &[serde_json::Value], base: &Path, file: &str) -> Result<(String, Vec<String>), String> {
    let (out, log) = apply_ops(eng, src, ops, base)?;
    if parse_all(eng, src, base).is_ok() {
        if let Err(errs) = parse_all(eng, &out, base) {
            let mut m = format!("the edits would leave {} unparseable ({} error{}):", file, errs.len(), if errs.len() == 1 { "" } else { "s" });
            for e in errs.iter().take(8) {
                m.push('\n');
                m.push_str(&e.show(file, Some(&out)));
            }
            return Err(m);
        }
    }
    Ok((out, log))
}

fn squeeze(s: &str) -> (String, Vec<usize>) {
    let mut out = String::new();
    let mut at = Vec::new();
    let mut leading = true;
    let mut gap = false;
    for (i, c) in s.char_indices() {
        let blank = c == ' ' || c == '\t';
        if blank && !leading {
            if !gap {
                at.push(i);
                out.push(' ');
            }
            gap = true;
            continue;
        }
        gap = false;
        leading = c == '\n' || (leading && blank);
        for k in 0..c.len_utf8() {
            at.push(i + k);
        }
        out.push(c);
    }
    at.push(s.len());
    (out, at)
}

fn loose_matches(text: &str, find: &str) -> Vec<(usize, usize)> {
    let (hay, at) = squeeze(text);
    let (needle, _) = squeeze(find);
    if needle.trim().is_empty() {
        return Vec::new();
    }
    hay.match_indices(&needle).map(|(i, m)| (at[i], at[i + m.len()])).collect()
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches([' ', '\t']).len()
}

fn indent_matches(text: &str, find: &str) -> Vec<(usize, usize, isize)> {
    let want: Vec<&str> = find.split('\n').collect();
    if want.len() < 2 || want.iter().all(|l| l.trim().is_empty()) {
        return Vec::new();
    }
    let ends_line = want.last() == Some(&"");
    let body = if ends_line { &want[..want.len() - 1] } else { &want[..] };
    if body.len() < 2 {
        return Vec::new();
    }
    let mut starts = vec![0usize];
    for (i, c) in text.char_indices() {
        if c == '\n' {
            starts.push(i + 1);
        }
    }
    let lines: Vec<&str> = text.split('\n').collect();
    let first_full = want[0].starts_with([' ', '\t']);
    let mut out = Vec::new();
    for i in 0..lines.len() {
        if i + body.len() > lines.len() {
            break;
        }
        let mut delta: Option<isize> = None;
        let mut ok = true;
        let mut start = starts[i];
        let mut end = 0usize;
        for (k, w) in body.iter().enumerate() {
            let have = lines[i + k];
            let wc = w.trim_start_matches([' ', '\t']);
            let hc = have.trim_start_matches([' ', '\t']);
            let last = k + 1 == body.len();
            if k == 0 && !first_full {
                if w.is_empty() || !have.ends_with(w) {
                    ok = false;
                    break;
                }
                start = starts[i] + have.len() - w.len();
                if last {
                    end = starts[i] + have.len();
                }
                continue;
            }
            if wc.is_empty() {
                if !hc.is_empty() {
                    ok = false;
                    break;
                }
            } else {
                let fits = if last && !ends_line { hc.starts_with(wc) } else { hc == wc };
                let d = indent_of(have) as isize - indent_of(w) as isize;
                if !fits || delta.map(|x| x != d).unwrap_or(false) {
                    ok = false;
                    break;
                }
                delta = Some(d);
            }
            if last {
                end = if ends_line { starts[i + k] + have.len() + 1 } else { starts[i + k] + indent_of(have) + wc.len() };
            }
        }
        if ok && delta.map(|d| d != 0).unwrap_or(false) && end <= text.len() {
            out.push((start, end, delta.unwrap()));
        }
    }
    out
}

fn reindent(with: &str, delta: isize, first_full: bool) -> String {
    with.split('\n')
        .enumerate()
        .map(|(k, l)| {
            if (k == 0 && !first_full) || l.trim().is_empty() {
                return l.to_string();
            }
            if delta >= 0 {
                format!("{}{}", " ".repeat(delta as usize), l)
            } else {
                let cut = (-delta as usize).min(indent_of(l));
                l[cut..].to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn closest_lines(text: &str, find: &str) -> String {
    let words = |s: &str| s.split_whitespace().map(str::to_string).collect::<std::collections::HashSet<_>>();
    let flat = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let wanted: Vec<String> = find.lines().map(flat).filter(|l| !l.is_empty()).collect();
    let mut scored: Vec<(f32, usize, &str)> = text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| {
            let line = flat(l);
            let have = words(&line);
            let score = wanted
                .iter()
                .map(|w| {
                    let need = words(w);
                    let shared = need.intersection(&have).count() as f32 * 2.0 / (need.len() + have.len()).max(1) as f32;
                    let longest = w.chars().count().max(line.chars().count()).max(1) as f32;
                    shared + 1.0 - underpaint_core::hints::distance(w, &line) as f32 / longest
                })
                .fold(0.0f32, f32::max);
            (score, i + 1, l)
        })
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let best = scored.first().map(|x| x.0).unwrap_or(0.0);
    scored.iter().take(3).filter(|x| x.0 >= best * 0.6).map(|(_, n, l)| format!("\n  line {}: {}", n, l.trim_end())).collect()
}

fn short(s: &str) -> String {
    let one: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > 60 {
        format!("{}...", one.chars().take(57).collect::<String>())
    } else {
        one
    }
}

pub fn pick_modes(loaded: &Loaded, want: &[String]) -> Result<Vec<Option<String>>, String> {
    let have = &loaded.doc.tokens.modes;
    if want.iter().any(|m| m.eq_ignore_ascii_case("all")) {
        return Ok(if have.is_empty() { vec![None] } else { have.iter().cloned().map(Some).collect() });
    }
    let mut out: Vec<Option<String>> = Vec::new();
    for w in want {
        let Some(m) = have.iter().find(|m| m.eq_ignore_ascii_case(w)) else {
            return Err(if have.is_empty() {
                format!("no mode `{}`: the document declares no modes; write tokens modes=light,dark or pass modes \"all\"", w)
            } else {
                format!("no mode `{}`; modes: {}", w, have.join(", "))
            });
        };
        if !out.contains(&Some(m.clone())) {
            out.push(Some(m.clone()));
        }
    }
    Ok(out)
}

pub struct ModeShot {
    pub mode: Option<String>,
    pub suffix: Option<String>,
    pub scenes: Vec<Scene>,
    pub reports: Vec<Report>,
}

impl ModeShot {
    pub fn title(&self, screen: &str) -> String {
        match &self.suffix {
            Some(m) => format!("{} ({})", screen, m),
            None => screen.to_string(),
        }
    }

    pub fn file_name(&self, screen: &str) -> String {
        match &self.suffix {
            Some(m) => format!("{}-{}.png", screen, m),
            None => format!("{}.png", screen),
        }
    }

    pub fn label(&self) -> &str {
        self.mode.as_deref().unwrap_or("default")
    }
}

pub fn mode_shots(eng: &Engine, loaded: &Loaded, modes: &[Option<String>], names: &[String], width: Option<f32>, only: Option<&[String]>) -> Vec<ModeShot> {
    modes
        .iter()
        .map(|mode| {
            let mut all = scenes_in(eng, loaded, width, mode.as_deref());
            let scenes: Vec<Scene> = names.iter().filter_map(|n| all.iter().position(|s| &s.name == n).map(|i| all.remove(i))).collect();
            let reports = scenes.iter().map(|s| eng.check_in_mode(loaded, s, only, mode.as_deref())).collect();
            let suffix = mode.clone().filter(|m| loaded.doc.tokens.modes.first() != Some(m));
            ModeShot { mode: mode.clone(), suffix, scenes, reports }
        })
        .collect()
}

pub fn cards(shots: &[ModeShot], overlay: bool) -> Vec<Vec<Card<'_>>> {
    shots
        .iter()
        .map(|m| m.scenes.iter().zip(&m.reports).map(|(s, r)| Card { scene: s, title: m.title(&s.name), report: if overlay { Some(r) } else { None } }).collect())
        .collect()
}

pub fn is_folder_out(out: &str) -> bool {
    let p = Path::new(out);
    let image = p.extension().and_then(|e| e.to_str()).map(|e| ["png", "svg", "jpg", "jpeg", "webp"].contains(&e.to_ascii_lowercase().as_str())).unwrap_or(false);
    p.is_dir() || !image
}

pub fn write_modes(eng: &Engine, shots: &[ModeShot], out: &str, scale: f32) -> Result<String, String> {
    if out.to_ascii_lowercase().ends_with(".svg") && !Path::new(out).is_dir() {
        return Err("modes draws PNG; give a folder or a .png path as out".into());
    }
    if !is_folder_out(out) {
        let p = Path::new(out);
        if let Some(dir) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
        }
        let pm = board_rows(eng, &cards(shots, false), scale);
        std::fs::write(p, underpaint_core::image::encode_png(&pm)).map_err(|e| format!("{}: {}", out, e))?;
        return Ok(format!("Wrote the clean board ({}x{} px) to {}.", pm.width(), pm.height(), out));
    }
    let dir = Path::new(out);
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {}", out, e))?;
    let mut names = Vec::new();
    for m in shots {
        for s in &m.scenes {
            let name = m.file_name(&s.name);
            let path = dir.join(&name);
            std::fs::write(&path, underpaint_core::image::encode_png(&eng.render(s, scale, None))).map_err(|e| format!("{}: {}", path.display(), e))?;
            names.push(name);
        }
    }
    Ok(format!("Wrote {} clean PNG{} to {}: {}.", names.len(), if names.len() == 1 { "" } else { "s" }, out, names.join(", ")))
}

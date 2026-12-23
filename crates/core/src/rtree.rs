use crate::ast::{Doc, Node};
use crate::image::Loader;
use crate::layout::{build_scene, LayoutCtx, Scene};
use crate::model::{self, Dir, Fit, Kind};
use crate::value::{parse_color, Color, Paint};
use crate::Engine;
use std::fmt::Write as _;
use tiny_skia::{PathSegment, Transform};

pub const DEFAULT_BG: &str = "#E9E9ECFF";

pub struct FrameScene {
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub scene: Scene,
}

pub fn frame_scenes(eng: &Engine, doc: &Doc, page: usize, only: Option<usize>, mode: Option<&str>, loader: &Loader) -> Vec<FrameScene> {
    let Some(p) = doc.pages.get(page) else { return Vec::new() };
    let pos = crate::doc::frame_positions(doc, p);
    let picked: Vec<usize> = match only {
        Some(i) if i < p.children.len() => vec![i],
        Some(_) => Vec::new(),
        None => (0..p.children.len()).collect(),
    };
    let frames: Vec<&Node> = picked.iter().map(|&i| &p.children[i]).collect();
    let screens = model::resolve_frames(doc, &frames, mode);
    let ctx = LayoutCtx { text: &eng.text, loader };
    screens
        .iter()
        .zip(picked.iter())
        .map(|(s, &i)| FrameScene { id: s.id, x: pos[i].0, y: pos[i].1, scene: build_scene(s, &ctx) })
        .collect()
}

pub fn font_key(family: &str, wght: f32, opsz: f32) -> String {
    format!("{}@wght={},opsz={}", family.to_ascii_lowercase(), wght.round() as i32, num(opsz))
}

pub fn parse_font_key(key: &str) -> Option<(String, f32, f32)> {
    let (fam, axes) = key.split_once('@').unwrap_or((key, ""));
    let mut wght = 400.0;
    let mut opsz = 14.0;
    for a in axes.split(',') {
        if let Some((k, v)) = a.split_once('=') {
            let v: f32 = v.trim().parse().ok()?;
            match k.trim() {
                "wght" => wght = v,
                "opsz" => opsz = v,
                _ => {}
            }
        }
    }
    Some((fam.to_string(), wght, opsz))
}

pub fn glyph_path(eng: &Engine, key: &str, gid: u16) -> Option<String> {
    eng.text.fonts.glyph_path_svg(key, gid)
}

fn path_d(p: &tiny_skia::Path, q: f32) -> String {
    let mut d = String::new();
    let n = |d: &mut String, v: f32| {
        let r = (v * q).round() / q;
        if !d.is_empty() && !d.ends_with(|c: char| c.is_ascii_alphabetic()) && r >= 0.0 {
            d.push(' ');
        }
        if r == r.trunc() {
            let _ = write!(d, "{}", r as i64);
        } else {
            let _ = write!(d, "{}", r);
        }
    };
    for seg in p.segments() {
        match seg {
            PathSegment::MoveTo(a) => {
                d.push('M');
                n(&mut d, a.x);
                n(&mut d, a.y);
            }
            PathSegment::LineTo(a) => {
                d.push('L');
                n(&mut d, a.x);
                n(&mut d, a.y);
            }
            PathSegment::QuadTo(a, b) => {
                d.push('Q');
                for v in [a.x, a.y, b.x, b.y] {
                    n(&mut d, v);
                }
            }
            PathSegment::CubicTo(a, b, c) => {
                d.push('C');
                for v in [a.x, a.y, b.x, b.y, c.x, c.y] {
                    n(&mut d, v);
                }
            }
            PathSegment::Close => d.push('Z'),
        }
    }
    d
}

pub fn num(v: f32) -> String {
    let mut s = String::new();
    push_num(&mut s, v);
    s
}

fn push_num(out: &mut String, v: f32) {
    if !v.is_finite() {
        out.push('0');
        return;
    }
    let r = (v as f64 * 100.0).round() / 100.0;
    if r == r.trunc() {
        let _ = write!(out, "{}", r as i64);
    } else {
        let _ = write!(out, "{}", r);
    }
}

fn push_str(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_opt_str(out: &mut String, s: Option<&str>) {
    match s {
        Some(s) => push_str(out, s),
        None => out.push_str("null"),
    }
}

pub fn hex8(c: Color) -> String {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02X}{:02X}{:02X}{:02X}", b(c.r), b(c.g), b(c.b), b(c.a))
}

fn push_color(out: &mut String, c: Color) {
    push_str(out, &hex8(c));
}

fn push_paint(out: &mut String, p: &Paint) {
    let premultiplied = match p {
        Paint::Linear { angle, stops } => Paint::Linear { angle: *angle, stops: crate::paint::premul_stops(stops) },
        Paint::Radial { cx, cy, stops } => Paint::Radial { cx: *cx, cy: *cy, stops: crate::paint::premul_stops(stops) },
        other => other.clone(),
    };
    let p = &premultiplied;
    match p {
        Paint::Solid(c) => {
            out.push_str("{\"t\":\"solid\",\"c\":");
            push_color(out, *c);
            out.push('}');
        }
        Paint::Linear { angle, stops } => {
            out.push_str("{\"t\":\"linear\",\"angle\":");
            push_num(out, *angle);
            out.push_str(",\"stops\":[");
            for (i, (pos, c)) in stops.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push('[');
                let _ = write!(out, "{}", ((*pos as f64) * 10000.0).round() / 10000.0);
                out.push(',');
                push_color(out, *c);
                out.push(']');
            }
            out.push_str("]}");
        }
        Paint::Radial { .. } | Paint::Image { .. } => out.push_str(&crate::paint::paint_json(p).to_string()),
    }
}

fn push_paints(out: &mut String, list: &[Paint]) {
    for (k, p) in list.iter().enumerate() {
        if k > 0 {
            out.push(',');
        }
        push_paint(out, p);
    }
}

fn fade(p: &Paint, k: f32) -> Paint {
    if k >= 0.999 {
        return p.clone();
    }
    match p {
        Paint::Solid(c) => Paint::Solid(c.with_alpha(k)),
        Paint::Linear { angle, stops } => Paint::Linear { angle: *angle, stops: stops.iter().map(|(t, c)| (*t, c.with_alpha(k))).collect() },
        Paint::Radial { cx, cy, stops } => Paint::Radial { cx: *cx, cy: *cy, stops: stops.iter().map(|(t, c)| (*t, c.with_alpha(k))).collect() },
        Paint::Image { src, fit, opacity } => Paint::Image { src: src.clone(), fit: *fit, opacity: opacity * k },
    }
}

fn sides_str(s: [bool; 4]) -> String {
    if s.iter().all(|x| *x) {
        return "all".into();
    }
    let names = ["top", "right", "bottom", "left"];
    names.iter().zip(s.iter()).filter(|(_, on)| **on).map(|(n, _)| *n).collect::<Vec<_>>().join(",")
}

fn push_stroke(out: &mut String, c: Color, w: f32, align: &str, dash: &[f32], sides: [bool; 4], capjoin: Option<(tiny_skia::LineCap, tiny_skia::LineJoin)>) {
    out.push_str("{\"paint\":");
    push_paint(out, &Paint::Solid(c));
    out.push_str(",\"w\":");
    push_num(out, w);
    out.push_str(",\"align\":");
    push_str(out, align);
    out.push_str(",\"dash\":");
    push_nums(out, dash);
    out.push_str(",\"sides\":");
    push_str(out, &sides_str(sides));
    if let Some((cap, join)) = capjoin {
        out.push_str(",\"cap\":");
        push_str(out, crate::shapes::cap_name(cap));
        out.push_str(",\"join\":");
        push_str(out, crate::shapes::join_name(join));
    }
    out.push('}');
}

fn bbox(m: Transform, w: f32, h: f32) -> [f32; 4] {
    let pts = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)];
    let mut x0 = f32::MAX;
    let mut y0 = f32::MAX;
    let mut x1 = f32::MIN;
    let mut y1 = f32::MIN;
    for (x, y) in pts {
        let px = m.sx * x + m.kx * y + m.tx;
        let py = m.ky * x + m.sy * y + m.ty;
        x0 = x0.min(px);
        y0 = y0.min(py);
        x1 = x1.max(px);
        y1 = y1.max(py);
    }
    [x0, y0, x1 - x0, y1 - y0]
}

fn node_kind(e: &crate::model::El, root: bool) -> &'static str {
    if root {
        return "screen";
    }
    if e.chart.is_some() {
        return "chart";
    }
    if let Some(sh) = &e.shape {
        return sh.name();
    }
    e.kind.as_str()
}

fn push_nums(out: &mut String, v: &[f32]) {
    out.push('[');
    for (i, x) in v.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        push_num(out, *x);
    }
    out.push(']');
}

fn instance_info(doc: &Doc, id: u32, comp: &str) -> Option<(String, Vec<(String, String)>)> {
    let n = doc.node(id)?;
    let c = doc.components.iter().find(|c| c.name == comp)?;
    let mut props: Vec<(String, String)> = Vec::new();
    if let (Some(text), Some((first, _))) = (&n.content, c.params.first()) {
        props.push((first.clone(), text.clone()));
    }
    for (k, v) in &n.props {
        if c.params.iter().any(|(p, _)| p == k) {
            props.retain(|(x, _)| x != k);
            props.push((k.clone(), v.clone()));
        }
    }
    Some((comp.to_string(), props))
}

fn dir_str(d: Dir) -> &'static str {
    match d {
        Dir::Row => "row",
        Dir::Col => "col",
        Dir::Stack => "stack",
        Dir::Grid => "grid",
        Dir::None => "none",
    }
}

fn fit_str(f: Fit) -> &'static str {
    match f {
        Fit::Cover => "cover",
        Fit::Contain => "contain",
        Fit::Fill => "fill",
    }
}

struct Out {
    s: String,
    fonts: Vec<String>,
}

fn emit_scene(_eng: &Engine, doc: &Doc, fs: &FrameScene, base: usize, o: &mut Out) {
    let sc = &fs.scene;
    let n = sc.nodes.len();
    let mut end = vec![0usize; n];
    for i in (0..n).rev() {
        end[i] = match sc.nodes[i].children.last() {
            Some(&c) => end[c],
            None => i + 1,
        };
    }
    let ts = crate::render::node_transforms(sc, Transform::from_translate(fs.x, fs.y));
    for (i, sn) in sc.nodes.iter().enumerate() {
        let e = &sn.el;
        let r = sn.rect;
        let out = &mut o.s;
        if base + i > 0 {
            out.push(',');
        }
        out.push_str("{\"id\":");
        let _ = write!(out, "{}", if i == 0 { fs.id } else { e.id });
        out.push_str(",\"sub\":");
        push_opt_str(out, sn.sub.as_deref());
        out.push_str(",\"parent\":");
        match sn.parent {
            Some(p) => {
                let _ = write!(out, "{}", base + p);
            }
            None => out.push_str("null"),
        }
        out.push_str(",\"end\":");
        let _ = write!(out, "{}", base + end[i]);
        out.push_str(",\"path\":");
        push_str(out, &sn.path);
        out.push_str(",\"kind\":");
        push_str(out, node_kind(e, i == 0));
        out.push_str(",\"name\":");
        push_opt_str(out, e.name.as_deref());
        let m = ts[i].pre_concat(Transform::from_translate(r.x, r.y));
        out.push_str(",\"m\":");
        push_nums(out, &[m.sx, m.ky, m.kx, m.sy, m.tx, m.ty]);
        out.push_str(",\"w\":");
        push_num(out, r.w);
        out.push_str(",\"h\":");
        push_num(out, r.h);
        out.push_str(",\"bbox\":");
        push_nums(out, &bbox(m, r.w, r.h));
        out.push_str(",\"visible\":");
        out.push_str(if e.visible { "true" } else { "false" });
        out.push_str(",\"opacity\":");
        push_num(out, e.opacity);
        out.push_str(",\"blend\":");
        push_str(out, e.blend.css());
        out.push_str(",\"clip\":");
        out.push_str(if e.clip || i == 0 { "true" } else { "false" });
        out.push_str(",\"radius\":");
        let maxr = r.w.min(r.h).max(0.0) / 2.0;
        push_nums(out, &e.radius.map(|v| v.max(0.0).min(maxr)));
        let lifted = e.shape.is_some() && e.chart.is_none();
        let paths = if e.kind == Kind::Icon && crate::icons::resolve(e.icon.as_deref().unwrap_or("")).is_none() {
            Vec::new()
        } else {
            crate::shapes::node_paths(e, r.w, r.h)
        };
        out.push_str(",\"fills\":[");
        if lifted {
            if let Some(sp) = paths.first() {
                push_paints(out, &sp.fills);
            }
        } else if e.chart.is_none() && e.kind != Kind::Icon {
            push_paints(out, &e.paint_list());
        }
        out.push_str("],\"strokes\":[");
        if lifted {
            if let Some(st) = paths.first().and_then(|sp| sp.stroke.as_ref()) {
                push_stroke(out, st.color, st.width, st.align.as_str(), &st.dash, [true; 4], Some((st.cap, st.join)));
            }
        } else if e.chart.is_none() && e.kind != Kind::Icon {
            if let Some((sw, c)) = e.stroke {
                push_stroke(out, c, sw, e.stroke_align.as_str(), &e.dash, e.stroke_sides, None);
            }
        }
        out.push_str("],\"effects\":[");
        let mut first = true;
        for (t, list) in [("drop", &e.shadows), ("inner", &e.inner_shadows)] {
            for sh in list.iter() {
                if !first {
                    out.push(',');
                }
                first = false;
                out.push_str("{\"t\":");
                push_str(out, t);
                out.push_str(",\"x\":");
                push_num(out, sh.x);
                out.push_str(",\"y\":");
                push_num(out, sh.y);
                out.push_str(",\"blur\":");
                push_num(out, sh.blur);
                out.push_str(",\"spread\":");
                push_num(out, sh.spread);
                out.push_str(",\"c\":");
                push_color(out, sh.color);
                out.push('}');
            }
        }
        for (t, v) in [("blur", e.blur), ("bgblur", e.bgblur)] {
            if v > 0.0 {
                if !first {
                    out.push(',');
                }
                first = false;
                out.push_str("{\"t\":");
                push_str(out, t);
                out.push_str(",\"r\":");
                push_num(out, v);
                out.push('}');
            }
        }
        out.push_str("],\"shape\":");
        if e.kind == Kind::Icon && paths.is_empty() {
            let d = format!("M0 0L{} 0L{} {}L0 {}Z", num(r.w), num(r.w), num(r.h), num(r.h));
            out.push_str("{\"paths\":[{\"d\":");
            push_str(out, &d);
            out.push_str(",\"fill\":null,\"stroke\":");
            push_paint(out, &Paint::Solid(e.color));
            out.push_str(",\"sw\":1.5,\"cap\":\"butt\",\"join\":\"miter\"}],\"missing\":true}");
        } else if paths.is_empty() {
            out.push_str("null");
        } else {
            out.push_str("{\"paths\":[");
            for (k, sp) in paths.iter().enumerate() {
                if k > 0 {
                    out.push(',');
                }
                out.push_str("{\"d\":");
                push_str(out, &path_d(&sp.path, 100.0));
                let (cap, join) = sp.stroke.as_ref().map(|st| (st.cap, st.join)).unwrap_or((tiny_skia::LineCap::Butt, tiny_skia::LineJoin::Miter));
                if lifted {
                    out.push_str(",\"fill\":null,\"stroke\":null,\"sw\":0");
                } else {
                    out.push_str(",\"fill\":");
                    match sp.fills.first() {
                        Some(f) => push_paint(out, &fade(f, sp.opacity)),
                        None => out.push_str("null"),
                    }
                    out.push_str(",\"stroke\":");
                    match &sp.stroke {
                        Some(st) => push_paint(out, &fade(&Paint::Solid(st.color), sp.opacity)),
                        None => out.push_str("null"),
                    }
                    out.push_str(",\"sw\":");
                    push_num(out, sp.stroke.as_ref().map(|st| st.width).unwrap_or(0.0));
                    if let Some(st) = sp.stroke.as_ref().filter(|st| !st.dash.is_empty()) {
                        out.push_str(",\"dash\":");
                        push_nums(out, &st.dash);
                    }
                }
                out.push_str(",\"cap\":");
                push_str(out, crate::shapes::cap_name(cap));
                out.push_str(",\"join\":");
                push_str(out, crate::shapes::join_name(join));
                out.push('}');
            }
            out.push_str("]}");
        }
        out.push_str(",\"text\":");
        match (&sn.text, e.kind) {
            (Some(tl), Kind::Text) => {
                let placed = tl.place(crate::layout::Rect::new(0.0, 0.0, r.w, r.h), e.text_align);
                out.push_str("{\"runs\":[");
                for (ri, run) in placed.runs.iter().enumerate() {
                    if !o.fonts.contains(&run.key) {
                        o.fonts.push(run.key.clone());
                    }
                    if ri > 0 {
                        out.push(',');
                    }
                    out.push_str("{\"font\":");
                    push_str(out, &run.key);
                    out.push_str(",\"size\":");
                    push_num(out, run.size);
                    out.push_str(",\"c\":");
                    push_color(out, run.color);
                    out.push_str(",\"glyphs\":[");
                    for (gi, &(gid, x, y)) in run.glyphs.iter().enumerate() {
                        if gi > 0 {
                            out.push(',');
                        }
                        let _ = write!(out, "[{},", gid);
                        push_num(out, x);
                        out.push(',');
                        push_num(out, y);
                        out.push(']');
                    }
                    out.push_str("]}");
                }
                out.push_str("],\"deco\":[");
                for (k, d) in placed.deco.iter().enumerate() {
                    if k > 0 {
                        out.push(',');
                    }
                    out.push_str("{\"x\":");
                    push_num(out, d.x);
                    out.push_str(",\"y\":");
                    push_num(out, d.y);
                    out.push_str(",\"w\":");
                    push_num(out, d.w);
                    out.push_str(",\"h\":");
                    push_num(out, d.h);
                    out.push_str(",\"c\":");
                    push_color(out, d.color);
                    out.push('}');
                }
                out.push_str("]}");
            }
            _ => out.push_str("null"),
        }
        out.push_str(",\"image\":");
        if e.kind == Kind::Image {
            out.push_str("{\"src\":");
            push_str(out, e.src.as_deref().unwrap_or(""));
            out.push_str(",\"fit\":");
            push_str(out, fit_str(e.fit));
            let (iw, ih) = sn.image.as_ref().map(|im| (im.w, im.h)).unwrap_or((0, 0));
            let _ = write!(out, ",\"iw\":{},\"ih\":{}", iw, ih);
            if let Some(err) = &sn.image_error {
                out.push_str(",\"error\":");
                push_str(out, err);
            }
            out.push('}');
        } else {
            out.push_str("null");
        }
        out.push_str(",\"component\":null,\"instance\":");
        match (&e.component, e.inner || i == 0) {
            (Some(c), false) => match instance_info(doc, e.id, c) {
                Some((of, props)) => {
                    out.push_str("{\"of\":");
                    push_str(out, &of);
                    out.push_str(",\"props\":{");
                    for (k, (pk, pv)) in props.iter().enumerate() {
                        if k > 0 {
                            out.push(',');
                        }
                        push_str(out, pk);
                        out.push(':');
                        push_str(out, pv);
                    }
                    out.push_str("}}");
                }
                None => out.push_str("null"),
            },
            _ => out.push_str("null"),
        }
        out.push_str(",\"layout\":");
        if matches!(e.kind, Kind::Frame | Kind::Screen) {
            out.push_str("{\"dir\":");
            push_str(out, dir_str(e.dir));
            out.push_str(",\"gap\":");
            push_num(out, e.gap);
            out.push_str(",\"pad\":");
            push_nums(out, &e.pad);
            out.push('}');
        } else {
            out.push_str("null");
        }
        out.push('}');
    }
}

pub fn page_bg(doc: &Doc, page: usize, mode: Option<&str>) -> String {
    let Some(p) = doc.pages.get(page) else { return DEFAULT_BG.into() };
    let raw = p.props.iter().rev().find(|(k, _)| k == "bg" || k == "fill").map(|(_, v)| v.clone());
    match raw {
        Some(v) => {
            let v = model::subst_tokens(&model::token_map(doc, mode), &v);
            parse_color(&v).map(hex8).unwrap_or_else(|_| DEFAULT_BG.into())
        }
        None => DEFAULT_BG.into(),
    }
}

pub fn missing_fonts(eng: &Engine) -> Vec<String> {
    let faces = eng.text.fonts.faces();
    let mut out: Vec<String> = eng.text.fonts.missing_files().into_iter().filter(|f| faces.iter().any(|fe| &fe.file == f && !fe.loaded())).collect();
    out.sort();
    out
}

pub fn render_tree(eng: &Engine, doc: &Doc, page_id: u32, mode: Option<&str>, loader: &Loader) -> Result<String, String> {
    let page = match doc.page_index(page_id) {
        Some(p) => p,
        None if page_id == 0 && !doc.pages.is_empty() => 0,
        None => return Err(format!("no page with id {}", page_id)),
    };
    let scenes = frame_scenes(eng, doc, page, None, mode, loader);
    let mut o = Out { s: String::with_capacity(4096 + scenes.iter().map(|s| s.scene.nodes.len() * 600).sum::<usize>()), fonts: Vec::new() };
    let mut head = String::new();
    let _ = write!(head, "{{\"page\":{},\"bg\":", doc.pages[page].id);
    push_str(&mut head, &page_bg(doc, page, mode));
    head.push_str(",\"frames\":[");
    for (i, fs) in scenes.iter().enumerate() {
        if i > 0 {
            head.push(',');
        }
        let _ = write!(head, "{}", fs.id);
    }
    head.push_str("],\"nodes\":[");
    o.s.push_str(&head);
    let mut base = 0;
    for fs in &scenes {
        emit_scene(eng, doc, fs, base, &mut o);
        base += fs.scene.nodes.len();
    }
    o.s.push_str("],\"fonts\":[");
    let fonts = std::mem::take(&mut o.fonts);
    for (i, f) in fonts.iter().enumerate() {
        if i > 0 {
            o.s.push(',');
        }
        push_str(&mut o.s, f);
    }
    o.s.push_str("],\"missing_fonts\":[");
    for (i, f) in missing_fonts(eng).iter().enumerate() {
        if i > 0 {
            o.s.push(',');
        }
        push_str(&mut o.s, f);
    }
    o.s.push_str("],\"diags\":[");
    let mut first = true;
    for fs in &scenes {
        for d in &fs.scene.diags {
            if !first {
                o.s.push(',');
            }
            first = false;
            let _ = write!(o.s, "{{\"frame\":{},\"line\":{},\"error\":{},\"path\":", fs.id, d.line, d.error);
            push_str(&mut o.s, &d.path);
            o.s.push_str(",\"msg\":");
            push_str(&mut o.s, &d.msg);
            o.s.push('}');
        }
    }
    o.s.push_str("]}");
    Ok(o.s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faded_gradient_stops_are_premultiplied_for_canvas() {
        for paint in ["linear(90,#FF0000,#0000FF00)", "radial(#FF0000,#0000FF00)"] {
            let mut out = String::new();
            push_paint(&mut out, &crate::paint::parse_one(paint).unwrap());
            let v: serde_json::Value = serde_json::from_str(&out).unwrap();
            let stops = v["stops"].as_array().unwrap();
            assert!(stops.len() > 2, "{}", out);
            assert!(stops.iter().all(|s| s[1].as_str().unwrap().starts_with("#FF0000")), "{}", out);
        }
    }
    use serde_json::Value;

    fn no_images(_: &str) -> Result<Vec<u8>, String> {
        Err("no images in tests".into())
    }

    #[test]
    fn render_tree_of_the_demo() {
        let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../demo/login.up")).unwrap();
        let doc = crate::ast::parse(&src).unwrap();
        let eng = Engine::new();
        let t = render_tree(&eng, &doc, doc.pages[0].id, None, &no_images).unwrap();
        let v: Value = serde_json::from_str(&t).unwrap();
        let nodes = v["nodes"].as_array().unwrap();
        assert_eq!(v["frames"].as_array().unwrap().len(), 1);
        assert_eq!(nodes[0]["kind"], "screen");
        assert_eq!(nodes[0]["w"], 390);
        assert_eq!(nodes[0]["end"].as_u64().unwrap() as usize, nodes.len());
        let title = nodes.iter().find(|n| n["path"] == "Login/page/intro/title").unwrap();
        let run = &title["text"]["runs"][0];
        assert_eq!(run["font"], "inter@wght=700,opsz=28");
        assert_eq!(run["glyphs"].as_array().unwrap().len(), "Welcome back".chars().count());
        assert!(v["fonts"].as_array().unwrap().iter().any(|f| f == "inter@wght=700,opsz=28"));
        let email_label = nodes.iter().find(|n| n["path"] == "Login/page/form/email/label").unwrap();
        let email = nodes.iter().find(|n| n["path"] == "Login/page/form/email").unwrap();
        assert_eq!(email_label["id"], email["id"]);
        assert_eq!(email_label["sub"], "label");
        assert_eq!(email["sub"], Value::Null);
        assert_eq!(email["instance"]["of"], "Field");
        assert_eq!(email["instance"]["props"]["label"], "Email");
        let icon = nodes.iter().find(|n| n["kind"] == "icon").unwrap();
        assert!(icon["shape"]["paths"][0]["d"].as_str().unwrap().starts_with('M'));
        let ids: Vec<u64> = nodes.iter().filter(|n| n["sub"].is_null()).map(|n| n["id"].as_u64().unwrap()).collect();
        let set: std::collections::HashSet<u64> = ids.iter().copied().collect();
        assert_eq!(set.len(), ids.len());
        for n in nodes.iter().filter(|n| n["sub"].is_null()) {
            assert!(doc.node(n["id"].as_u64().unwrap() as u32).is_some(), "{}", n["path"]);
        }
        let gp = glyph_path(&eng, "inter@wght=700,opsz=28", run["glyphs"][0][0].as_u64().unwrap() as u16).unwrap();
        assert!(gp.starts_with('M') && gp.ends_with('Z'));
    }

    #[test]
    fn runs_carry_real_font_keys() {
        let src = "page \"P\"\n  screen A w=300 h=100\n    text t \"Hi\" font=\"Fraunces\" size=40 weight=300\n      span \" there\" italic=true\n";
        let doc = crate::ast::parse(src).unwrap();
        let eng = Engine::new();
        let v: Value = serde_json::from_str(&render_tree(&eng, &doc, doc.pages[0].id, None, &no_images).unwrap()).unwrap();
        let t = v["nodes"].as_array().unwrap().iter().find(|n| n["kind"] == "text").unwrap();
        let runs = t["text"]["runs"].as_array().unwrap();
        assert_eq!(runs[0]["font"], "fraunces@wght=300,opsz=40");
        assert!(runs.last().unwrap()["font"].as_str().unwrap().starts_with("fraunces-italic@wght=300"));
        for r in runs {
            let key = r["font"].as_str().unwrap();
            let gid = r["glyphs"].as_array().unwrap().last().unwrap()[0].as_u64().unwrap() as u16;
            assert!(glyph_path(&eng, key, gid).unwrap().starts_with('M'), "{}", key);
        }
    }

    #[test]
    fn frames_are_placed_left_to_right() {
        let src = "page \"P\" bg=#101010\n  screen A w=100 h=50\n  screen B w=200 h=50\n  screen C w=10 h=10 x=1000 y=40\n  screen D w=10 h=10\n";
        let doc = crate::ast::parse(src).unwrap();
        let eng = Engine::new();
        let v: Value = serde_json::from_str(&render_tree(&eng, &doc, doc.pages[0].id, None, &no_images).unwrap()).unwrap();
        assert_eq!(v["bg"], "#101010FF");
        let xs: Vec<(f64, f64)> = v["nodes"].as_array().unwrap().iter().filter(|n| n["parent"].is_null()).map(|n| (n["m"][4].as_f64().unwrap(), n["m"][5].as_f64().unwrap())).collect();
        assert_eq!(xs, vec![(0.0, 0.0), (180.0, 0.0), (1000.0, 40.0), (1090.0, 40.0)]);
    }
}

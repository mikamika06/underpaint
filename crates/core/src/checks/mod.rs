mod access;
mod align;
mod balance;
mod basic;
mod context;
mod contrast;
mod icons;
mod hierarchy;
mod measure;
mod overlap;
mod overlay;
mod palette;
mod responsive;
mod rhythm;
mod safe_area;
mod scale;
mod spacing;
mod tokens;

use crate::layout::{line_x, Rect, Scene};
use crate::model::Kind;
use crate::text::TextEngine;
use crate::value::{fmt_px, Paint};
use serde_json::{json, Value};
use std::collections::HashSet;

pub use context::{parse_range, token_kind, Context};
pub use contrast::background_pixmap;
pub use overlay::{content_rects, draw_overlay};
pub use tokens::token_defects;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Defect {
    pub id: String,
    pub check: &'static str,
    pub severity: Severity,
    pub path: String,
    pub other: Option<String>,
    pub line: usize,
    pub rect: Rect,
    pub message: String,
    pub fix: String,
    pub px: Option<f32>,
    pub ratio: Option<f32>,
    pub needed: Option<f32>,
    pub tag: String,
    pub marks: Vec<Mark>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    Measure { from: (f32, f32), to: (f32, f32), label: String },
    Guide { from: (f32, f32), to: (f32, f32) },
    Ref(Rect),
}

impl Mark {
    pub fn to_json(&self) -> Value {
        let p = |v: (f32, f32)| json!([round1(v.0), round1(v.1)]);
        match self {
            Mark::Measure { from, to, label } => json!({"kind": "measure", "from": p(*from), "to": p(*to), "label": label}),
            Mark::Guide { from, to } => json!({"kind": "guide", "from": p(*from), "to": p(*to)}),
            Mark::Ref(r) => json!({"kind": "ref", "rect": [round1(r.x), round1(r.y), round1(r.w), round1(r.h)]}),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Report {
    pub screen: String,
    pub w: f32,
    pub h: f32,
    pub defects: Vec<Defect>,
    pub texts_checked: usize,
    pub nodes: usize,
}

pub const CHECKS: &[&str] = &[
    "syntax",
    "overflow",
    "clipped",
    "truncated",
    "overlap",
    "contrast",
    "touch-target",
    "off-grid",
    "spacing",
    "outside",
    "alt-text",
    "missing-image",
    "missing-icon",
    "align",
    "scale",
    "rhythm",
    "responsive",
    "hierarchy",
    "palette",
    "measure",
    "safe-area",
    "balance",
    "token-contrast",
];

impl Report {
    pub fn errors(&self) -> usize {
        self.defects.iter().filter(|d| d.severity == Severity::Error).count()
    }
    pub fn warnings(&self) -> usize {
        self.defects.iter().filter(|d| d.severity == Severity::Warning).count()
    }

    pub fn to_json(&self) -> Value {
        let defects: Vec<Value> = self
            .defects
            .iter()
            .map(|d| {
                let mut v = json!({
                    "id": d.id,
                    "check": d.check,
                    "severity": d.severity.as_str(),
                    "path": d.path,
                    "line": d.line,
                    "rect": [round1(d.rect.x), round1(d.rect.y), round1(d.rect.w), round1(d.rect.h)],
                    "message": d.message,
                    "fix": d.fix,
                });
                if let Some(o) = &d.other {
                    v["other"] = json!(o);
                }
                if let Some(px) = d.px {
                    v["px"] = json!(round1(px));
                }
                if let Some(r) = d.ratio {
                    v["ratio"] = json!(round2(r));
                }
                if let Some(n) = d.needed {
                    v["needed"] = json!(n);
                }
                if !d.marks.is_empty() {
                    v["marks"] = json!(d.marks.iter().map(|m| m.to_json()).collect::<Vec<_>>());
                }
                v
            })
            .collect();
        json!({
            "screen": self.screen,
            "size": [self.w, self.h],
            "ok": self.errors() == 0,
            "errors": self.errors(),
            "warnings": self.warnings(),
            "defects": defects,
        })
    }

    pub fn to_text(&self) -> String {
        let mut out = String::new();
        let (e, w) = (self.errors(), self.warnings());
        out.push_str(&format!(
            "{} {}x{}: {} error{}, {} warning{}{}\n",
            self.screen,
            fmt_px(self.w),
            fmt_px(self.h),
            e,
            if e == 1 { "" } else { "s" },
            w,
            if w == 1 { "" } else { "s" },
            if e + w == 0 { ", 0 defects found" } else { "" }
        ));
        for d in &self.defects {
            out.push_str(&format!(
                "  {} {} {:<12} {}\n      at {}{}\n",
                if d.severity == Severity::Error { "E" } else { "W" },
                d.id,
                d.check,
                d.message,
                d.path,
                if d.line > 0 { format!(" (line {})", d.line) } else { String::new() }
            ));
            if !d.fix.is_empty() {
                out.push_str(&format!("      fix: {}\n", d.fix));
            }
        }
        out
    }
}

pub(crate) fn round1(v: f32) -> f64 {
    ((v as f64) * 10.0).round() / 10.0
}
pub(crate) fn round2(v: f32) -> f64 {
    ((v as f64) * 100.0).round() / 100.0
}

pub(crate) fn grid_up(v: f32, grid: f32) -> f32 {
    if grid <= 0.0 {
        return v.ceil();
    }
    (v / grid).ceil() * grid
}

pub(crate) struct Ctx<'a> {
    pub(crate) s: &'a Scene,
    pub(crate) cx: &'a Context<'a>,
    pub(crate) out: Vec<Defect>,
    pub(crate) reported: HashSet<(usize, &'static str)>,
}

impl<'a> Ctx<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn push(&mut self, i: usize, check: &'static str, sev: Severity, rect: Rect, message: String, fix: String, px: Option<f32>) -> Option<&mut Defect> {
        if self.s.ignored(i, check) {
            return None;
        }
        if !self.reported.insert((i, check)) {
            return None;
        }
        let n = &self.s.nodes[i];
        self.out.push(Defect {
            id: String::new(),
            check,
            severity: sev,
            path: n.path.clone(),
            other: None,
            line: n.el.line,
            rect,
            message,
            fix,
            px,
            ratio: None,
            needed: None,
            tag: String::new(),
            marks: Vec::new(),
        });
        self.out.last_mut()
    }
}

pub(crate) fn describe(s: &Scene, i: usize) -> String {
    let n = &s.nodes[i];
    let name = n.path.rsplit('/').next().unwrap_or("").to_string();
    match n.el.kind {
        Kind::Text => n.label(),
        Kind::Icon => format!("icon {}", n.el.icon.clone().unwrap_or_default()),
        Kind::Image => format!("image {}", name),
        Kind::Screen => format!("screen {}", name),
        _ => {
            let role = n.el.role.clone().unwrap_or_default();
            if !role.is_empty() {
                format!("{} {}", role, name)
            } else {
                name
            }
        }
    }
}

pub(crate) fn text_band(s: &Scene, i: usize) -> Vec<Rect> {
    let n = &s.nodes[i];
    let Some(t) = &n.text else { return vec![] };
    let mut out = Vec::new();
    for (li, l) in t.lines.iter().enumerate() {
        if l.glyphs.is_empty() {
            continue;
        }
        let x = line_x(n.rect, l.width, n.el.text_align);
        let top = n.rect.y + li as f32 * t.line_height + (t.line_height - t.font_size) / 2.0;
        out.push(Rect::new(x, top, l.width, t.font_size));
    }
    out
}

pub(crate) fn ink(s: &Scene, i: usize) -> Rect {
    let n = &s.nodes[i];
    if n.el.kind == Kind::Text {
        let mut r = n.rect;
        for b in text_band(s, i) {
            r = r.union(&b);
        }
        let ink = n.ink();
        if ink.w > 0.0 {
            r = r.union(&ink);
        }
        r
    } else {
        n.rect
    }
}

pub(crate) fn is_spacer(s: &Scene, i: usize) -> bool {
    let n = &s.nodes[i];
    matches!(n.el.kind, Kind::Frame | Kind::Rect)
        && n.children.is_empty()
        && n.el.fill.is_none()
        && n.el.stroke.is_none()
        && n.el.shadows.is_empty()
}

pub(crate) fn has_content(s: &Scene, i: usize) -> bool {
    let n = &s.nodes[i];
    match n.el.kind {
        Kind::Text => n.el.text.as_deref().map(|t| !t.trim().is_empty()).unwrap_or(false),
        Kind::Icon | Kind::Image => true,
        _ => n.children.iter().any(|&c| s.visible(c) && has_content(s, c)),
    }
}

pub(crate) fn subtree_has_text(s: &Scene, i: usize) -> bool {
    let n = &s.nodes[i];
    if n.el.kind == Kind::Text && n.el.text.as_deref().map(|t| !t.trim().is_empty()).unwrap_or(false) {
        return true;
    }
    n.children.iter().any(|&c| subtree_has_text(s, c))
}

pub(crate) fn lca(s: &Scene, a: usize, b: usize) -> Option<usize> {
    let anc: HashSet<usize> = s.ancestors(a).into_iter().collect();
    s.ancestors(b).into_iter().find(|x| anc.contains(x))
}

pub(crate) fn visible_band(s: &Scene, i: usize) -> Vec<Rect> {
    let rects = if s.nodes[i].el.kind == Kind::Text { text_band(s, i) } else { vec![s.nodes[i].rect] };
    match s.nodes[i].clip {
        Some(cl) => rects.iter().filter_map(|r| r.intersect(&cl)).collect(),
        None => rects,
    }
}

pub(crate) fn near_miss(v: f32, mode: f32) -> bool {
    let d = (v - mode).abs();
    d > 0.5 && d <= (0.34 * mode).max(4.0)
}

pub(crate) fn mode_of(vals: &[f32]) -> Option<(f32, usize)> {
    let mut counts: Vec<(f32, usize)> = Vec::new();
    for &v in vals {
        match counts.iter_mut().find(|(x, _)| (x - v).abs() < 0.5) {
            Some(e) => e.1 += 1,
            None => counts.push((v, 1)),
        }
    }
    counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.partial_cmp(&b.0).unwrap()));
    let top = counts.first().copied()?;
    if counts.len() > 1 && counts[1].1 == top.1 {
        return None;
    }
    Some(top)
}

pub fn run(scene: &Scene, engine: &TextEngine, only: Option<&[String]>) -> Report {
    run_with(scene, engine, only, &Context::default())
}

pub fn run_with(scene: &Scene, engine: &TextEngine, only: Option<&[String]>, cx: &Context) -> Report {
    let mut c = Ctx { s: scene, cx, out: Vec::new(), reported: HashSet::new() };
    let want = |name: &str| only.map(|o| o.iter().any(|x| x == name)).unwrap_or(true);
    if want("syntax") {
        basic::check_syntax(&mut c);
        basic::check_glyphs(&mut c, engine);
    }
    if want("overflow") || want("clipped") {
        basic::check_overflow(&mut c);
    }
    if want("truncated") {
        basic::check_truncated(&mut c);
    }
    if want("overlap") {
        overlap::check_overlap(&mut c);
    }
    let mut texts = 0;
    if want("contrast") {
        let bg = background_pixmap(scene, engine);
        texts = contrast::check_contrast(&mut c, &bg);
    }
    if want("touch-target") {
        access::check_targets(&mut c);
    }
    if want("off-grid") {
        spacing::check_grid(&mut c);
    }
    if want("spacing") {
        spacing::check_spacing(&mut c);
    }
    if want("outside") {
        basic::check_outside(&mut c);
    }
    if want("align") {
        align::check_align(&mut c);
    }
    if want("rhythm") {
        rhythm::check_rhythm(&mut c);
    }
    if want("scale") {
        scale::check_scale(&mut c);
    }
    if want("hierarchy") {
        hierarchy::check_hierarchy(&mut c);
    }
    if want("palette") {
        palette::check_palette(&mut c);
    }
    if want("measure") {
        measure::check_measure(&mut c);
    }
    if want("safe-area") {
        safe_area::check_safe_area(&mut c);
    }
    if want("balance") {
        balance::check_balance(&mut c);
    }
    if want("responsive") {
        responsive::check_responsive(&mut c);
    }
    if want("missing-icon") {
        icons::check_icons(&mut c);
    }
    if want("alt-text") || want("missing-image") {
        access::check_alt(&mut c);
    }
    if want("token-contrast") {
        c.out.extend(cx.token_defects.iter().cloned());
    }
    let mut defects = c.out;
    if let Some(o) = only {
        defects.retain(|d| o.iter().any(|x| x == d.check));
    }
    defects.sort_by(|a, b| {
        a.severity
            .cmp(&b.severity)
            .then(a.rect.y.partial_cmp(&b.rect.y).unwrap_or(std::cmp::Ordering::Equal))
            .then(a.rect.x.partial_cmp(&b.rect.x).unwrap_or(std::cmp::Ordering::Equal))
    });
    for (k, d) in defects.iter_mut().enumerate() {
        d.id = format!("D{}", k + 1);
        if d.tag.is_empty() {
            d.tag = d.check.to_string();
        }
    }
    Report { screen: scene.name.clone(), w: scene.w, h: scene.h, defects, texts_checked: texts, nodes: scene.nodes.len() }
}

pub fn paint_used(p: &Option<Paint>) -> bool {
    p.as_ref().map(|x| x.is_visible()).unwrap_or(false)
}

pub(crate) fn has_paint(s: &Scene, i: usize) -> bool {
    let e = &s.nodes[i].el;
    paint_used(&e.fill) || e.stroke.is_some() || !e.shadows.is_empty()
}

pub(crate) fn has_fill_or_stroke(s: &Scene, i: usize) -> bool {
    let e = &s.nodes[i].el;
    paint_used(&e.fill) || e.stroke.is_some()
}

pub(crate) fn is_text(s: &Scene, i: usize) -> bool {
    let n = &s.nodes[i];
    n.el.kind == Kind::Text && n.el.text.as_deref().map(|t| !t.trim().is_empty()).unwrap_or(false) && n.text.is_some()
}

pub(crate) fn is_content(s: &Scene, i: usize) -> bool {
    match s.nodes[i].el.kind {
        Kind::Text => is_text(s, i),
        Kind::Icon | Kind::Image => true,
        _ => false,
    }
}

pub(crate) fn flow_kids(s: &Scene, p: usize) -> Vec<usize> {
    s.nodes[p].children.iter().copied().filter(|&k| s.visible(k) && !s.nodes[k].el.abs).collect()
}

pub(crate) fn leaf_name(path: &str) -> &str {
    let last = path.rsplit('/').next().unwrap_or(path);
    last.split('[').next().unwrap_or(last)
}

pub(crate) fn line_boxes(s: &Scene, i: usize) -> Vec<Rect> {
    let n = &s.nodes[i];
    let Some(t) = &n.text else { return vec![] };
    t.lines
        .iter()
        .enumerate()
        .filter(|(_, l)| !l.glyphs.is_empty())
        .map(|(li, l)| Rect::new(line_x(n.rect, l.width, n.el.text_align), n.rect.y + li as f32 * t.line_height, l.width, t.line_height))
        .collect()
}

pub(crate) fn first_line_centre(s: &Scene, i: usize) -> Option<f32> {
    let t = s.nodes[i].text.as_ref()?;
    Some(s.nodes[i].rect.y + t.line_height / 2.0)
}

pub(crate) fn baseline(s: &Scene, i: usize) -> Option<f32> {
    let t = s.nodes[i].text.as_ref()?;
    Some(s.nodes[i].rect.y + t.baseline)
}

pub(crate) fn content_box(s: &Scene, i: usize) -> Option<Rect> {
    if !s.visible(i) {
        return None;
    }
    let n = &s.nodes[i];
    match n.el.kind {
        Kind::Text if is_text(s, i) => line_boxes(s, i).into_iter().reduce(|a, b| a.union(&b)),
        Kind::Icon | Kind::Image => Some(n.rect),
        _ => None,
    }
}

pub(crate) fn subtree(s: &Scene, i: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let mut stack = vec![i];
    while let Some(k) = stack.pop() {
        out.push(k);
        for &c in s.nodes[k].children.iter().rev() {
            stack.push(c);
        }
    }
    out
}

pub(crate) fn first_text(s: &Scene, i: usize) -> Option<usize> {
    subtree(s, i).into_iter().find(|&k| s.visible(k) && is_text(s, k))
}

pub(crate) fn round_to(v: f32, step: f32) -> f32 {
    if step <= 0.0 {
        return v.round();
    }
    (v / step).round() * step
}

pub(crate) fn same(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.5
}

pub(crate) fn rel_path<'p>(member: &str, path: &'p str) -> Option<&'p str> {
    path.strip_prefix(member).and_then(|r| r.strip_prefix('/'))
}

pub(crate) fn is_chrome(s: &Scene, i: usize) -> bool {
    let mut cur = Some(i);
    while let Some(k) = cur {
        let n = leaf_name(&s.nodes[k].path).to_ascii_lowercase();
        if n.contains("status") || n.contains("homeindicator") || n.contains("home-indicator") {
            return true;
        }
        cur = s.nodes[k].parent;
    }
    false
}

mod access;
mod basic;
mod contrast;
mod overlap;
mod overlay;
mod spacing;

use crate::layout::{line_x, Rect, Scene};
use crate::model::Kind;
use crate::text::TextEngine;
use crate::value::{fmt_px, Paint};
use serde_json::{json, Value};
use std::collections::HashSet;

pub use contrast::background_pixmap;
pub use overlay::{content_rects, draw_overlay};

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
            if e + w == 0 { ", all checks pass" } else { "" }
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
    let mut c = Ctx { s: scene, out: Vec::new(), reported: HashSet::new() };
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
    if want("alt-text") || want("missing-image") {
        access::check_alt(&mut c);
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

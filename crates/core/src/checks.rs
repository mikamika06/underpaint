use crate::layout::{line_x, Rect, Scene};
use crate::model::{Dir, Justify, Kind};
use crate::render::{draw_label, outline_rect, render, RenderOpts};
use crate::text::TextEngine;
use crate::value::{fmt_px, Color, Paint, SizeSpec};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use tiny_skia::Pixmap;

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

fn round1(v: f32) -> f64 {
    ((v as f64) * 10.0).round() / 10.0
}
fn round2(v: f32) -> f64 {
    ((v as f64) * 100.0).round() / 100.0
}

fn grid_up(v: f32, grid: f32) -> f32 {
    if grid <= 0.0 {
        return v.ceil();
    }
    (v / grid).ceil() * grid
}

struct Ctx<'a> {
    s: &'a Scene,
    out: Vec<Defect>,
    reported: HashSet<(usize, &'static str)>,
}

impl<'a> Ctx<'a> {
    #[allow(clippy::too_many_arguments)]
    fn push(&mut self, i: usize, check: &'static str, sev: Severity, rect: Rect, message: String, fix: String, px: Option<f32>) -> Option<&mut Defect> {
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

fn describe(s: &Scene, i: usize) -> String {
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

fn text_band(s: &Scene, i: usize) -> Vec<Rect> {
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

fn ink(s: &Scene, i: usize) -> Rect {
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

fn is_spacer(s: &Scene, i: usize) -> bool {
    let n = &s.nodes[i];
    matches!(n.el.kind, Kind::Frame | Kind::Rect)
        && n.children.is_empty()
        && n.el.fill.is_none()
        && n.el.stroke.is_none()
        && n.el.shadows.is_empty()
}

fn has_content(s: &Scene, i: usize) -> bool {
    let n = &s.nodes[i];
    match n.el.kind {
        Kind::Text => n.el.text.as_deref().map(|t| !t.trim().is_empty()).unwrap_or(false),
        Kind::Icon | Kind::Image => true,
        _ => n.children.iter().any(|&c| s.visible(c) && has_content(s, c)),
    }
}

fn subtree_has_text(s: &Scene, i: usize) -> bool {
    let n = &s.nodes[i];
    if n.el.kind == Kind::Text && n.el.text.as_deref().map(|t| !t.trim().is_empty()).unwrap_or(false) {
        return true;
    }
    n.children.iter().any(|&c| subtree_has_text(s, c))
}

fn check_syntax(c: &mut Ctx) {
    for d in &c.s.diags {
        let idx = c.s.nodes.iter().position(|n| n.path == d.path).unwrap_or(0);
        let rect = if idx == 0 && d.path.is_empty() { Rect::default() } else { c.s.nodes[idx].rect };
        c.out.push(Defect {
            id: String::new(),
            check: "syntax",
            severity: if d.error { Severity::Error } else { Severity::Warning },
            path: if d.path.is_empty() { c.s.name.clone() } else { d.path.clone() },
            other: None,
            line: d.line,
            rect,
            message: d.msg.clone(),
            fix: String::new(),
            px: None,
            ratio: None,
            needed: None,
            tag: "syntax".into(),
        });
    }
}

fn check_glyphs(c: &mut Ctx, engine: &TextEngine) {
    let s = c.s;
    for i in 0..s.nodes.len() {
        let n = &s.nodes[i];
        if n.el.kind != Kind::Text || !s.visible(i) {
            continue;
        }
        let Some(t) = n.el.text.as_deref() else { continue };
        let missing = engine.missing_chars(t);
        if missing.is_empty() {
            continue;
        }
        let list: String = missing.iter().take(6).collect::<Vec<_>>().iter().map(|ch| ch.to_string()).collect::<Vec<_>>().join(" ");
        let msg = format!("{} uses characters the bundled Inter font cannot draw ({}); they render as empty boxes", describe(s, i), list);
        let fix = "use an icon (icon \"...\") instead of emoji or symbols, or remove the characters".to_string();
        let r = ink(s, i);
        if let Some(d) = c.push(i, "syntax", Severity::Error, r, msg, fix, None) {
            d.tag = "missing glyph".into();
        }
    }
}

fn check_overflow(c: &mut Ctx) {
    let s = c.s;
    let screen = Rect::new(0.0, 0.0, s.w, s.h);
    for i in 1..s.nodes.len() {
        if !s.visible(i) {
            continue;
        }
        let n = &s.nodes[i];
        let Some(p) = n.parent else { continue };
        let pn = &s.nodes[p];
        if n.el.kind == Kind::Text && !n.el.text.as_deref().unwrap_or("").is_empty() {
            if let Some(t) = &n.text {
                let own_over = t.width - n.rect.w;
                let lines_h = t.lines.len() as f32 * t.line_height;
                let own_v = lines_h - n.rect.h;
                if own_over > 0.5 && n.el.text_wraps() {
                    let fix = format!("give it more width (w={}) or allow it to break; the longest word does not fit", fmt_px(grid_up(t.width, s.grid)));
                    let msg = format!("{} is {} px wider than its own box ({} px of text in {} px)", describe(s, i), fmt_px(own_over), fmt_px(t.width), fmt_px(n.rect.w));
                    let r = ink(s, i);
                    if let Some(d) = c.push(i, "overflow", Severity::Error, r, msg, fix, Some(own_over)) {
                        d.tag = format!("overflow +{}px", fmt_px(own_over));
                    }
                    continue;
                }
                if own_v > 0.5 {
                    let msg = format!("{} needs {} px of height but its box is {} px", describe(s, i), fmt_px(lines_h), fmt_px(n.rect.h));
                    let fix = "remove the fixed height (h=hug) or set maxlines".to_string();
                    let r = ink(s, i);
                    if let Some(d) = c.push(i, "overflow", Severity::Error, r, msg, fix, Some(own_v)) {
                        d.tag = format!("overflow +{}px", fmt_px(own_v));
                    }
                    continue;
                }
            }
        }
        if n.el.abs {
            continue;
        }
        let pc = pn.rect.inset(pn.el.pad);
        let r = if n.el.kind == Kind::Text { ink(s, i) } else { n.rect };
        let left = pc.x - r.x;
        let right = r.right() - pc.right();
        let top = pc.y - r.y;
        let bottom = r.bottom() - pc.bottom();
        let hx = left.max(0.0) + right.max(0.0);
        let hy = top.max(0.0) + bottom.max(0.0);
        if hx <= 0.5 && hy <= 0.5 {
            continue;
        }
        let clipped_by_parent = pn.el.clip;
        let content_kind = matches!(n.el.kind, Kind::Text | Kind::Icon);
        if clipped_by_parent {
            if content_kind {
                let clip_r = pn.rect;
                let lost_x = (clip_r.x - r.x).max(0.0) + (r.right() - clip_r.right()).max(0.0);
                let lost_y = (clip_r.y - r.y).max(0.0) + (r.bottom() - clip_r.bottom()).max(0.0);
                let lost = lost_x.max(lost_y);
                if lost > 0.5 {
                    let msg = format!("{} is cut off by {} px: its clipping parent {} hides part of it", describe(s, i), fmt_px(lost), describe(s, p));
                    let fix = format!("make {} larger or the content smaller", describe(s, p));
                    if let Some(d) = c.push(i, "clipped", Severity::Error, r, msg, fix, Some(lost)) {
                        d.tag = format!("clipped {}px", fmt_px(lost));
                    }
                }
            }
            continue;
        }
        let amount = hx.max(hy);
        let axis = if hx >= hy { "horizontally" } else { "vertically" };
        let (need, mut have) = if hx >= hy { (r.w, pc.w) } else { (r.h, pc.h) };
        let main_axis = (pn.el.dir == Dir::Row && hx >= hy) || (pn.el.dir == Dir::Col && hy > hx);
        if main_axis && !pn.el.wrap {
            let flow: Vec<usize> = pn.children.iter().copied().filter(|&k| s.visible(k) && !s.nodes[k].el.abs).collect();
            let others: f32 = flow.iter().filter(|&&k| k != i).map(|&k| if pn.el.dir == Dir::Row { s.nodes[k].rect.w } else { s.nodes[k].rect.h }).sum();
            let gaps = pn.el.gap * (flow.len().saturating_sub(1)) as f32;
            have = (have - others - gaps).max(0.0);
        }
        let mut msg = format!(
            "{} overflows {} by {} px {} (needs {} px, has {} px)",
            describe(s, i),
            describe(s, p),
            fmt_px(amount),
            axis,
            fmt_px(need),
            fmt_px(have)
        );
        if !screen.contains(&r, 0.5) {
            let past = (r.right() - screen.right()).max(-r.x).max(r.bottom() - screen.bottom()).max(-r.y);
            if past > 0.5 {
                msg.push_str(&format!(" and runs {} px past the screen edge", fmt_px(past)));
                c.reported.insert((i, "outside"));
            }
        }
        let fix = if hx >= hy {
            match pn.el.w {
                SizeSpec::Fixed(w) => format!("set w={} on {} (now {}), or shorten the content", fmt_px(grid_up(w + hx, s.grid)), describe(s, p), fmt_px(w)),
                _ => "make the content narrower, let the text wrap (w=fill), or remove fixed widths inside".to_string(),
            }
        } else {
            match pn.el.h {
                SizeSpec::Fixed(h) => format!("set h={} on {} (now {}) or use h=hug", fmt_px(grid_up(h + hy, s.grid)), describe(s, p), fmt_px(h)),
                _ => "reduce the content height or let the parent grow (h=hug)".to_string(),
            }
        };
        let sev = Severity::Error;
        if let Some(d) = c.push(i, "overflow", sev, r, msg, fix, Some(amount)) {
            d.tag = format!("overflow +{}px", fmt_px(amount));
        }
    }
    for i in 1..s.nodes.len() {
        let n = &s.nodes[i];
        if !matches!(n.el.kind, Kind::Text | Kind::Icon) || !s.visible(i) || !has_content(s, i) {
            continue;
        }
        if c.reported.contains(&(i, "overflow")) || c.reported.contains(&(i, "clipped")) {
            continue;
        }
        let Some(cl) = n.clip else { continue };
        let r = if n.el.kind == Kind::Text { ink(s, i) } else { n.rect };
        let lost_x = (cl.x - r.x).max(0.0) + (r.right() - cl.right()).max(0.0);
        let lost_y = (cl.y - r.y).max(0.0) + (r.bottom() - cl.bottom()).max(0.0);
        let lost = lost_x.max(lost_y).min(if lost_x >= lost_y { r.w } else { r.h });
        if lost <= 0.5 {
            continue;
        }
        let by = s.ancestors(i).into_iter().find(|&a| s.nodes[a].el.clip && !s.nodes[a].rect.contains(&r, 0.5)).unwrap_or(n.parent.unwrap_or(0));
        let msg = format!("{} is cut off by {} px: {} clips it", describe(s, i), fmt_px(lost), describe(s, by));
        let fix = format!("make {} larger, the content smaller, or remove clip=true", describe(s, by));
        if let Some(d) = c.push(i, "clipped", Severity::Error, r, msg, fix, Some(lost)) {
            d.tag = format!("clipped {}px", fmt_px(lost));
        }
    }
}

fn check_truncated(c: &mut Ctx) {
    let s = c.s;
    for i in 0..s.nodes.len() {
        let n = &s.nodes[i];
        if n.el.kind != Kind::Text || !s.visible(i) {
            continue;
        }
        let Some(t) = &n.text else { continue };
        if t.truncated {
            let shown = t.lines.len();
            let msg = format!("{} is cut to {} line{} with an ellipsis; the full text needs {} lines", describe(s, i), shown, if shown == 1 { "" } else { "s" }, t.needed_lines);
            let fix = format!("shorten the text, widen it, or raise maxlines to {}", t.needed_lines);
            let extra = (t.needed_lines - shown) as f32 * t.line_height;
            if let Some(d) = c.push(i, "truncated", Severity::Warning, n.rect, msg, fix, Some(extra)) {
                d.tag = format!("truncated {}/{} lines", shown, t.needed_lines);
            }
        }
    }
}

fn lca(s: &Scene, a: usize, b: usize) -> Option<usize> {
    let anc: HashSet<usize> = s.ancestors(a).into_iter().collect();
    s.ancestors(b).into_iter().find(|x| anc.contains(x))
}

fn overlap_allowed(s: &Scene, i: usize, stop: Option<usize>) -> bool {
    let mut cur = Some(i);
    while let Some(c) = cur {
        if Some(c) == stop {
            break;
        }
        if s.nodes[c].el.overlap_ok {
            return true;
        }
        cur = s.nodes[c].parent;
    }
    false
}

fn visible_band(s: &Scene, i: usize) -> Vec<Rect> {
    let rects = if s.nodes[i].el.kind == Kind::Text { text_band(s, i) } else { vec![s.nodes[i].rect] };
    match s.nodes[i].clip {
        Some(cl) => rects.iter().filter_map(|r| r.intersect(&cl)).collect(),
        None => rects,
    }
}

fn content_hit(s: &Scene, i: usize, x: Rect) -> Option<usize> {
    (i..s.nodes.len()).take_while(|&j| j == i || s.is_ancestor(i, j)).find(|&j| {
        matches!(s.nodes[j].el.kind, Kind::Text | Kind::Icon)
            && s.visible(j)
            && has_content(s, j)
            && visible_band(s, j).iter().any(|r| r.intersect(&x).map(|k| k.w > 1.0 && k.h > 1.0).unwrap_or(false))
    })
}

fn check_overlap(c: &mut Ctx) {
    let s = c.s;
    let mut pairs: HashSet<(usize, usize)> = HashSet::new();
    let mut found: Vec<(usize, usize, Rect)> = Vec::new();
    let mut layered: Vec<(usize, Vec<usize>, Rect)> = Vec::new();
    for p in 0..s.nodes.len() {
        let pn = &s.nodes[p];
        if pn.el.dir == Dir::Stack || !s.visible(p) {
            continue;
        }
        let kids: Vec<usize> = pn.children.iter().copied().filter(|&k| s.visible(k)).collect();
        for (ai, &a) in kids.iter().enumerate() {
            for &b in &kids[ai + 1..] {
                if overlap_allowed(s, a, None) || overlap_allowed(s, b, None) {
                    continue;
                }
                let (na, nb) = (&s.nodes[a], &s.nodes[b]);
                let Some(x) = na.rect.intersect(&nb.rect) else { continue };
                if x.w <= 0.5 || x.h <= 0.5 {
                    continue;
                }
                if na.el.abs || nb.el.abs {
                    if !has_content(s, a) || !has_content(s, b) {
                        continue;
                    }
                    let parea = pn.rect.area().max(1.0);
                    if na.rect.area() >= 0.9 * parea || nb.rect.area() >= 0.9 * parea {
                        continue;
                    }
                    let (layer, under) = if nb.el.abs { (b, a) } else { (a, b) };
                    let Some(hit) = content_hit(s, under, x).or_else(|| content_hit(s, layer, x).map(|_| under)) else { continue };
                    let under = hit;
                    pairs.insert((a, b));
                    match layered.iter_mut().find(|e| e.0 == layer) {
                        Some(e) => {
                            e.1.push(under);
                            e.2 = e.2.union(&x);
                        }
                        None => layered.push((layer, vec![under], x)),
                    }
                    continue;
                }
                pairs.insert((a, b));
                found.push((a, b, x));
            }
        }
    }
    let leaves: Vec<usize> = (0..s.nodes.len())
        .filter(|&i| matches!(s.nodes[i].el.kind, Kind::Text | Kind::Icon) && s.visible(i) && has_content(s, i))
        .collect();
    for (ai, &a) in leaves.iter().enumerate() {
        for &b in &leaves[ai + 1..] {
            if s.is_ancestor(a, b) || s.is_ancestor(b, a) {
                continue;
            }
            let both_text = s.nodes[a].el.kind == Kind::Text && s.nodes[b].el.kind == Kind::Text;
            let l = lca(s, a, b);
            if let Some(l) = l {
                if s.nodes[l].el.dir == Dir::Stack && !both_text {
                    continue;
                }
            }
            if overlap_allowed(s, a, None) || overlap_allowed(s, b, None) {
                continue;
            }
            let ra = visible_band(s, a);
            let rb = visible_band(s, b);
            let mut hit: Option<Rect> = None;
            for x in &ra {
                for y in &rb {
                    if let Some(i) = x.intersect(y) {
                        if i.w > 1.0 && i.h > 1.0 {
                            hit = Some(match hit {
                                Some(h) => h.union(&i),
                                None => i,
                            });
                        }
                    }
                }
            }
            if let Some(h) = hit {
                let covered = pairs.iter().any(|&(x, y)| {
                    (x == a || s.is_ancestor(x, a)) && (y == b || s.is_ancestor(y, b)) || (x == b || s.is_ancestor(x, b)) && (y == a || s.is_ancestor(y, a))
                });
                if !covered {
                    pairs.insert((a, b));
                    found.push((a, b, h));
                }
            }
        }
    }
    for (layer, unders, x) in layered {
        if s.ignored(layer, "overlap") || unders.iter().any(|&u| s.ignored(u, "overlap")) {
            continue;
        }
        let names: Vec<String> = unders.iter().take(3).map(|&u| describe(s, u)).collect();
        let more = if unders.len() > 3 { format!(" and {} more", unders.len() - 3) } else { String::new() };
        let msg = format!("{} covers {}{} ({}x{} px)", describe(s, layer), names.join(" and "), more, fmt_px(x.w), fmt_px(x.h));
        let fix = "move the absolutely positioned layer (x/y), put deliberate layering in a stack, or mark it overlap=ok".to_string();
        let other = s.nodes[unders[0]].path.clone();
        if let Some(d) = c.push(layer, "overlap", Severity::Error, x, msg, fix, Some(x.w.min(x.h))) {
            d.other = Some(other);
            d.tag = format!("overlap {}x{}", fmt_px(x.w), fmt_px(x.h));
        }
    }
    for (a, b, x) in found {
        if s.ignored(a, "overlap") || s.ignored(b, "overlap") {
            continue;
        }
        let (na, nb) = (&s.nodes[a], &s.nodes[b]);
        let fix = if na.el.abs || nb.el.abs {
            "move the absolutely positioned layer (x/y), put deliberate layering in a stack, or mark it overlap=ok".to_string()
        } else {
            "the overlap comes from content spilling out of its box; fix the overflow first or add spacing".to_string()
        };
        let msg = format!("{} overlaps {} by {}x{} px", describe(s, a), describe(s, b), fmt_px(x.w), fmt_px(x.h));
        let other = nb.path.clone();
        let mut key_node = a;
        if c.reported.contains(&(a, "overlap")) {
            key_node = b;
        }
        if let Some(d) = c.push(key_node, "overlap", Severity::Error, x, msg, fix, Some(x.w.min(x.h))) {
            d.other = Some(if key_node == a { other } else { na.path.clone() });
            d.tag = format!("overlap {}x{}", fmt_px(x.w), fmt_px(x.h));
        }
    }
}

fn pixel(bg: &Pixmap, x: u32, y: u32) -> Color {
    match bg.pixel(x, y) {
        Some(p) => {
            let c = p.demultiply();
            Color::rgba8(c.red(), c.green(), c.blue(), c.alpha()).over(Color::WHITE)
        }
        None => Color::WHITE,
    }
}

fn suggest_color(fg: Color, bg: Color, needed: f32) -> Option<Color> {
    let toward = if bg.luminance() > 0.18 { Color::BLACK } else { Color::WHITE };
    for step in 1..=50 {
        let t = step as f32 / 50.0;
        let c = Color { r: fg.r + (toward.r - fg.r) * t, g: fg.g + (toward.g - fg.g) * t, b: fg.b + (toward.b - fg.b) * t, a: 1.0 };
        let q = Color::rgba8((c.r * 255.0).round() as u8, (c.g * 255.0).round() as u8, (c.b * 255.0).round() as u8, 255);
        if q.contrast(bg) >= needed + 0.05 {
            return Some(q);
        }
    }
    None
}

fn sample_contrast(bg: &Pixmap, rects: &[Rect], fg: Color, clip: Option<Rect>, skip: &[Rect]) -> Option<(f32, Color)> {
    let mut ratios: Vec<(f32, Color)> = Vec::new();
    let (w, h) = (bg.width() as f32, bg.height() as f32);
    for r in rects {
        let r = match clip {
            Some(c) => match r.intersect(&c) {
                Some(x) => x,
                None => continue,
            },
            None => *r,
        };
        let nx = ((r.w / 2.0).ceil() as usize).clamp(1, 120);
        let ny = ((r.h / 2.0).ceil() as usize).clamp(1, 24);
        for iy in 0..ny {
            for ix in 0..nx {
                let x = r.x + (ix as f32 + 0.5) * r.w / nx as f32;
                let y = r.y + (iy as f32 + 0.5) * r.h / ny as f32;
                if x < 0.0 || y < 0.0 || x >= w || y >= h {
                    continue;
                }
                if skip.iter().any(|k| x >= k.x && x < k.right() && y >= k.y && y < k.bottom()) {
                    continue;
                }
                let b = pixel(bg, x as u32, y as u32);
                let f = fg.over(b);
                ratios.push((f.contrast(b), b));
            }
        }
    }
    if ratios.is_empty() {
        return None;
    }
    ratios.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let idx = ((ratios.len() as f32) * 0.1).floor() as usize;
    Some(ratios[idx.min(ratios.len() - 1)])
}

fn covered_later(s: &Scene, i: usize, ink: Rect) -> bool {
    if ink.area() <= 0.0 {
        return false;
    }
    for j in (i + 1)..s.nodes.len() {
        if s.is_ancestor(i, j) || !s.visible(j) {
            continue;
        }
        let n = &s.nodes[j];
        let opaque = paint_used(&n.el.fill) || (n.el.kind == Kind::Image && n.image.is_some());
        if !opaque {
            continue;
        }
        let r = match n.clip {
            Some(cl) => match n.rect.intersect(&cl) {
                Some(x) => x,
                None => continue,
            },
            None => n.rect,
        };
        if let Some(x) = r.intersect(&ink) {
            if x.area() >= ink.area() * 0.9 {
                return true;
            }
        }
    }
    false
}

fn check_contrast(c: &mut Ctx, bg: &Pixmap) -> usize {
    let s = c.s;
    let mut checked = 0;
    for i in 0..s.nodes.len() {
        let n = &s.nodes[i];
        if !s.visible(i) || !matches!(n.el.kind, Kind::Text | Kind::Icon) {
            continue;
        }
        if n.el.kind == Kind::Text && n.el.text.as_deref().map(|t| t.trim().is_empty()).unwrap_or(true) {
            continue;
        }
        let fg = n.el.color.with_alpha(n.opacity);
        if covered_later(s, i, if n.el.kind == Kind::Text { ink(s, i) } else { n.rect }) {
            continue;
        }
        let rects = if n.el.kind == Kind::Text { text_band(s, i) } else { vec![n.rect] };
        let mut clip = match n.clip {
            Some(cl) => cl.intersect(&Rect::new(0.0, 0.0, s.w, s.h)),
            None => Some(Rect::new(0.0, 0.0, s.w, s.h)),
        };
        if let (Some(p), Some(cl)) = (n.parent, clip) {
            clip = cl.intersect(&s.nodes[p].rect);
        }
        let skip: Vec<Rect> = c
            .out
            .iter()
            .filter(|d| d.check == "overlap")
            .flat_map(|d| [Some(d.path.as_str()), d.other.as_deref()])
            .flatten()
            .filter_map(|p| s.find(p))
            .filter(|&o| o > i && !s.is_ancestor(i, o) && !s.is_ancestor(o, i))
            .map(|o| s.nodes[o].rect)
            .collect();
        let Some((ratio, bgc)) = sample_contrast(bg, &rects, fg, clip, &skip) else { continue };
        if n.el.kind == Kind::Text {
            checked += 1;
        }
        let large = n.el.font_size >= 24.0 || (n.el.font_size >= 18.66 && n.el.weight >= 700.0);
        let (needed, sev, what) = if n.el.kind == Kind::Icon {
            (3.0, Severity::Warning, "icon")
        } else if large {
            (3.0, Severity::Error, "large text")
        } else {
            (4.5, Severity::Error, "text")
        };
        if ratio + 0.005 < needed {
            let shown = (ratio * 10.0).floor() / 10.0;
            let msg = format!(
                "{} has contrast {:.1}:1 where {}:1 is needed ({} {} on {})",
                describe(s, i),
                shown,
                if needed == 4.5 { "4.5".to_string() } else { "3".to_string() },
                what,
                n.el.color.hex(),
                bgc.hex()
            );
            let fix = match suggest_color(n.el.color.with_alpha(1.0), bgc, needed) {
                Some(sc) => format!("color={} gives {:.1}:1", sc.hex(), sc.contrast(bgc)),
                None => "change the text or background colour".into(),
            };
            let r = if n.el.kind == Kind::Text { ink(s, i) } else { n.rect };
            if let Some(d) = c.push(i, "contrast", sev, r, msg, fix, None) {
                d.ratio = Some(ratio);
                d.needed = Some(needed);
                d.tag = format!("contrast {:.1}:1 < {}:1", shown, if needed == 4.5 { "4.5" } else { "3" });
            }
        }
    }
    checked
}

fn check_targets(c: &mut Ctx) {
    let s = c.s;
    let t = s.target;
    for i in 0..s.nodes.len() {
        let n = &s.nodes[i];
        if !s.visible(i) || !n.el.is_interactive() {
            continue;
        }
        let r = n.rect;
        if r.w + 0.5 < t || r.h + 0.5 < t {
            let short = (t - r.w).max(t - r.h);
            let msg = format!("{} is {}x{} px; touch targets need at least {}x{} px", describe(s, i), fmt_px(r.w), fmt_px(r.h), fmt_px(t), fmt_px(t));
            let mut parts = Vec::new();
            if r.w + 0.5 < t {
                parts.push(format!("w={}", fmt_px(t)));
            }
            if r.h + 0.5 < t {
                parts.push(format!("h={}", fmt_px(t)));
            }
            let fix = format!("set {} (or minw/minh) on it", parts.join(" "));
            if let Some(d) = c.push(i, "touch-target", Severity::Error, r, msg, fix, Some(short)) {
                d.tag = format!("target {}x{} < {}", fmt_px(r.w), fmt_px(r.h), fmt_px(t));
            }
        }
    }
}

fn check_grid(c: &mut Ctx) {
    let s = c.s;
    let g = s.grid;
    if g <= 1.0 {
        return;
    }
    let mut seen: HashSet<(usize, String, i64)> = HashSet::new();
    for i in 1..s.nodes.len() {
        let n = &s.nodes[i];
        let mut bad: Vec<(String, f32)> = Vec::new();
        for (k, v) in &n.el.authored {
            let a = v.abs();
            if a <= 2.0 {
                continue;
            }
            let screen_side = matches!(k.as_str(), "w" | "minw" | "maxw") && (a - s.w).abs() < 0.01 || matches!(k.as_str(), "h" | "minh" | "maxh") && (a - s.h).abs() < 0.01;
            if screen_side {
                continue;
            }
            let rem = a % g;
            if rem > 0.01 && g - rem > 0.01 {
                if !seen.insert((n.el.line, k.clone(), (v * 100.0) as i64)) {
                    continue;
                }
                if !bad.iter().any(|(bk, bv)| bk == k && bv == v) {
                    bad.push((k.clone(), *v));
                }
            }
        }
        if bad.is_empty() {
            continue;
        }
        let mut seen_kv = HashSet::new();
        bad.retain(|(k, v)| seen_kv.insert((k.clone(), (*v * 100.0) as i64)));
        let list = bad.iter().map(|(k, v)| format!("{}={}", k, fmt_px(*v))).collect::<Vec<_>>().join(", ");
        let fixes = bad
            .iter()
            .map(|(k, v)| {
                let lo = (v / g).floor() * g;
                let hi = lo + g;
                let near = if (v - lo).abs() <= (hi - v).abs() { lo } else { hi };
                format!("{}={}", k, fmt_px(near))
            })
            .collect::<Vec<_>>()
            .join(" ");
        let msg = format!("{} uses {} off the {} px grid", describe(s, i), list, fmt_px(g));
        let first = bad[0].1;
        if let Some(d) = c.push(i, "off-grid", Severity::Warning, n.rect, msg, format!("use {}", fixes), Some(first % g)) {
            d.tag = format!("off-grid {}", list);
        }
    }
}

fn near_miss(v: f32, mode: f32) -> bool {
    let d = (v - mode).abs();
    d > 0.5 && d <= (0.34 * mode).max(4.0)
}

fn mode_of(vals: &[f32]) -> Option<(f32, usize)> {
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

fn signature(s: &Scene, i: usize) -> String {
    let n = &s.nodes[i];
    let kids: Vec<String> = n.children.iter().map(|&k| s.nodes[k].el.kind.as_str().to_string()).collect();
    format!("{}:{:?}:{}:h{}", n.el.kind.as_str(), n.el.dir, kids.join(","), (n.rect.h - n.el.pad[0] - n.el.pad[2]).round())
}

type PropFn = fn(&crate::model::El) -> f32;

const SPACING_PROPS: [(&str, PropFn); 6] = [
    ("padding-top", |e| e.pad[0]),
    ("padding-right", |e| e.pad[1]),
    ("padding-bottom", |e| e.pad[2]),
    ("padding-left", |e| e.pad[3]),
    ("gap", |e| e.gap),
    ("radius", |e| e.radius[0].min(999.0)),
];

fn compare_group(c: &mut Ctx, g: &[usize], what: &str) {
    let s = c.s;
    for (pname, f) in SPACING_PROPS.iter() {
        let vals: Vec<f32> = g.iter().map(|&k| f(&s.nodes[k].el)).collect();
        let Some((mode, cnt)) = mode_of(&vals) else { continue };
        if cnt < 2 {
            continue;
        }
        for (&k, &v) in g.iter().zip(vals.iter()) {
            if (v - mode).abs() > 0.5 {
                let msg = format!("{} uses {} {} px where {} {} use {} px", describe(s, k), pname, fmt_px(v), cnt, what, fmt_px(mode));
                let key = match *pname {
                    "gap" => "gap".to_string(),
                    "radius" => "radius".to_string(),
                    other => format!("p{}", &other[8..9]),
                };
                let fix = format!("set {}={} to match", key, fmt_px(mode));
                if let Some(d) = c.push(k, "spacing", Severity::Warning, s.nodes[k].rect, msg, fix, Some((v - mode).abs())) {
                    d.tag = format!("{} {} vs {}", pname, fmt_px(v), fmt_px(mode));
                }
            }
        }
    }
}

fn check_spacing(c: &mut Ctx) {
    let s = c.s;
    for p in 0..s.nodes.len() {
        let pn = &s.nodes[p];
        if !s.visible(p) || !matches!(pn.el.kind, Kind::Frame | Kind::Screen) {
            continue;
        }
        if pn.el.dir != Dir::Stack && !pn.el.wrap && matches!(pn.el.justify, Justify::Start | Justify::Center | Justify::End) {
            let row = pn.el.dir == Dir::Row;
            let kids: Vec<usize> = pn.children.iter().copied().filter(|&k| s.visible(k) && !s.nodes[k].el.abs && !is_spacer(s, k)).collect();
            if kids.len() >= 3 {
                let mut gaps = Vec::new();
                for w in kids.windows(2) {
                    let (a, b) = (s.nodes[w[0]].rect, s.nodes[w[1]].rect);
                    let g = if row { b.x - a.right() } else { b.y - a.bottom() };
                    gaps.push((g, w[0], w[1]));
                }
                let vals: Vec<f32> = gaps.iter().map(|g| g.0).collect();
                if let Some((mode, cnt)) = mode_of(&vals) {
                    if cnt >= 2 {
                        for &(g, a, b) in &gaps {
                            if near_miss(g, mode) {
                                let (ra, rb) = (s.nodes[a].rect, s.nodes[b].rect);
                                let r = if row {
                                    Rect::new(ra.right().min(rb.x), ra.y.min(rb.y), (rb.x - ra.right()).abs().max(1.0), ra.h.max(rb.h))
                                } else {
                                    Rect::new(ra.x.min(rb.x), ra.bottom().min(rb.y), ra.w.max(rb.w), (rb.y - ra.bottom()).abs().max(1.0))
                                };
                                let msg = format!(
                                    "gap between {} and {} is {} px; the other gaps here are {} px",
                                    describe(s, a),
                                    describe(s, b),
                                    fmt_px(g),
                                    fmt_px(mode)
                                );
                                let fix = format!("use one spacing value ({} px): set gap={} on {} and drop the spacers", fmt_px(mode), fmt_px(mode), describe(s, p));
                                if let Some(d) = c.push(b, "spacing", Severity::Warning, r, msg, fix, Some((g - mode).abs())) {
                                    d.tag = format!("gap {} vs {}", fmt_px(g), fmt_px(mode));
                                }
                            }
                        }
                    }
                }
            }
        }
        let abs_kids: Vec<usize> = pn.children.iter().copied().filter(|&k| s.visible(k) && s.nodes[k].el.abs).collect();
        if abs_kids.len() >= 3 {
            for vertical in [true, false] {
                let mut groups: Vec<Vec<usize>> = Vec::new();
                for &k in &abs_kids {
                    let key = if vertical { s.nodes[k].rect.x } else { s.nodes[k].rect.y };
                    match groups.iter_mut().find(|g| {
                        let o = &s.nodes[g[0]].rect;
                        ((if vertical { o.x } else { o.y }) - key).abs() <= 2.0
                    }) {
                        Some(g) => g.push(k),
                        None => groups.push(vec![k]),
                    }
                }
                for mut g in groups.into_iter().filter(|g| g.len() >= 3) {
                    g.sort_by(|a, b| {
                        let (ra, rb) = (s.nodes[*a].rect, s.nodes[*b].rect);
                        if vertical { ra.y.partial_cmp(&rb.y).unwrap() } else { ra.x.partial_cmp(&rb.x).unwrap() }
                    });
                    let gaps: Vec<(f32, usize, usize)> = g
                        .windows(2)
                        .map(|w| {
                            let (a, b) = (s.nodes[w[0]].rect, s.nodes[w[1]].rect);
                            (if vertical { b.y - a.bottom() } else { b.x - a.right() }, w[0], w[1])
                        })
                        .collect();
                    let vals: Vec<f32> = gaps.iter().map(|x| x.0).collect();
                    if let Some((mode, cnt)) = mode_of(&vals) {
                        if cnt < 2 {
                            continue;
                        }
                        for &(gv, a, b) in &gaps {
                            if near_miss(gv, mode) {
                                let msg = format!("gap between {} and {} is {} px; the other gaps here are {} px", describe(s, a), describe(s, b), fmt_px(gv), fmt_px(mode));
                                let fix = format!("move {} by {} px, or replace the absolute positions with a col/row and gap={}", describe(s, b), fmt_px(mode - gv), fmt_px(mode));
                                let r = s.nodes[a].rect.union(&s.nodes[b].rect);
                                if let Some(d) = c.push(b, "spacing", Severity::Warning, r, msg, fix, Some((gv - mode).abs())) {
                                    d.tag = format!("gap {} vs {}", fmt_px(gv), fmt_px(mode));
                                }
                            }
                        }
                    }
                }
            }
        }
        let kids: Vec<usize> = pn.children.iter().copied().filter(|&k| s.visible(k) && matches!(s.nodes[k].el.kind, Kind::Frame)).collect();
        let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
        for &k in &kids {
            groups.entry(signature(s, k)).or_default().push(k);
        }
        let mut keys: Vec<String> = groups.keys().cloned().collect();
        keys.sort();
        for key in keys {
            let g = groups[&key].clone();
            if g.len() >= 3 {
                compare_group(c, &g, "matching siblings");
            }
        }
    }
    let mut by_comp: HashMap<String, Vec<usize>> = HashMap::new();
    for i in 0..s.nodes.len() {
        if let Some(name) = &s.nodes[i].el.component {
            if s.visible(i) && s.nodes[i].el.kind == Kind::Frame {
                by_comp.entry(name.clone()).or_default().push(i);
            }
        }
    }
    let mut names: Vec<String> = by_comp.keys().cloned().collect();
    names.sort();
    for name in names {
        let g = by_comp[&name].clone();
        if g.len() >= 3 {
            compare_group(c, &g, &format!("other {} instances", name));
        }
    }
}

fn check_outside(c: &mut Ctx) {
    let s = c.s;
    let screen = Rect::new(0.0, 0.0, s.w, s.h);
    let mut flagged: HashSet<usize> = HashSet::new();
    for i in 1..s.nodes.len() {
        if !s.visible(i) {
            continue;
        }
        if s.ancestors(i).iter().any(|a| flagged.contains(a)) {
            continue;
        }
        let n = &s.nodes[i];
        if is_spacer(s, i) {
            continue;
        }
        let r = if n.el.kind == Kind::Text { ink(s, i) } else { n.rect };
        let r = match n.clip {
            Some(cl) => match r.intersect(&cl) {
                Some(x) => x,
                None => continue,
            },
            None => r,
        };
        let left = -r.x;
        let right = r.right() - screen.right();
        let top = -r.y;
        let bottom = r.bottom() - screen.bottom();
        let worst = left.max(right).max(top).max(bottom);
        if worst <= 0.5 {
            continue;
        }
        flagged.insert(i);
        if c.reported.contains(&(i, "outside")) {
            continue;
        }
        let side = if worst == right {
            "right"
        } else if worst == left {
            "left"
        } else if worst == bottom {
            "bottom"
        } else {
            "top"
        };
        let msg = format!("{} extends {} px past the {} edge of the {}x{} screen", describe(s, i), fmt_px(worst), side, fmt_px(s.w), fmt_px(s.h));
        let fix = if n.el.abs {
            "move it inside the screen (x/y/right/bottom)".to_string()
        } else if side == "bottom" {
            "reduce content height, or use h=hug on the screen for a scrolling page".to_string()
        } else {
            "reduce its width or the widths of its contents".to_string()
        };
        let vis = r.intersect(&screen).map(|_| r).unwrap_or(r);
        if let Some(d) = c.push(i, "outside", Severity::Error, vis, msg, fix, Some(worst)) {
            d.tag = format!("outside +{}px", fmt_px(worst));
        }
    }
}

fn check_alt(c: &mut Ctx) {
    let s = c.s;
    for i in 0..s.nodes.len() {
        let n = &s.nodes[i];
        if !s.visible(i) {
            continue;
        }
        if n.el.kind == Kind::Image {
            if let Some(err) = &n.image_error {
                let msg = format!("{} could not be loaded: {}", describe(s, i), err);
                if let Some(d) = c.push(i, "missing-image", Severity::Error, n.rect, msg, "check the src path (relative to the .up file)".into(), None) {
                    d.tag = "image missing".into();
                }
            }
            if n.el.alt.is_none() && n.el.label.is_none() {
                let msg = format!("{} has no alt text", describe(s, i));
                if let Some(d) = c.push(i, "alt-text", Severity::Error, n.rect, msg, "add alt=\"what the image shows\", or alt=\"\" if it is decorative".into(), None) {
                    d.tag = "no alt".into();
                }
            }
        }
        if n.el.is_interactive() && n.el.label.is_none() && !subtree_has_text(s, i) {
            let msg = format!("{} has no text and no label, so screen readers announce nothing", describe(s, i));
            if let Some(d) = c.push(i, "alt-text", Severity::Error, n.rect, msg, "add label=\"what it does\"".into(), None) {
                d.tag = "no label".into();
            }
        }
    }
}

pub fn background_pixmap(scene: &Scene, engine: &TextEngine) -> Pixmap {
    render(scene, engine, RenderOpts { scale: 1.0, hide_text: true, hide_icons: true })
}

pub fn run(scene: &Scene, engine: &TextEngine, only: Option<&[String]>) -> Report {
    let mut c = Ctx { s: scene, out: Vec::new(), reported: HashSet::new() };
    let want = |name: &str| only.map(|o| o.iter().any(|x| x == name)).unwrap_or(true);
    if want("syntax") {
        check_syntax(&mut c);
        check_glyphs(&mut c, engine);
    }
    if want("overflow") || want("clipped") {
        check_overflow(&mut c);
    }
    if want("truncated") {
        check_truncated(&mut c);
    }
    if want("overlap") {
        check_overlap(&mut c);
    }
    let mut texts = 0;
    if want("contrast") {
        let bg = background_pixmap(scene, engine);
        texts = check_contrast(&mut c, &bg);
    }
    if want("touch-target") {
        check_targets(&mut c);
    }
    if want("off-grid") {
        check_grid(&mut c);
    }
    if want("spacing") {
        check_spacing(&mut c);
    }
    if want("outside") {
        check_outside(&mut c);
    }
    if want("alt-text") || want("missing-image") {
        check_alt(&mut c);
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

pub fn content_rects(s: &Scene) -> Vec<Rect> {
    (0..s.nodes.len())
        .filter(|&i| s.visible(i) && matches!(s.nodes[i].el.kind, Kind::Text | Kind::Icon) && has_content(s, i))
        .flat_map(|i| visible_band(s, i))
        .collect()
}

pub fn draw_overlay(pm: &mut Pixmap, report: &Report, engine: &TextEngine, scale: f32, avoid: &[Rect]) {
    let red = Color::rgba8(0xE1, 0x1D, 0x48, 255);
    let amber = Color::rgba8(0xD9, 0x77, 0x06, 255);
    let green = Color::rgba8(0x05, 0x96, 0x69, 255);
    let w = pm.width() as f32 / scale;
    let h = pm.height() as f32 / scale;
    let mut placed: Vec<Rect> = Vec::new();
    for d in report.defects.iter().rev() {
        if d.rect.w <= 0.0 && d.rect.h <= 0.0 {
            continue;
        }
        let col = if d.severity == Severity::Error { red } else { amber };
        let tint = if d.rect.area() > w * h * 0.25 { 0.0 } else { 0.12 };
        outline_rect(pm, d.rect, col, tint, 2.0, scale, d.severity == Severity::Warning);
    }
    let all_rects: Vec<Rect> = report.defects.iter().map(|d| d.rect).collect();
    for d in report.defects.iter() {
        if d.rect.w <= 0.0 && d.rect.h <= 0.0 {
            continue;
        }
        let col = if d.severity == Severity::Error { red } else { amber };
        let label = format!("{} {}", d.id, d.tag);
        let spec = crate::text::TextSpec { text: label.clone(), size: 11.0, weight: 600.0, tracking: 0.0, line_height: 16.0, upper: false };
        let lw = engine.layout(&spec, None, None).width + 10.0;
        let r = d.rect;
        let cands = [
            (r.x, r.y - 18.0),
            (r.x, r.bottom() + 2.0),
            (r.right() - lw, r.y - 18.0),
            (r.right() - lw, r.bottom() + 2.0),
            (r.right() + 4.0, r.y),
            (r.x - lw - 4.0, r.y),
            (r.x + 2.0, r.y + 2.0),
        ];
        let mut best: Option<(f32, f32, f32)> = None;
        for (k, (cx, cy)) in cands.iter().enumerate() {
            let x = cx.max(2.0).min(w - lw - 2.0).max(0.0);
            let y = cy.max(2.0).min(h - 18.0).max(0.0);
            let cand = Rect::new(x, y, lw, 16.0);
            let mut score = k as f32 * 0.5;
            for p in &placed {
                if let Some(i) = p.intersect(&cand) {
                    score += 1000.0 + i.area() * 10.0;
                }
            }
            for o in &all_rects {
                if let Some(i) = o.intersect(&cand) {
                    score += i.area();
                }
            }
            for o in avoid {
                if let Some(i) = o.intersect(&cand) {
                    score += i.area() * 0.6;
                }
            }
            if best.map(|b| score < b.0).unwrap_or(true) {
                best = Some((score, x, y));
            }
        }
        let (_, mut x, mut y) = best.unwrap_or((0.0, r.x, r.y));
        for _ in 0..40 {
            let cand = Rect::new(x, y, lw, 16.0);
            if placed.iter().any(|p| p.intersect(&cand).is_some()) {
                y += 17.0;
                if y + 16.0 > h {
                    y = 2.0;
                    x = (x + 40.0).min(w - lw - 2.0).max(0.0);
                }
            } else {
                break;
            }
        }
        let rr = draw_label(pm, engine, &label, x, y, col, scale);
        placed.push(rr);
    }
    let summary = if report.errors() + report.warnings() == 0 {
        ("All checks pass".to_string(), green)
    } else {
        (
            format!("{} error{}, {} warning{}", report.errors(), if report.errors() == 1 { "" } else { "s" }, report.warnings(), if report.warnings() == 1 { "" } else { "s" }),
            if report.errors() > 0 { red } else { amber },
        )
    };
    let spec = crate::text::TextSpec { text: summary.0.clone(), size: 11.0, weight: 600.0, tracking: 0.0, line_height: 16.0, upper: false };
    let lw = engine.layout(&spec, None, None).width + 10.0;
    if report.errors() + report.warnings() == 0 {
        outline_rect(pm, Rect::new(1.0, 1.0, w - 2.0, h - 2.0), green, 0.0, 2.0, scale, false);
    }
    draw_label(pm, engine, &summary.0, w - lw - 6.0, h - 22.0, summary.1, scale);
}

pub fn paint_used(p: &Option<Paint>) -> bool {
    p.as_ref().map(|x| x.is_visible()).unwrap_or(false)
}

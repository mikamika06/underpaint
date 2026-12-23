use crate::ast::{Doc, Node};
use crate::checks::Report;
use crate::doc::child_segs;
use crate::layout::{Rect, Scene};
use crate::value::fmt_px;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use tiny_skia::{Pixmap, PixmapPaint, Transform};

#[derive(Debug, Clone)]
pub struct Change {
    pub path: String,
    pub kind: &'static str,
    pub detail: String,
    pub before: Option<Rect>,
    pub after: Option<Rect>,
}

#[derive(Debug, Clone)]
pub struct DiffResult {
    pub changes: Vec<Change>,
    pub fixed: Vec<String>,
    pub introduced: Vec<String>,
    pub changed_pixels: usize,
    pub total_pixels: usize,
    pub bbox: Option<Rect>,
}

fn style_sig(n: &crate::layout::SNode) -> String {
    let e = &n.el;
    format!(
        "{:?}|{}|{:?}|{}|{}|{:?}|{:?}|{}|{:?}|{}",
        e.fill,
        e.color.hex(),
        e.stroke.map(|(w, c)| (w, c.hex())),
        e.font_size,
        e.weight,
        e.radius,
        e.shadows.len(),
        e.opacity,
        e.icon,
        e.visible
    )
}

pub fn diff_scenes(a: &Scene, b: &Scene, ra: &Report, rb: &Report) -> DiffResult {
    let mut changes = Vec::new();
    let ma: HashMap<&str, usize> = a.nodes.iter().enumerate().map(|(i, n)| (n.path.as_str(), i)).collect();
    let mb: HashMap<&str, usize> = b.nodes.iter().enumerate().map(|(i, n)| (n.path.as_str(), i)).collect();
    for (i, n) in a.nodes.iter().enumerate() {
        let _ = i;
        match mb.get(n.path.as_str()) {
            None => changes.push(Change { path: n.path.clone(), kind: "removed", detail: format!("{} removed", n.label()), before: Some(n.rect), after: None }),
            Some(&j) => {
                let m = &b.nodes[j];
                let (r0, r1) = (n.rect, m.rect);
                let moved = (r0.x - r1.x).abs() > 0.5 || (r0.y - r1.y).abs() > 0.5;
                let resized = (r0.w - r1.w).abs() > 0.5 || (r0.h - r1.h).abs() > 0.5;
                if moved || resized {
                    let mut parts = Vec::new();
                    if moved {
                        parts.push(format!("moved by ({}, {})", fmt_px(r1.x - r0.x), fmt_px(r1.y - r0.y)));
                    }
                    if resized {
                        parts.push(format!("{}x{} -> {}x{}", fmt_px(r0.w), fmt_px(r0.h), fmt_px(r1.w), fmt_px(r1.h)));
                    }
                    changes.push(Change {
                        path: n.path.clone(),
                        kind: if resized { "resized" } else { "moved" },
                        detail: parts.join(", "),
                        before: Some(r0),
                        after: Some(r1),
                    });
                }
                if n.el.text != m.el.text {
                    changes.push(Change {
                        path: n.path.clone(),
                        kind: "text",
                        detail: format!("{:?} -> {:?}", n.el.text.clone().unwrap_or_default(), m.el.text.clone().unwrap_or_default()),
                        before: Some(r0),
                        after: Some(r1),
                    });
                }
                if style_sig(n) != style_sig(m) {
                    changes.push(Change { path: n.path.clone(), kind: "style", detail: "fill, colour, stroke, type or radius changed".into(), before: Some(r0), after: Some(r1) });
                }
            }
        }
    }
    for n in &b.nodes {
        if !ma.contains_key(n.path.as_str()) {
            changes.push(Change { path: n.path.clone(), kind: "added", detail: format!("{} added", n.label()), before: None, after: Some(n.rect) });
        }
    }
    let key = |d: &crate::checks::Defect| format!("{} {}", d.check, d.path);
    let ka: Vec<String> = ra.defects.iter().map(key).collect();
    let kb: Vec<String> = rb.defects.iter().map(key).collect();
    let fixed = ra.defects.iter().filter(|d| !kb.contains(&key(d))).map(|d| format!("{} {}: {}", d.id, d.check, d.message)).collect();
    let introduced = rb.defects.iter().filter(|d| !ka.contains(&key(d))).map(|d| format!("{} {}: {}", d.id, d.check, d.message)).collect();
    DiffResult { changes, fixed, introduced, changed_pixels: 0, total_pixels: 0, bbox: None }
}

pub fn pixel_diff(pa: &Pixmap, pb: &Pixmap, res: &mut DiffResult, scale: f32) -> Pixmap {
    let w = pa.width().max(pb.width());
    let h = pa.height().max(pb.height());
    let gap = (16.0 * scale) as u32;
    let mut out = Pixmap::new(w * 3 + gap * 2, h).unwrap();
    out.fill(tiny_skia::Color::from_rgba8(0xD4, 0xD4, 0xD8, 255));
    out.draw_pixmap(0, 0, pa.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    out.draw_pixmap((w + gap) as i32, 0, pb.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    let mut d = Pixmap::new(w, h).unwrap();
    let mut changed = 0usize;
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0u32, 0u32);
    {
        let dd = d.data_mut();
        for y in 0..h {
            for x in 0..w {
                let a = pa.pixel(x, y).map(|p| [p.red(), p.green(), p.blue(), p.alpha()]).unwrap_or([0, 0, 0, 0]);
                let b = pb.pixel(x, y).map(|p| [p.red(), p.green(), p.blue(), p.alpha()]).unwrap_or([0, 0, 0, 0]);
                let delta = (0..4).map(|k| (a[k] as i32 - b[k] as i32).abs()).max().unwrap_or(0);
                let o = ((y * w + x) * 4) as usize;
                if delta > 24 {
                    changed += 1;
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x);
                    y1 = y1.max(y);
                    dd[o..o + 4].copy_from_slice(&[0xE1, 0x1D, 0x48, 255]);
                } else {
                    let g = ((b[0] as u32 + b[1] as u32 + b[2] as u32) / 3) as u8;
                    let g = 200u8.saturating_add(g / 5);
                    dd[o..o + 4].copy_from_slice(&[g, g, g, 255]);
                }
            }
        }
    }
    out.draw_pixmap((2 * (w + gap)) as i32, 0, d.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    res.changed_pixels = changed;
    res.total_pixels = (w * h) as usize;
    if changed > 0 {
        res.bbox = Some(Rect::new(x0 as f32 / scale, y0 as f32 / scale, (x1 - x0 + 1) as f32 / scale, (y1 - y0 + 1) as f32 / scale));
    }
    out
}

impl DiffResult {
    pub fn to_json(&self) -> Value {
        let rect = |r: &Option<Rect>| r.map(|r| json!([r.x, r.y, r.w, r.h]));
        json!({
            "changes": self.changes.iter().map(|c| json!({"path": c.path, "kind": c.kind, "detail": c.detail, "before": rect(&c.before), "after": rect(&c.after)})).collect::<Vec<_>>(),
            "defects_fixed": self.fixed,
            "defects_new": self.introduced,
            "changed_pixels": self.changed_pixels,
            "changed_percent": if self.total_pixels > 0 { (self.changed_pixels as f64 * 10000.0 / self.total_pixels as f64).round() / 100.0 } else { 0.0 },
            "changed_bbox": rect(&self.bbox),
        })
    }

    pub fn to_text(&self) -> String {
        let mut o = String::new();
        let pct = if self.total_pixels > 0 { self.changed_pixels as f64 * 100.0 / self.total_pixels as f64 } else { 0.0 };
        o.push_str(&format!("{} node change{}, {:.2}% of pixels changed\n", self.changes.len(), if self.changes.len() == 1 { "" } else { "s" }, pct));
        for c in &self.changes {
            o.push_str(&format!("  {:<8} {}  {}\n", c.kind, c.path, c.detail));
        }
        if !self.fixed.is_empty() {
            o.push_str(&format!("fixed ({}):\n", self.fixed.len()));
            for f in &self.fixed {
                o.push_str(&format!("  - {}\n", f));
            }
        }
        if !self.introduced.is_empty() {
            o.push_str(&format!("new ({}):\n", self.introduced.len()));
            for f in &self.introduced {
                o.push_str(&format!("  + {}\n", f));
            }
        }
        o
    }
}

const SHOWN: usize = 60;

fn short(s: &str) -> String {
    let one = s.replace('\n', " ");
    if one.chars().count() > SHOWN {
        format!("{}...", one.chars().take(SHOWN).collect::<String>())
    } else {
        one
    }
}

fn what(n: &Node) -> String {
    match &n.content {
        Some(c) => format!("{} \"{}\"", n.kind, short(c)),
        None => n.kind.clone(),
    }
}

fn pair_changes(a: &[(String, String)], b: &[(String, String)]) -> Vec<String> {
    let last = |list: &[(String, String)], k: &str| list.iter().rev().find(|(x, _)| x == k).map(|(_, v)| v.clone());
    let mut keys: Vec<&str> = Vec::new();
    for (k, _) in a.iter().chain(b) {
        if !keys.contains(&k.as_str()) {
            keys.push(k);
        }
    }
    keys.iter()
        .filter_map(|k| match (last(a, k), last(b, k)) {
            (Some(x), Some(y)) if x != y => Some(format!("{} {} -> {}", k, short(&x), short(&y))),
            (Some(x), None) => Some(format!("{} removed (was {})", k, short(&x))),
            (None, Some(y)) => Some(format!("{} set to {}", k, short(&y))),
            _ => None,
        })
        .collect()
}

fn count(n: &Node) -> usize {
    1 + n.children.iter().map(count).sum::<usize>()
}

fn signature(n: &Node) -> String {
    let kids: Vec<String> = n.children.iter().map(signature).collect();
    format!("{:?}{:?}{:?}{:?}[{}]", n.kind, n.name, n.content, n.props, kids.join(","))
}

struct Item<'a> {
    node: &'a Node,
    parent: usize,
    path: String,
    kids: Vec<usize>,
    page: bool,
}

struct Tree<'a> {
    items: Vec<Item<'a>>,
}

impl<'a> Tree<'a> {
    fn add(&mut self, node: &'a Node, parent: usize, path: String) -> usize {
        let i = self.items.len();
        self.items.push(Item { node, parent, path: path.clone(), kids: Vec::new(), page: false });
        self.children(i, &node.children, &path);
        i
    }

    fn children(&mut self, parent: usize, list: &'a [Node], prefix: &str) {
        for (n, seg) in list.iter().zip(child_segs(list)) {
            let path = if prefix.is_empty() { seg } else { format!("{}/{}", prefix, seg) };
            let k = self.add(n, parent, path);
            self.items[parent].kids.push(k);
        }
    }
}

type Same = fn(&Node, &Node) -> bool;

fn match_kids(a: &Tree, b: &Tree, pa: usize, pb: usize, to_old: &mut HashMap<usize, usize>, used: &mut HashSet<usize>) {
    let passes: [Same; 6] = [
        |x, y| signature(x) == signature(y),
        |x, y| x.kind == y.kind && x.name.is_some() && x.name == y.name,
        |x, y| x.name == y.name && x.kind == y.kind && x.content.is_some() && x.content == y.content,
        |x, y| x.name == y.name && x.kind == y.kind && x.props == y.props,
        |x, y| x.name == y.name && x.kind == y.kind,
        |x, y| x.name.is_some() && x.name == y.name,
    ];
    for same in passes {
        for &k in &b.items[pb].kids {
            if to_old.contains_key(&k) {
                continue;
            }
            if let Some(&o) = a.items[pa].kids.iter().find(|&&o| !used.contains(&o) && same(a.items[o].node, b.items[k].node)) {
                to_old.insert(k, o);
                used.insert(o);
            }
        }
    }
    for &k in &b.items[pb].kids {
        if let Some(&o) = to_old.get(&k) {
            if a.items[o].parent == pa {
                match_kids(a, b, o, k, to_old, used);
            }
        }
    }
}

fn in_order(seq: &[usize]) -> HashSet<usize> {
    let mut best: Vec<Vec<usize>> = Vec::new();
    for (i, &v) in seq.iter().enumerate() {
        let mut chain = (0..i).filter(|&j| seq[j] < v).map(|j| best[j].clone()).max_by_key(|c| c.len()).unwrap_or_default();
        chain.push(v);
        best.push(chain);
    }
    best.into_iter().max_by_key(|c| c.len()).unwrap_or_default().into_iter().collect()
}

fn tree_changes(a: &Tree, b: &Tree, roots: &[(usize, usize)], out: &mut Vec<String>) {
    let mut to_old: HashMap<usize, usize> = HashMap::new();
    let mut used: HashSet<usize> = HashSet::new();
    for &(o, n) in roots {
        to_old.insert(n, o);
        used.insert(o);
    }
    for &(o, n) in roots {
        match_kids(a, b, o, n, &mut to_old, &mut used);
    }
    loop {
        let mut moved = None;
        'find: for n in 1..b.items.len() {
            if b.items[n].page || to_old.contains_key(&n) || !to_old.contains_key(&b.items[n].parent) && b.items[n].parent != 0 {
                continue;
            }
            let y = b.items[n].node;
            let tests: [Same; 2] = [|x, y| signature(x) == signature(y), |x, y| x.kind == y.kind && x.name.is_some() && x.name == y.name];
            for same in tests {
                if let Some(o) = (1..a.items.len()).find(|&o| !a.items[o].page && !used.contains(&o) && same(a.items[o].node, y)) {
                    moved = Some((o, n));
                    break 'find;
                }
            }
        }
        let Some((o, n)) = moved else { break };
        to_old.insert(n, o);
        used.insert(o);
        match_kids(a, b, o, n, &mut to_old, &mut used);
    }
    let is_root = |n: usize| roots.iter().any(|&(_, r)| r == n);
    for n in 1..b.items.len() {
        let item = &b.items[n];
        if item.page {
            continue;
        }
        match to_old.get(&n) {
            None => {
                if item.parent == 0 || to_old.contains_key(&item.parent) {
                    let inside = count(item.node) - 1;
                    let more = if inside > 0 { format!(" with {} layers inside", inside) } else { String::new() };
                    out.push(format!("{}: added {}{}", item.path, what(item.node), more));
                }
            }
            Some(&o) if !is_root(n) => {
                let (x, y) = (a.items[o].node, item.node);
                if to_old.get(&item.parent) != Some(&a.items[o].parent) {
                    out.push(format!("{}: moved here from {}", item.path, a.items[o].path));
                }
                if x.kind != y.kind {
                    out.push(format!("{}: kind {} -> {}", item.path, x.kind, y.kind));
                }
                if x.name != y.name {
                    out.push(format!("{}: renamed from {}", item.path, a.items[o].path));
                }
                if x.content != y.content {
                    let show = |c: &Option<String>| c.as_deref().map(|c| format!("\"{}\"", short(c))).unwrap_or_else(|| "none".into());
                    out.push(format!("{}: text {} -> {}", item.path, show(&x.content), show(&y.content)));
                }
                let props = pair_changes(&x.props, &y.props);
                if !props.is_empty() {
                    out.push(format!("{}: {}", item.path, props.join(", ")));
                }
                if x.comments != y.comments || x.trailing != y.trailing {
                    out.push(format!("{}: comments changed", item.path));
                }
            }
            Some(_) => {}
        }
    }
    for (&n, &o) in &to_old {
        let kept: Vec<usize> = b.items[n].kids.iter().filter_map(|k| to_old.get(k).copied()).filter(|&k| a.items[k].parent == o).collect();
        let still = in_order(&kept);
        let mut late: Vec<(usize, String)> = Vec::new();
        for &k in &b.items[n].kids {
            let Some(&was) = to_old.get(&k) else { continue };
            if a.items[was].parent == o && !still.contains(&was) {
                let at = |t: &Tree, p: usize, i: usize| t.items[p].kids.iter().position(|&x| x == i).unwrap_or(0) + 1;
                late.push((k, format!("{}: reordered, now child {} (was {})", b.items[k].path, at(b, n, k), at(a, o, was))));
            }
        }
        out.extend(late.into_iter().map(|(_, s)| s));
    }
    for o in 1..a.items.len() {
        let item = &a.items[o];
        if !item.page && !used.contains(&o) && (item.parent == 0 || used.contains(&item.parent)) {
            out.push(format!("{}: removed ({})", item.path, what(item.node)));
        }
    }
}

pub fn diff_docs(old: &Doc, new: &Doc) -> Vec<String> {
    let mut out = Vec::new();
    for u in &new.uses {
        if !old.uses.iter().any(|x| x.path == u.path) {
            out.push(format!("use \"{}\" added", u.path));
        }
    }
    for u in &old.uses {
        if !new.uses.iter().any(|x| x.path == u.path) {
            out.push(format!("use \"{}\" removed", u.path));
        }
    }
    if old.tokens.modes != new.tokens.modes {
        out.push(format!("token modes {} -> {}", old.tokens.modes.join(","), new.tokens.modes.join(",")));
    }
    for t in &new.tokens.items {
        match old.tokens.get(&t.name) {
            None => out.push(format!("token {} added: {}", t.name, t.values.join(" "))),
            Some(x) if x.values != t.values => out.push(format!("token {}: {} -> {}", t.name, x.values.join(" "), t.values.join(" "))),
            _ => {}
        }
    }
    for t in &old.tokens.items {
        if new.tokens.get(&t.name).is_none() {
            out.push(format!("token {} removed (was {})", t.name, t.values.join(" ")));
        }
    }
    for s in &new.styles.items {
        match old.styles.items.iter().find(|x| x.name == s.name) {
            None => out.push(format!("style {} added", s.name)),
            Some(x) => {
                let c = pair_changes(&x.props, &s.props);
                if !c.is_empty() {
                    out.push(format!("style {}: {}", s.name, c.join(", ")));
                }
            }
        }
    }
    for s in &old.styles.items {
        if !new.styles.items.iter().any(|x| x.name == s.name) {
            out.push(format!("style {} removed", s.name));
        }
    }
    for c in &new.components {
        let Some(x) = old.components.iter().find(|x| x.name == c.name) else {
            out.push(format!("component {} added", c.name));
            continue;
        };
        if x.params != c.params {
            out.push(format!("component {}: parameters changed", c.name));
        }
        let variants = |w: &[crate::ast::When]| w.iter().map(|w| format!("{:?}{:?}", w.conds, w.lines.iter().map(|l| &l.sets).collect::<Vec<_>>())).collect::<Vec<_>>();
        if variants(&x.whens) != variants(&c.whens) {
            out.push(format!("component {}: variant rules changed", c.name));
        }
        if signature(&x.root) != signature(&c.root) {
            let root = pair_changes(&x.root.props, &c.root.props);
            if !root.is_empty() {
                out.push(format!("component {}: {}", c.name, root.join(", ")));
            }
            let (mut a, mut b) = (Tree { items: Vec::new() }, Tree { items: Vec::new() });
            let top = format!("component {}", c.name);
            a.add(&x.root, 0, top.clone());
            b.add(&c.root, 0, top);
            tree_changes(&a, &b, &[(0, 0)], &mut out);
        }
    }
    for c in &old.components {
        if !new.components.iter().any(|x| x.name == c.name) {
            out.push(format!("component {} removed", c.name));
        }
    }
    let none = Node::default();
    let (mut a, mut b) = (Tree { items: Vec::new() }, Tree { items: Vec::new() });
    a.items.push(Item { node: &none, parent: 0, path: String::new(), kids: Vec::new(), page: true });
    b.items.push(Item { node: &none, parent: 0, path: String::new(), kids: Vec::new(), page: true });
    let mut pairs: Vec<(Option<usize>, usize)> = new.pages.iter().enumerate().map(|(i, p)| (old.pages.iter().position(|x| x.name == p.name), i)).collect();
    let mut taken: HashSet<usize> = pairs.iter().filter_map(|p| p.0).collect();
    for (o, n) in pairs.iter_mut() {
        if o.is_none() && *n < old.pages.len() && taken.insert(*n) {
            *o = Some(*n);
            out.push(format!("page {} renamed to {}", old.pages[*n].name, new.pages[*n].name));
        }
    }
    let mut roots = Vec::new();
    let mut old_pages = HashMap::new();
    for (i, p) in old.pages.iter().enumerate() {
        let k = a.items.len();
        a.items.push(Item { node: &none, parent: 0, path: String::new(), kids: Vec::new(), page: true });
        a.children(k, &p.children, "");
        old_pages.insert(i, k);
        if !taken.contains(&i) {
            out.push(format!("page {} removed", p.name));
        }
    }
    for (o, i) in &pairs {
        let p = &new.pages[*i];
        let k = b.items.len();
        b.items.push(Item { node: &none, parent: 0, path: String::new(), kids: Vec::new(), page: true });
        b.children(k, &p.children, "");
        match o {
            Some(o) => {
                roots.push((old_pages[o], k));
                let c = pair_changes(&old.pages[*o].props, &p.props);
                if !c.is_empty() {
                    out.push(format!("page {}: {}", p.name, c.join(", ")));
                }
            }
            None => out.push(format!("page {} added with {} frames", p.name, p.children.len())),
        }
    }
    tree_changes(&a, &b, &roots, &mut out);
    out
}

#[cfg(test)]
mod doc_tests {
    use super::*;

    fn diff(a: &str, b: &str) -> Vec<String> {
        diff_docs(&crate::ast::parse(a).unwrap(), &crate::ast::parse(b).unwrap())
    }

    const BASE: &str = "screen A w=100 h=200\n  col list gap=8\n    text \"one\"\n    text \"two\"\n    text \"three\"\n";

    #[test]
    fn an_unchanged_document_has_no_changes() {
        assert!(diff(BASE, BASE).is_empty());
    }

    #[test]
    fn unnamed_siblings_are_followed_by_content() {
        let added = diff(BASE, "screen A w=100 h=200\n  col list gap=8\n    text \"zero\"\n    text \"one\"\n    text \"two\"\n    text \"three\"\n");
        assert_eq!(added, vec!["A/list/text[1]: added text \"zero\""]);
        let removed = diff(BASE, "screen A w=100 h=200\n  col list gap=8\n    text \"two\"\n    text \"three\"\n");
        assert_eq!(removed, vec!["A/list/text[1]: removed (text \"one\")"]);
        let swapped = diff(BASE, "screen A w=100 h=200\n  col list gap=8\n    text \"two\"\n    text \"one\"\n    text \"three\"\n");
        assert_eq!(swapped.len(), 1, "{:?}", swapped);
        assert!(swapped[0].contains("reordered"), "{:?}", swapped);
    }

    #[test]
    fn frames_pages_and_components_are_named() {
        let a = "component Pill label=\"x\"\n  row r h=20\n    text t \"{label}\"\npage \"One\"\n  screen A w=100 h=200\n    Pill \"hi\"\n";
        let b = "component Pill label=\"x\"\n  row r h=24\n    text t \"{label}\"\npage \"One\"\n  screen A w=100 h=200 x=40 y=0\n    Pill \"bye\"\n  screen B w=10 h=10\n";
        let got = diff(a, b);
        for want in ["component Pill: h 20 -> 24", "A: x set to 40, y set to 0", "A/Pill: text \"hi\" -> \"bye\"", "B: added screen"] {
            assert!(got.iter().any(|l| l == want), "{} not in {:?}", want, got);
        }
        assert_eq!(got.len(), 4, "{:?}", got);
    }
}

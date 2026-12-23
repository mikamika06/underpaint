use super::assets::Assets;
use super::names::{camel, pascal};
use super::react::{js_string, Icons};
use super::style::{self, Decl, Tag};
use super::theme::Theme;
use super::tw;
use super::Input;
use crate::ast::{Component, Doc, Node, Page};
use crate::layout::Scene;
use crate::model::Kind;
use crate::Loaded;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PKind {
    Text,
    Src,
    Icon,
    Enum,
    Bool,
}

#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub prop: String,
    pub kind: PKind,
    pub default: String,
    pub values: Vec<String>,
    pub used: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Seg {
    Lit(String),
    Param(usize),
}

#[derive(Clone, Debug)]
pub struct Snap {
    pub tag: Tag,
    pub kind: Kind,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub name: String,
    pub skin: Vec<String>,
    pub boxed: Vec<String>,
    pub text: Option<String>,
    pub icon: Option<String>,
    pub src: Option<String>,
    pub alt: Option<String>,
    pub label: Option<String>,
    pub role: Option<String>,
    pub stroke: f32,
    pub scene: usize,
    pub spans: Vec<(String, String)>,
    pub plain: bool,
    pub shape: Option<(String, String)>,
}

fn is_box(d: &Decl) -> bool {
    matches!(
        d,
        Decl::Grow(_)
            | Decl::NoShrink
            | Decl::AlignSelf(_)
            | Decl::JustifySelf(_)
            | Decl::Margin(..)
            | Decl::GridCell
            | Decl::Absolute
            | Decl::Relative
            | Decl::Inset(..)
            | Decl::W(_)
            | Decl::H(_)
            | Decl::MinW(_)
            | Decl::MinH(_)
            | Decl::MaxW(_)
            | Decl::MaxH(_)
            | Decl::Aspect(_)
            | Decl::CenterX
            | Decl::Css("left" | "top" | "right" | "bottom" | "width" | "height" | "grid-column" | "grid-row", _)
    )
}

pub fn snapshot(s: &Scene, cx: &style::Ctx, decls: &[Vec<Decl>], root: usize, theme: &Theme) -> Vec<Snap> {
    let mut out: Vec<Snap> = Vec::new();
    let mut map: HashMap<usize, usize> = HashMap::new();
    let end = (root + 1..s.nodes.len()).find(|&j| !s.is_ancestor(root, j)).unwrap_or(s.nodes.len());
    for j in root..end {
        let n = &s.nodes[j];
        let e = &n.el;
        let (skin, boxed): (Vec<Decl>, Vec<Decl>) = if j == root {
            let (b, sk): (Vec<Decl>, Vec<Decl>) = decls[j].iter().cloned().partition(is_box);
            (sk, b)
        } else {
            (decls[j].clone(), Vec::new())
        };
        let parent = if j == root { None } else { n.parent.and_then(|p| map.get(&p).copied()) };
        let idx = out.len();
        map.insert(j, idx);
        if let Some(p) = parent {
            out[p].children.push(idx);
        }
        out.push(Snap {
            tag: cx.tags[j],
            kind: e.kind,
            parent,
            children: Vec::new(),
            name: e.name.clone().unwrap_or_default(),
            skin: tw::classes(&skin, theme),
            boxed: tw::classes(&boxed, theme),
            text: if e.kind == Kind::Text { e.text.clone() } else { None },
            icon: if e.kind == Kind::Icon { e.icon.clone() } else { None },
            src: if e.kind == Kind::Image { e.src.clone() } else { None },
            alt: e.alt.clone(),
            label: e.label.clone(),
            role: e.role.clone(),
            stroke: e.icon_stroke,
            scene: j,
            spans: if e.kind == Kind::Text { super::react::span_parts(e, theme).unwrap_or_default().into_iter().filter(|(t, _)| !t.is_empty()).collect() } else { Vec::new() },
            plain: e.kind != Kind::Text || super::react::span_parts(e, theme).is_some(),
            shape: if cx.tags[j] == Tag::Shape {
                let svg = super::shape::build(e, n.rect.w, n.rect.h, &format!("c{}-{}x{}", idx, super::html::num(n.rect.w).replace('.', "_"), super::html::num(n.rect.h).replace('.', "_")), true, theme);
                Some((format!("0 0 {} {}", super::html::num(n.rect.w), super::html::num(n.rect.h)), svg.inner("")))
            } else {
                None
            },
        });
    }
    out
}

fn sentinel(i: usize) -> String {
    format!("\u{E000}{}\u{E001}", i)
}

fn segments(s: &str) -> Vec<Seg> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(a) = rest.find('\u{E000}') {
        if a > 0 {
            out.push(Seg::Lit(rest[..a].to_string()));
        }
        let after = &rest[a + '\u{E000}'.len_utf8()..];
        match after.find('\u{E001}') {
            Some(b) => {
                if let Ok(i) = after[..b].parse::<usize>() {
                    out.push(Seg::Param(i));
                }
                rest = &after[b + '\u{E001}'.len_utf8()..];
            }
            None => {
                rest = after;
            }
        }
    }
    if !rest.is_empty() {
        out.push(Seg::Lit(rest.to_string()));
    }
    out
}

fn has_param(segs: &Option<Vec<Seg>>) -> bool {
    segs.as_ref().map(|v| v.iter().any(|s| matches!(s, Seg::Param(_)))).unwrap_or(false)
}

fn subst(segs: &[Seg], args: &[String]) -> String {
    segs.iter()
        .map(|s| match s {
            Seg::Lit(t) => t.clone(),
            Seg::Param(i) => args[*i].clone(),
        })
        .collect()
}

fn mentions(expr: &str, name: &str) -> bool {
    let mut word = String::new();
    for ch in expr.chars().chain(std::iter::once(' ')) {
        if ch.is_alphanumeric() || ch == '_' || ch == '-' {
            word.push(ch);
        } else {
            if word == name {
                return true;
            }
            word.clear();
        }
    }
    false
}

fn exprs(v: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = v;
    while let Some(a) = rest.find('{') {
        let after = &rest[a + 1..];
        match after.find('}') {
            Some(b) => {
                out.push(&after[..b]);
                rest = &after[b + 1..];
            }
            None => break,
        }
    }
    out
}

fn scan_value(v: &str, name: &str, plain: PKind, kinds: &mut Vec<PKind>) {
    for e in exprs(v) {
        if e.trim() == name {
            kinds.push(plain);
        } else if mentions(e, name) {
            kinds.push(PKind::Enum);
        }
    }
}

fn scan(n: &Node, name: &str, kinds: &mut Vec<PKind>) {
    if let Some(c) = &n.content {
        let plain = match n.kind.as_str() {
            "image" | "img" | "photo" | "avatar" => PKind::Src,
            "icon" => PKind::Icon,
            k if k.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) => PKind::Enum,
            _ => PKind::Text,
        };
        scan_value(c, name, plain, kinds);
    }
    for (k, v) in &n.props {
        let plain = match k.as_str() {
            "alt" | "label" | "aria-label" => PKind::Text,
            "src" => PKind::Src,
            "icon" => PKind::Icon,
            _ => PKind::Enum,
        };
        scan_value(v, name, plain, kinds);
    }
    for c in &n.children {
        scan(c, name, kinds);
    }
}

fn scan_component(comp: &Component, name: &str) -> Vec<PKind> {
    let mut kinds = Vec::new();
    scan(&comp.root, name, &mut kinds);
    for w in &comp.whens {
        if w.conds.iter().any(|(k, v)| k == name || mentions(k, name) || mentions(v, name)) {
            kinds.push(PKind::Enum);
        }
        for l in &w.lines {
            for (k, v) in &l.sets {
                let plain = match k.rsplit('.').next().unwrap_or("") {
                    "text" | "content" | "alt" | "label" => PKind::Text,
                    "src" => PKind::Src,
                    "icon" => PKind::Icon,
                    _ => PKind::Enum,
                };
                scan_value(v, name, plain, &mut kinds);
            }
        }
    }
    kinds
}

fn find_instance<'a>(n: &'a Node, id: u32, kind: &str) -> Option<&'a Node> {
    if n.id == id && n.kind == kind {
        return Some(n);
    }
    n.children.iter().find_map(|c| find_instance(c, id, kind))
}

pub fn instance_args(doc: &Doc, comp: &Component, id: u32) -> Option<(Vec<String>, bool, usize)> {
    if id == 0 {
        return None;
    }
    let node = doc.screens().find_map(|s| find_instance(s, id, &comp.name))?;
    let params = crate::model::comp_params(comp);
    let mut args: Vec<String> = params.iter().map(|p| p.default.clone()).collect();
    if let Some(c) = &node.content {
        if let Some(i) = params.iter().position(|p| p.choices.is_none()) {
            args[i] = c.clone();
        }
    }
    let mut extra = false;
    for (k, v) in &node.props {
        match params.iter().position(|p| &p.name == k) {
            Some(i) => args[i] = v.clone(),
            None => {
                if k.contains('.') || k == "mode" {
                    extra = true;
                }
            }
        }
    }
    Some((args, extra, node.children.len()))
}

struct Probe {
    snaps: Vec<Snap>,
}

const SLOT_PROBE: &str = "underpaintslotprobe";

fn probe(input: &Input, comp: &Component, args: &[String], theme: &Theme, slot: bool) -> Option<Probe> {
    let mut inst = Node::new(&comp.name);
    for ((k, _), v) in comp.params.iter().zip(args) {
        inst.props.push((k.clone(), v.clone()));
    }
    if slot {
        let mut p = Node::new("rect");
        p.name = Some(SLOT_PROBE.into());
        p.props = vec![("w".into(), "8".into()), ("h".into(), "8".into())];
        inst.children.push(p);
    }
    let mut screen = Node::new("screen");
    screen.name = Some("UnderpaintProbe".into());
    screen.props = vec![("w".into(), "1600".into()), ("h".into(), "hug".into())];
    screen.children = vec![inst];
    let mut doc = input.loaded.doc.clone();
    doc.pages = vec![Page { name: "Probe".into(), children: vec![screen], ..Default::default() }];
    let loaded = Loaded { doc, base: input.loaded.base.clone() };
    let s = match input.load {
        Some(load) => crate::rtree::frame_scenes(input.engine, &loaded.doc, 0, Some(0), None, load).into_iter().next()?.scene,
        None => input.engine.scenes(&loaded).into_iter().next()?,
    };
    let s = super::modes::pin(input, &loaded, &s, &mut theme.clone(), false);
    if s.nodes.len() < 2 {
        return None;
    }
    let cx = style::ctx_explicit(&s);
    let decls: Vec<Vec<Decl>> = (0..s.nodes.len()).map(|i| style::node(&s, i, &cx)).collect();
    Some(Probe { snaps: snapshot(&s, &cx, &decls, 1, theme) })
}

#[derive(Clone, Debug)]
pub struct LayerModel {
    pub snap: Snap,
    pub fixed: Vec<String>,
    pub by_param: Vec<(usize, BTreeMap<String, Vec<String>>)>,
    pub text: Option<Vec<Seg>>,
    pub icon_param: Option<usize>,
    pub src: Option<Vec<Seg>>,
    pub alt: Option<Vec<Seg>>,
    pub label: Option<Vec<Seg>>,
    pub spans: Vec<(Vec<Seg>, String)>,
}

#[derive(Clone, Debug)]
pub struct Model {
    pub name: String,
    pub comp: Component,
    pub params: Vec<Param>,
    pub layers: Vec<LayerModel>,
    pub default_box: Vec<String>,
    pub slot: Option<(usize, usize)>,
}

pub fn prune(snaps: &[Snap], li: usize, k: usize, n: usize) -> Option<(Vec<Snap>, Vec<usize>)> {
    let kids = &snaps.get(li)?.children;
    if k + n > kids.len() {
        return None;
    }
    let cut: Vec<usize> = kids[k..k + n].to_vec();
    let mut gone = vec![false; snaps.len()];
    for &c in &cut {
        let mut stack = vec![c];
        while let Some(x) = stack.pop() {
            gone[x] = true;
            stack.extend(snaps[x].children.iter().copied());
        }
    }
    let mut map = vec![usize::MAX; snaps.len()];
    let mut out: Vec<Snap> = Vec::new();
    for (i, sn) in snaps.iter().enumerate() {
        if gone[i] {
            continue;
        }
        map[i] = out.len();
        out.push(sn.clone());
    }
    for sn in out.iter_mut() {
        sn.parent = sn.parent.map(|p| map[p]);
        sn.children = sn.children.iter().filter(|c| !gone[**c]).map(|c| map[*c]).collect();
    }
    Some((out, cut.iter().map(|&c| snaps[c].scene).collect()))
}

fn probe_slot(p: &mut Probe) -> Option<(usize, usize)> {
    let idx = p.snaps.iter().position(|s| s.name == SLOT_PROBE)?;
    let li = p.snaps[idx].parent?;
    let k = p.snaps[li].children.iter().position(|&c| c == idx)?;
    let (snaps, _) = prune(&p.snaps, li, k, 1)?;
    p.snaps = snaps;
    Some((li, k))
}

fn same_structure(a: &[Snap], b: &[Snap]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.kind == y.kind && x.tag == y.tag && x.children == y.children)
}

fn diff_classes(a: &[String], b: &[String]) -> bool {
    let mut x = a.to_vec();
    let mut y = b.to_vec();
    x.sort();
    y.sort();
    x != y
}

pub fn build_model(input: &Input, comp: &Component, uses: &[Vec<String>], theme: &Theme, with_slot: bool) -> Option<Model> {
    let mut params: Vec<Param> = Vec::new();
    for (i, cp) in crate::model::comp_params(comp).iter().enumerate() {
        let name = &cp.name;
        let kinds = scan_component(comp, name);
        let mut values: Vec<String> = vec![cp.default.clone()];
        for v in cp.choices.iter().flatten() {
            if !values.contains(v) {
                values.push(v.clone());
            }
        }
        for u in uses {
            if !values.contains(&u[i]) {
                values.push(u[i].clone());
            }
        }
        let boolean = values.iter().all(|v| v == "true" || v == "false");
        let kind = if cp.choices.is_some() || kinds.is_empty() {
            PKind::Enum
        } else if kinds.contains(&PKind::Icon) && !kinds.contains(&PKind::Text) && !kinds.contains(&PKind::Src) {
            PKind::Icon
        } else if kinds.contains(&PKind::Enum) {
            if boolean {
                PKind::Bool
            } else {
                PKind::Enum
            }
        } else if kinds.contains(&PKind::Src) {
            PKind::Src
        } else {
            PKind::Text
        };
        let mixed = kind == PKind::Icon && kinds.contains(&PKind::Enum);
        let mut prop = camel(name);
        if prop.is_empty() || matches!(prop.as_str(), "className" | "default" | "class" | "key" | "ref" | "children" | "style") {
            prop = format!("{}Prop", if prop.is_empty() { "value" } else { &prop });
        }
        params.push(Param { name: name.clone(), prop, kind, default: cp.default.clone(), values, used: !kinds.is_empty() || mixed });
    }
    let defaults: Vec<String> = params.iter().map(|p| p.default.clone()).collect();
    let mut base = probe(input, comp, &defaults, theme, with_slot)?;
    let slot = if with_slot { Some(probe_slot(&mut base)?) } else { None };
    let mut marked = defaults.clone();
    for (i, p) in params.iter().enumerate() {
        if matches!(p.kind, PKind::Text | PKind::Icon | PKind::Src) {
            marked[i] = sentinel(i);
        }
    }
    let mut sent = probe(input, comp, &marked, theme, with_slot)?;
    if with_slot && probe_slot(&mut sent)? != slot? {
        return None;
    }
    if base.snaps.iter().any(|s| !s.plain) {
        return None;
    }
    if sent.snaps.len() != base.snaps.len() {
        return None;
    }
    let mut layers: Vec<LayerModel> = base
        .snaps
        .iter()
        .zip(&sent.snaps)
        .map(|(b, m)| {
            let seg = |v: &Option<String>| v.as_ref().map(|t| segments(t));
            let text = seg(&m.text);
            let src = seg(&m.src);
            let alt = seg(&m.alt);
            let label = seg(&m.label);
            let icon_param = m.icon.as_ref().and_then(|t| match segments(t).as_slice() {
                [Seg::Param(i)] => Some(*i),
                _ => None,
            });
            LayerModel {
                snap: b.clone(),
                fixed: b.skin.clone(),
                by_param: Vec::new(),
                text: if has_param(&text) { text } else { None },
                icon_param,
                src: if has_param(&src) { src } else { None },
                alt: if has_param(&alt) { alt } else { None },
                label: if has_param(&label) { label } else { None },
                spans: m.spans.iter().map(|(t, st)| (segments(t), st.clone())).collect(),
            }
        })
        .collect();
    for (pi, p) in params.iter().enumerate() {
        if !matches!(p.kind, PKind::Enum | PKind::Bool | PKind::Icon) || p.values.len() < 2 {
            continue;
        }
        let mut per_value: Vec<(String, Vec<Snap>)> = vec![(p.default.clone(), base.snaps.clone())];
        for v in p.values.iter().skip(1) {
            let mut args = defaults.clone();
            args[pi] = v.clone();
            let mut pr = probe(input, comp, &args, theme, with_slot)?;
            if with_slot && probe_slot(&mut pr)? != slot? {
                return None;
            }
            if !same_structure(&pr.snaps, &base.snaps) {
                return None;
            }
            for (a, b) in pr.snaps.iter().zip(&base.snaps) {
                if a.text != b.text || (a.icon != b.icon && p.kind != PKind::Icon) || a.src != b.src || a.alt != b.alt || a.label != b.label || a.spans != b.spans || a.shape != b.shape {
                    return None;
                }
            }
            per_value.push((v.clone(), pr.snaps));
        }
        for li in 0..layers.len() {
            let lists: Vec<&Vec<String>> = per_value.iter().map(|(_, s)| &s[li].skin).collect();
            if lists.iter().all(|l| !diff_classes(l, lists[0])) {
                continue;
            }
            let common: Vec<String> = lists[0].iter().filter(|c| lists.iter().all(|l| l.contains(c))).cloned().collect();
            let mut map = BTreeMap::new();
            for (v, s) in &per_value {
                map.insert(v.clone(), s[li].skin.iter().filter(|c| !common.contains(c)).cloned().collect::<Vec<_>>());
            }
            let varying: Vec<String> = map.values().flatten().cloned().collect();
            layers[li].fixed.retain(|c| !varying.contains(c));
            layers[li].by_param.push((pi, map));
        }
    }
    for (pi, p) in params.iter().enumerate() {
        if p.kind == PKind::Src && layers.iter().any(|l| l.src.as_ref().map(|v| v.as_slice() != [Seg::Param(pi)] && v.contains(&Seg::Param(pi))).unwrap_or(false)) {
            return None;
        }
    }
    let default_box = base.snaps[0].boxed.clone();
    Some(Model { name: pascal(&comp.name), comp: comp.clone(), params, layers, default_box, slot })
}

fn group(c: &str) -> Option<&'static str> {
    let c = c.trim_start_matches('-');
    let pre = |p: &str| c.starts_with(p);
    Some(if pre("min-w-") {
        "min-w"
    } else if pre("min-h-") {
        "min-h"
    } else if pre("max-w-") {
        "max-w"
    } else if pre("max-h-") {
        "max-h"
    } else if pre("size-") {
        "size"
    } else if pre("w-") {
        "w"
    } else if pre("h-") {
        "h"
    } else if pre("aspect-") {
        "aspect"
    } else if c == "flex-1" || pre("flex-[") || c == "flex-initial" {
        "flex"
    } else if pre("shrink") {
        "shrink"
    } else if pre("justify-self-") {
        "justify-self"
    } else if pre("self-") {
        "self"
    } else if pre("ml-") {
        "ml"
    } else if pre("mt-") {
        "mt"
    } else if pre("mx-") {
        "mx"
    } else if c == "relative" || c == "absolute" || c == "static" {
        "position"
    } else if pre("left-") {
        "left"
    } else if pre("top-") {
        "top"
    } else if pre("right-") {
        "right"
    } else if pre("bottom-") {
        "bottom"
    } else if pre("col-start-") {
        "col-start"
    } else if pre("row-start-") {
        "row-start"
    } else {
        return None;
    })
}

fn reset(g: &str) -> &'static str {
    match g {
        "w" => "w-auto",
        "h" => "h-auto",
        "size" => "size-auto",
        "min-w" => "min-w-auto",
        "min-h" => "min-h-auto",
        "max-w" => "max-w-none",
        "max-h" => "max-h-none",
        "aspect" => "aspect-auto",
        "flex" => "flex-initial",
        "shrink" => "shrink",
        "self" => "self-auto",
        "justify-self" => "justify-self-auto",
        "ml" => "ml-0",
        "mt" => "mt-0",
        "mx" => "mx-0",
        "position" => "static",
        "left" => "left-auto",
        "top" => "top-auto",
        "right" => "right-auto",
        "bottom" => "bottom-auto",
        "col-start" => "col-start-auto",
        "row-start" => "row-start-auto",
        _ => "",
    }
}

const RESETS: &[&str] = &[
    "w-auto", "h-auto", "size-auto", "min-w-auto", "min-h-auto", "max-w-none", "max-h-none", "aspect-auto", "flex-initial", "shrink", "self-auto", "justify-self-auto", "ml-0", "mt-0", "mx-0", "static", "left-auto", "top-auto",
    "right-auto", "bottom-auto", "col-start-auto", "row-start-auto",
];

fn merge(base: &[String], extra: &[String]) -> Vec<String> {
    let mut out: Vec<String> = base.to_vec();
    for c in extra {
        if let Some(g) = group(c) {
            out.retain(|o| {
                let og = group(o);
                !(og == Some(g) || (g == "size" && matches!(og, Some("w") | Some("h"))))
            });
        }
        out.push(c.clone());
    }
    out.retain(|c| !RESETS.contains(&c.as_str()));
    out
}

pub fn box_class_name(default_box: &[String], actual: &[String]) -> Option<Vec<String>> {
    if !diff_classes(default_box, actual) {
        return Some(Vec::new());
    }
    let mut extra: Vec<String> = Vec::new();
    let actual_groups: Vec<Option<&str>> = actual.iter().map(|c| group(c)).collect();
    for d in default_box {
        if let Some(g) = group(d) {
            let covered = actual_groups.iter().any(|ag| *ag == Some(g) || (matches!(g, "w" | "h") && *ag == Some("size")));
            if !covered && !extra.iter().any(|e| e == reset(g)) {
                extra.push(reset(g).to_string());
            }
        }
    }
    for a in actual {
        if !default_box.contains(a) || group(a).is_none() {
            extra.push(a.clone());
        }
    }
    let merged = merge(default_box, &extra);
    if diff_classes(&merged, actual) {
        return None;
    }
    Some(extra)
}

impl Model {
    pub fn predict(&self, args: &[String]) -> Vec<(Vec<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>)> {
        self.layers
            .iter()
            .map(|l| {
                let mut cls = l.fixed.clone();
                for (pi, map) in &l.by_param {
                    if let Some(v) = map.get(&args[*pi]) {
                        cls.extend(v.iter().cloned());
                    }
                }
                let text = match &l.text {
                    Some(s) => Some(subst(s, args)),
                    None => l.snap.text.clone(),
                };
                let icon = match l.icon_param {
                    Some(i) => Some(args[i].clone()),
                    None => l.snap.icon.clone(),
                };
                let src = match &l.src {
                    Some(s) => Some(subst(s, args)),
                    None => l.snap.src.clone(),
                };
                let alt = match &l.alt {
                    Some(s) => Some(subst(s, args)),
                    None => l.snap.alt.clone(),
                };
                let label = match &l.label {
                    Some(s) => Some(subst(s, args)),
                    None => l.snap.label.clone(),
                };
                (cls, text, icon, src, alt, label)
            })
            .collect()
    }

    pub fn validate(&self, args: &[String], actual: &[Snap]) -> Option<Vec<String>> {
        if actual.len() != self.layers.len() {
            return None;
        }
        let pred = self.predict(args);
        for ((l, a), (cls, text, icon, src, alt, label)) in self.layers.iter().zip(actual).zip(&pred) {
            if l.snap.kind != a.kind || l.snap.tag != a.tag || l.snap.children != a.children || l.snap.role != a.role {
                return None;
            }
            if diff_classes(cls, &a.skin) || *text != a.text || *icon != a.icon || *src != a.src || *alt != a.alt || *label != a.label {
                return None;
            }
            if l.snap.kind == Kind::Icon && (l.snap.stroke - a.stroke).abs() > 1e-6 {
                return None;
            }
            let spans: Vec<(String, String)> = l.spans.iter().map(|(t, st)| (subst(t, args), st.clone())).filter(|(t, _)| !t.is_empty()).collect();
            if spans != a.spans || l.snap.shape != a.shape || !a.plain {
                return None;
            }
        }
        box_class_name(&self.default_box, &actual[0].boxed)
    }

    fn style_map_name(&self, pi: usize) -> String {
        format!("{}Styles", self.params[pi].prop)
    }

    fn icon_map_name(&self, pi: usize) -> String {
        format!("{}Icons", self.params[pi].prop)
    }

    pub fn exposed(&self, pi: usize) -> bool {
        let p = &self.params[pi];
        match p.kind {
            PKind::Text | PKind::Src | PKind::Icon => self.layers.iter().any(|l| {
                l.icon_param == Some(pi)
                    || l.by_param.iter().any(|(i, _)| *i == pi)
                    || [&l.text, &l.src, &l.alt, &l.label].iter().any(|s| s.as_ref().map(|v| v.contains(&Seg::Param(pi))).unwrap_or(false))
                    || l.spans.iter().any(|(v, _)| v.contains(&Seg::Param(pi)))
            }),
            PKind::Enum | PKind::Bool => self.layers.iter().any(|l| l.by_param.iter().any(|(i, _)| *i == pi)),
        }
    }

    fn layer_keys(&self, pi: usize) -> Vec<(usize, String)> {
        let mut keys: Vec<(usize, String)> = Vec::new();
        for (li, l) in self.layers.iter().enumerate() {
            if l.by_param.iter().any(|(i, _)| *i == pi) {
                let mut k = if li == 0 { "root".to_string() } else { camel(&l.snap.name) };
                if k.is_empty() {
                    k = format!("{}{}", camel(l.snap.kind.as_str()), li);
                }
                let base = k.clone();
                let mut n = 2;
                while keys.iter().any(|(_, x)| *x == k) {
                    k = format!("{}{}", base, n);
                    n += 1;
                }
                keys.push((li, k));
            }
        }
        keys
    }
}

pub fn value_key(v: &str) -> (String, String) {
    let t = v.trim();
    let raw = t.strip_prefix('$').unwrap_or(t);
    if raw.parse::<f64>().is_ok() && !raw.starts_with('+') && !raw.contains('e') {
        return (raw.to_string(), format!("{{{}}}", raw));
    }
    let ident = raw.chars().next().map(|c| c.is_ascii_alphabetic() || c == '_').unwrap_or(false) && raw.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let key = if ident { raw.to_string() } else { js_string(raw) };
    (key, format!("\"{}\"", raw.replace('"', "\\\"")))
}

fn value_literal(v: &str) -> String {
    let t = v.trim();
    let raw = t.strip_prefix('$').unwrap_or(t);
    if raw.parse::<f64>().is_ok() && !raw.starts_with('+') && !raw.contains('e') {
        raw.to_string()
    } else {
        js_string(raw)
    }
}

fn class_list(c: &[String]) -> String {
    js_string(&c.join(" "))
}

pub struct Generated {
    pub file: String,
    pub code: String,
}

fn jsx_segs(segs: &[Seg], params: &[Param]) -> String {
    let mut out = String::new();
    for s in segs {
        match s {
            Seg::Lit(t) => out.push_str(&super::react::jsx_text_inline(t)),
            Seg::Param(i) => {
                let _ = write!(out, "{{{}}}", params[*i].prop);
            }
        }
    }
    out
}

fn attr_segs(segs: &[Seg], params: &[Param]) -> String {
    if let [Seg::Param(i)] = segs {
        return format!("{{{}}}", params[*i].prop);
    }
    let mut out = String::from("{`");
    for s in segs {
        match s {
            Seg::Lit(t) => out.push_str(&t.replace('\\', "\\\\").replace('`', "\\`").replace("${", "\\${")),
            Seg::Param(i) => {
                let _ = write!(out, "${{{}}}", params[*i].prop);
            }
        }
    }
    out.push_str("`}");
    out
}

pub fn generate(m: &Model, icons: &mut Icons) -> Generated {
    let mut head = String::new();
    let mut body = String::new();
    let mut maps = String::new();
    let mut null_maps: Vec<usize> = Vec::new();
    let mut icon_imports: Vec<String> = Vec::new();
    let exposed: Vec<usize> = (0..m.params.len()).filter(|&i| m.exposed(i)).collect();
    for &pi in &exposed {
        let p = &m.params[pi];
        let styled = !m.layer_keys(pi).is_empty();
        if p.kind == PKind::Enum || (p.kind == PKind::Icon && styled) {
            {
                let keys = m.layer_keys(pi);
                let _ = writeln!(maps, "const {} = {{", m.style_map_name(pi));
                for v in &p.values {
                    let (k, _) = value_key(v);
                    if keys.len() == 1 {
                        let li = keys[0].0;
                        let cls = m.layers[li].by_param.iter().find(|(i, _)| *i == pi).and_then(|(_, map)| map.get(v)).cloned().unwrap_or_default();
                        let _ = writeln!(maps, "  {}: {},", k, class_list(&cls));
                    } else {
                        let _ = writeln!(maps, "  {}: {{", k);
                        for (li, lk) in &keys {
                            let cls = m.layers[*li].by_param.iter().find(|(i, _)| *i == pi).and_then(|(_, map)| map.get(v)).cloned().unwrap_or_default();
                            let _ = writeln!(maps, "    {}: {},", lk, class_list(&cls));
                        }
                        maps.push_str("  },\n");
                    }
                }
                maps.push_str("};\n\n");
            }
        }
        if p.kind == PKind::Icon && m.layers.iter().any(|l| l.icon_param == Some(pi)) {
            let _ = writeln!(maps, "const {} = {{", m.icon_map_name(pi));
            for v in &p.values {
                let (k, _) = value_key(v);
                match icons.component(v) {
                    Some(comp) => {
                        let _ = writeln!(maps, "  {}: {},", k, comp);
                        if !icon_imports.contains(&comp) {
                            icon_imports.push(comp);
                        }
                    }
                    None => {
                        let _ = writeln!(maps, "  {}: null,", k);
                        if !null_maps.contains(&pi) {
                            null_maps.push(pi);
                        }
                    }
                }
            }
            maps.push_str("};\n\n");
        }
    }
    let mut props = String::new();
    let mut destructure: Vec<String> = Vec::new();
    for &pi in &exposed {
        let p = &m.params[pi];
        let ty = match p.kind {
            PKind::Text | PKind::Src => "string".to_string(),
            PKind::Bool => "boolean".to_string(),
            PKind::Enum => format!("keyof typeof {}", m.style_map_name(pi)),
            PKind::Icon if m.layers.iter().any(|l| l.icon_param == Some(pi)) => format!("keyof typeof {}", m.icon_map_name(pi)),
            PKind::Icon => format!("keyof typeof {}", m.style_map_name(pi)),
        };
        if p.kind == PKind::Src {
            let _ = writeln!(props, "  {}: {};", p.prop, ty);
            destructure.push(p.prop.clone());
        } else {
            let _ = writeln!(props, "  {}?: {};", p.prop, ty);
            let dv = match p.kind {
                PKind::Bool => p.default.clone(),
                PKind::Text => js_string(&p.default),
                _ => value_literal(&p.default),
            };
            destructure.push(format!("{} = {}", p.prop, dv));
        }
    }
    if m.slot.is_some() {
        props.push_str("  children?: ReactNode;\n");
        destructure.push("children".into());
    }
    props.push_str("  className?: string;\n");
    destructure.push("className".into());
    let mut static_icons: Vec<String> = Vec::new();
    let mut icon_vars: Vec<(usize, String)> = Vec::new();
    for &pi in &exposed {
        if m.params[pi].kind == PKind::Icon && m.layers.iter().any(|l| l.icon_param == Some(pi)) {
            icon_vars.push((pi, format!("{}Icon", pascal(&m.params[pi].prop))));
        }
    }
    let mut react_types: Vec<&str> = Vec::new();
    if icon_vars.iter().any(|(pi, _)| null_maps.contains(pi)) {
        react_types.extend(["ComponentType", "SVGProps"]);
    }
    if m.slot.is_some() {
        react_types.push("ReactNode");
    }
    if !react_types.is_empty() {
        let _ = writeln!(head, "import type {{ {} }} from \"react\";", react_types.join(", "));
    }
    let _ = write!(head, "import {{ cn }} from \"../lib/cn\";\n");
    write_layer(m, 0, 2, &mut body, icons, &mut static_icons, &icon_vars);
    let mut all_icons = icon_imports.clone();
    for s in static_icons {
        if !all_icons.contains(&s) {
            all_icons.push(s);
        }
    }
    all_icons.sort();
    if !all_icons.is_empty() {
        let _ = writeln!(head, "import {{ {} }} from \"../icons\";", all_icons.join(", "));
    }
    let mut code = head;
    code.push('\n');
    code.push_str(&maps);
    let _ = write!(code, "export type {}Props = {{\n{}}};\n\n", m.name, props);
    let _ = writeln!(code, "export function {}({{ {} }}: {}Props) {{", m.name, destructure.join(", "), m.name);
    for (pi, var) in &icon_vars {
        if null_maps.contains(pi) {
            let _ = writeln!(code, "  const {} = {}[{}] as ComponentType<SVGProps<SVGSVGElement>> | null;", var, m.icon_map_name(*pi), m.params[*pi].prop);
        } else {
            let _ = writeln!(code, "  const {} = {}[{}];", var, m.icon_map_name(*pi), m.params[*pi].prop);
        }
    }
    let _ = write!(code, "  return (\n{}  );\n}}\n", body);
    Generated { file: format!("src/components/{}.tsx", m.name), code }
}

fn class_expr(m: &Model, li: usize) -> String {
    let l = &m.layers[li];
    let mut fixed = if li == 0 { m.default_box.clone() } else { Vec::new() };
    fixed.extend(l.fixed.iter().cloned());
    let mut parts: Vec<String> = Vec::new();
    if !fixed.is_empty() {
        parts.push(class_list(&fixed));
    }
    let mut dynamic = false;
    for (pi, map) in &l.by_param {
        if !m.exposed(*pi) {
            continue;
        }
        dynamic = true;
        let p = &m.params[*pi];
        if p.kind == PKind::Bool {
            let t = map.get("true").cloned().unwrap_or_default();
            let f = map.get("false").cloned().unwrap_or_default();
            match (t.is_empty(), f.is_empty()) {
                (false, false) => parts.push(format!("{} ? {} : {}", p.prop, class_list(&t), class_list(&f))),
                (false, true) => parts.push(format!("{} && {}", p.prop, class_list(&t))),
                (true, false) => parts.push(format!("!{} && {}", p.prop, class_list(&f))),
                _ => {}
            }
        } else {
            let keys = m.layer_keys(*pi);
            if keys.len() == 1 {
                parts.push(format!("{}[{}]", m.style_map_name(*pi), p.prop));
            } else if let Some((_, k)) = keys.iter().find(|(i, _)| *i == li) {
                parts.push(format!("{}[{}].{}", m.style_map_name(*pi), p.prop, k));
            }
        }
    }
    if li == 0 {
        parts.push("className".into());
        return format!("{{cn({})}}", parts.join(", "));
    }
    if !dynamic {
        return if fixed.is_empty() { String::new() } else { class_list(&fixed) };
    }
    format!("{{cn({})}}", parts.join(", "))
}

fn write_layer(m: &Model, li: usize, depth: usize, out: &mut String, icons: &mut Icons, static_icons: &mut Vec<String>, icon_vars: &[(usize, String)]) {
    let l = &m.layers[li];
    let s = &l.snap;
    let pad = "  ".repeat(depth);
    let mut attrs = String::new();
    match s.tag {
        Tag::Button => {
            attrs.push_str(" type=\"button\"");
            if s.role.as_deref() == Some("tab") {
                attrs.push_str(" role=\"tab\"");
            }
        }
        Tag::A => attrs.push_str(" href=\"#\""),
        Tag::Div if s.kind == Kind::Image => {
            let alt = match &l.alt {
                Some(a) => attr_segs(a, &m.params),
                None => super::react::js_attr(s.alt.as_deref().unwrap_or("")),
            };
            let _ = write!(attrs, " role=\"img\" aria-label={}", alt);
        }
        Tag::Div => {
            if let Some(r) = &s.role {
                let _ = write!(attrs, " role={}", super::react::js_attr(r));
            }
        }
        _ => {}
    }
    if s.tag != Tag::Img {
        match (&l.label, &s.label) {
            (Some(segs), _) => {
                let _ = write!(attrs, " aria-label={}", attr_segs(segs, &m.params));
            }
            (None, Some(t)) => {
                let _ = write!(attrs, " aria-label={}", super::react::js_attr(t));
            }
            _ => {}
        }
    }
    let ce = class_expr(m, li);
    if !ce.is_empty() {
        let _ = write!(attrs, " className={}", ce);
    }
    let mut text = match &l.text {
        Some(segs) => jsx_segs(segs, &m.params),
        None if l.spans.is_empty() => super::react::jsx_text(s.text.as_deref().unwrap_or("")),
        None => super::react::jsx_text_inline(s.text.as_deref().unwrap_or("")),
    };
    for (segs, st) in &l.spans {
        let inner = jsx_segs(segs, &m.params);
        if st.is_empty() {
            text.push_str(&inner);
        } else {
            let _ = write!(text, "<span style={}>{}</span>", st, inner);
        }
    }
    match s.tag {
        Tag::Img => {
            let src = match &l.src {
                Some(segs) => attr_segs(segs, &m.params),
                None => super::react::js_attr(s.src.as_deref().unwrap_or("")),
            };
            let alt = match &l.alt {
                Some(segs) => attr_segs(segs, &m.params),
                None => super::react::js_attr(s.alt.as_deref().unwrap_or("")),
            };
            let _ = writeln!(out, "{}<img{} src={} alt={} />", pad, attrs, src, alt);
        }
        Tag::Input => {
            let v = match &l.text {
                Some(segs) => attr_segs(segs, &m.params),
                None => super::react::js_attr(s.text.as_deref().unwrap_or("")),
            };
            let _ = writeln!(out, "{}<input{} type=\"text\" defaultValue={} />", pad, attrs, v);
        }
        Tag::Svg => {
            let mut extra = String::new();
            if (s.stroke - 2.0).abs() > 1e-6 {
                let _ = write!(extra, " strokeWidth={{{}}}", super::html::num(s.stroke));
            }
            let comp = match l.icon_param.and_then(|pi| icon_vars.iter().find(|(i, _)| *i == pi)) {
                Some((_, var)) => Some(var.clone()),
                None => {
                    let c = icons.component(s.icon.as_deref().unwrap_or(""));
                    if let Some(c) = &c {
                        if !static_icons.contains(c) {
                            static_icons.push(c.clone());
                        }
                    }
                    c
                }
            };
            if s.label.is_some() {
                extra.push_str(" role=\"img\" aria-hidden={false}");
            }
            let nullable = l.icon_param.map(|pi| m.params[pi].values.iter().any(|v| crate::icons::resolve(v).is_none())).unwrap_or(false);
            match comp {
                Some(c) if nullable => {
                    let _ = writeln!(out, "{}{{{} && <{}{}{} />}}", pad, c, c, attrs, extra);
                }
                Some(c) => {
                    let _ = writeln!(out, "{}<{}{}{} />", pad, c, attrs, extra);
                }
                None => {
                    let _ = writeln!(out, "{}<svg{} viewBox=\"0 0 24 24\" aria-hidden=\"true\" />", pad, attrs);
                }
            }
        }
        Tag::P | Tag::Span | Tag::H(_) => {
            let name = s.tag.name();
            let _ = writeln!(out, "{}<{}{}>{}</{}>", pad, name, attrs, text, name);
        }
        Tag::Shape => {
            let (view, inner) = s.shape.clone().unwrap_or_default();
            let _ = writeln!(out, "{}<svg{} viewBox=\"{}\" overflow=\"visible\" aria-hidden=\"true\">", pad, attrs, view);
            for line in inner.lines() {
                let _ = writeln!(out, "{}  {}", pad, line);
            }
            let _ = writeln!(out, "{}</svg>", pad);
        }
        _ => {
            let name = s.tag.name();
            if s.children.is_empty() && m.slot.map(|(l, _)| l) != Some(li) {
                let _ = writeln!(out, "{}<{}{} />", pad, name, attrs);
            } else {
                let _ = writeln!(out, "{}<{}{}>", pad, name, attrs);
                for (k, &c) in s.children.iter().enumerate() {
                    if m.slot == Some((li, k)) {
                        let _ = writeln!(out, "{}  {{children}}", pad);
                    }
                    write_layer(m, c, depth + 1, out, icons, static_icons, icon_vars);
                }
                if m.slot == Some((li, s.children.len())) {
                    let _ = writeln!(out, "{}  {{children}}", pad);
                }
                let _ = writeln!(out, "{}</{}>", pad, name);
            }
        }
    }
}

pub fn call(m: &Model, args: &[String], class_name: &[String], src_of: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = format!("<{}", m.name);
    for (pi, p) in m.params.iter().enumerate() {
        if !m.exposed(pi) {
            continue;
        }
        let v = &args[pi];
        match p.kind {
            PKind::Src => {
                let path = src_of(v).unwrap_or_else(|| v.clone());
                let _ = write!(out, " {}={}", p.prop, super::react::js_attr(&path));
            }
            _ if *v == p.default => {}
            PKind::Text => {
                let _ = write!(out, " {}={}", p.prop, super::react::js_attr(v));
            }
            PKind::Bool => {
                if v == "true" {
                    let _ = write!(out, " {}", p.prop);
                } else {
                    let _ = write!(out, " {}={{false}}", p.prop);
                }
            }
            PKind::Enum | PKind::Icon => {
                let (_, lit) = value_key(v);
                let _ = write!(out, " {}={}", p.prop, lit);
            }
        }
    }
    if !class_name.is_empty() {
        let _ = write!(out, " className=\"{}\"", class_name.join(" "));
    }
    out
}

pub fn cn_file(theme: &Theme) -> String {
    let mut theme_lines: Vec<String> = Vec::new();
    let list = |v: Vec<String>| v.iter().map(|s| js_string(s)).collect::<Vec<_>>().join(", ");
    if !theme.text.is_empty() {
        theme_lines.push(format!("      text: [{}],", list(theme.text.iter().map(|t| t.name.clone()).collect())));
    }
    let shadows: Vec<String> = theme.shadows.iter().filter(|(n, _)| n != "default").map(|(n, _)| n.clone()).collect();
    if !shadows.is_empty() {
        theme_lines.push(format!("      shadow: [{}],", list(shadows)));
    }
    let radii: Vec<String> = theme.radii.iter().filter(|(n, _)| n != "default").map(|(n, _)| n.clone()).collect();
    if !radii.is_empty() {
        theme_lines.push(format!("      radius: [{}],", list(radii)));
    }
    let merge = if theme_lines.is_empty() {
        "const merge = extendTailwindMerge({});\n".to_string()
    } else {
        format!("const merge = extendTailwindMerge({{\n  extend: {{\n    theme: {{\n{}\n    }},\n  }},\n}});\n", theme_lines.join("\n"))
    };
    format!(
        "import {{ extendTailwindMerge }} from \"tailwind-merge\";\n\n{}\nexport function cn(...classes: Array<string | false | null | undefined>) {{\n  return merge(classes.filter(Boolean).join(\" \"));\n}}\n",
        merge
    )
}

pub struct Library {
    pub models: Vec<Model>,
    pub calls: HashMap<(usize, usize), Call>,
    pub instances: usize,
}

pub fn library(input: &Input, theme: &Theme, assets: &Assets) -> Library {
    let doc = &input.loaded.doc;
    let mut lib = Library { models: Vec::new(), calls: HashMap::new(), instances: 0 };
    let mut per_comp: BTreeMap<String, Vec<(usize, usize, Vec<String>, usize)>> = BTreeMap::new();
    let mut prepared: Vec<(style::Ctx, Vec<Vec<Decl>>)> = Vec::new();
    for (si, s) in input.scenes.iter().enumerate() {
        let cx = style::ctx_explicit(s);
        let decls: Vec<Vec<Decl>> = (0..s.nodes.len()).map(|i| style::node(s, i, &cx)).collect();
        for (i, n) in s.nodes.iter().enumerate() {
            let Some(c) = &n.el.component else { continue };
            if i == 0 {
                continue;
            }
            lib.instances += 1;
            let Some(def) = doc.components.iter().find(|d| &d.name == c) else { continue };
            if n.el.inner {
                continue;
            }
            if let Some((args, extra, kids)) = instance_args(doc, def, n.el.id) {
                if !extra {
                    per_comp.entry(c.clone()).or_default().push((si, i, args, kids));
                }
            }
        }
        prepared.push((cx, decls));
    }
    for (c, list) in per_comp {
        let Some(def) = doc.components.iter().find(|d| d.name == c) else { continue };
        let uses: Vec<Vec<String>> = list.iter().map(|(_, _, a, _)| a.clone()).collect();
        let with_slot = list.iter().any(|(_, _, _, k)| *k > 0);
        let Some(model) = build_model(input, def, &uses, theme, with_slot) else { continue };
        let mut any = false;
        let mut model = model;
        for (si, i, args, kids) in &list {
            let s = input.scenes[*si];
            let (cx, decls) = &prepared[*si];
            let mut actual = snapshot(s, cx, decls, *i, theme);
            let mut children = Vec::new();
            match model.slot {
                Some((li, k)) => match prune(&actual, li, k, *kids) {
                    Some((a, c)) => {
                        actual = a;
                        children = c;
                    }
                    None => continue,
                },
                None if *kids > 0 => continue,
                None => {}
            }
            if let Some(cls) = model.validate(args, &actual) {
                let src_of = |v: &str| assets.images.iter().find(|im| im.src == v).map(|im| im.path.clone());
                lib.calls.insert((*si, *i), Call { open: call(&model, args, &cls, &src_of), name: model.name.clone(), children });
                any = true;
            }
        }
        if any {
            for l in &mut model.layers {
                if l.src.is_none() {
                    if let Some(im) = l.snap.src.as_deref().and_then(|v| assets.images.iter().find(|im| im.src == v)) {
                        l.snap.src = Some(im.path.clone());
                    }
                }
            }
            lib.models.push(model);
        }
    }
    lib
}

pub struct Call {
    pub open: String,
    pub name: String,
    pub children: Vec<usize>,
}

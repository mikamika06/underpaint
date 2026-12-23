use crate::ast::{Component, Doc, Node, Style};
use crate::value::*;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Screen,
    Frame,
    Text,
    Rect,
    Image,
    Icon,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Screen => "screen",
            Kind::Frame => "frame",
            Kind::Text => "text",
            Kind::Rect => "rect",
            Kind::Image => "image",
            Kind::Icon => "icon",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dir {
    Row,
    Col,
    Stack,
    Grid,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Track {
    Px(f32),
    Fr(f32),
    Auto,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Pin {
    #[default]
    Start,
    End,
    Both,
    Center,
    Scale,
}

pub fn parse_tracks(v: &str) -> Result<Vec<Track>, String> {
    let v = v.trim();
    if let Ok(n) = v.parse::<u32>() {
        if n == 0 || n > 64 {
            return Err("cols needs 1 to 64 columns".into());
        }
        return Ok(vec![Track::Fr(1.0); n as usize]);
    }
    let mut out = Vec::new();
    for part in v.split(|c: char| c == ',' || c.is_whitespace()).filter(|p| !p.is_empty()) {
        let p = part.to_ascii_lowercase();
        if p == "auto" || p == "hug" {
            out.push(Track::Auto);
        } else if let Some(f) = p.strip_suffix("fr") {
            let f: f32 = if f.is_empty() { 1.0 } else { f.parse().map_err(|_| format!("`{}` is not a track; write 240, 1fr or auto", part))? };
            out.push(Track::Fr(f.max(0.0)));
        } else if p == "fill" {
            out.push(Track::Fr(1.0));
        } else {
            out.push(Track::Px(parse_num(&p).map_err(|_| format!("`{}` is not a track; write 240, 1fr or auto", part))?.max(0.0)));
        }
    }
    if out.is_empty() {
        return Err("write cols=3 or cols=240,1fr,2fr".into());
    }
    Ok(out)
}

fn parse_pin(v: &str, horizontal: bool) -> Result<Pin, String> {
    let v = v.trim().to_ascii_lowercase();
    Ok(match (v.as_str(), horizontal) {
        ("left" | "start", true) | ("top" | "start", false) => Pin::Start,
        ("right" | "end", true) | ("bottom" | "end", false) => Pin::End,
        ("lr" | "left-right" | "leftright" | "both" | "stretch", true) | ("tb" | "top-bottom" | "topbottom" | "both" | "stretch", false) => Pin::Both,
        ("center" | "centre" | "middle", _) => Pin::Center,
        ("scale", _) => Pin::Scale,
        (_, true) => return Err("ch must be left, right, lr, center or scale".into()),
        (_, false) => return Err("cv must be top, bottom, tb, center or scale".into()),
    })
}

pub fn parse_range(v: &str) -> Result<(f32, f32), String> {
    let bad = || "write responsive=320..430 (narrowest..widest width in px)".to_string();
    let (a, b) = v.split_once("..").ok_or_else(bad)?;
    let a = parse_num(a.trim()).map_err(|_| bad())?;
    let b = parse_num(b.trim()).map_err(|_| bad())?;
    if !(a >= 1.0 && b >= a && b <= MAX_SIDE) {
        return Err(bad());
    }
    Ok((a, b))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Align {
    Start,
    Center,
    End,
    Stretch,
    Baseline,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Justify {
    Start,
    Center,
    End,
    Between,
    Around,
    Evenly,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fit {
    Cover,
    Contain,
    Fill,
}

#[derive(Clone, Debug)]
pub struct El {
    pub id: u32,
    pub inner: bool,
    pub kind: Kind,
    pub src_kind: String,
    pub name: Option<String>,
    pub component: Option<String>,
    pub line: usize,
    pub w: SizeSpec,
    pub h: SizeSpec,
    pub minw: Option<f32>,
    pub maxw: Option<f32>,
    pub minh: Option<f32>,
    pub maxh: Option<f32>,
    pub dir: Dir,
    pub gap: f32,
    pub row_gap: Option<f32>,
    pub pad: [f32; 4],
    pub align: Align,
    pub justify: Justify,
    pub wrap: bool,
    pub abs: bool,
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub right: Option<f32>,
    pub bottom: Option<f32>,
    pub self_align: Option<Align>,
    pub grow: Option<f32>,
    pub aspect: Option<f32>,
    pub clip: bool,
    pub fill: Option<Paint>,
    pub stroke: Option<(f32, Color)>,
    pub radius: [f32; 4],
    pub shadows: Vec<Shadow>,
    pub opacity: f32,
    pub visible: bool,
    pub text: Option<String>,
    pub font_size: f32,
    pub weight: f32,
    pub line_height: Option<f32>,
    pub color: Color,
    pub color_set: bool,
    pub text_align: TextAlign,
    pub max_lines: Option<usize>,
    pub tracking: f32,
    pub underline: bool,
    pub strike: bool,
    pub upper: bool,
    pub src: Option<String>,
    pub fit: Fit,
    pub alt: Option<String>,
    pub icon: Option<String>,
    pub icon_stroke: f32,
    pub colors: Vec<Color>,
    pub role: Option<String>,
    pub label: Option<String>,
    pub overlap_ok: bool,
    pub ignore: Vec<String>,
    pub authored: Vec<(String, f32)>,
    pub children: Vec<El>,
    pub font_family: Option<String>,
    pub italic: bool,
    pub text_case: crate::text::Case,
    pub features: Vec<crate::text::Feature>,
    pub text_justify: bool,
    pub valign: crate::text::VAlign,
    pub spans: Vec<crate::text::Span>,
    pub fills: Vec<Paint>,
    pub stroke_align: crate::paint::StrokeAlign,
    pub stroke_align_set: bool,
    pub dash: Vec<f32>,
    pub stroke_sides: [bool; 4],
    pub cap: tiny_skia::LineCap,
    pub join: tiny_skia::LineJoin,
    pub inner_shadows: Vec<Shadow>,
    pub blur: f32,
    pub bgblur: f32,
    pub blend: crate::paint::Blend,
    pub rotate: f32,
    pub shape: Option<crate::shapes::Shape>,
    pub chart: Option<crate::chart::Chart>,
    pub cols: Vec<Track>,
    pub rows: Vec<Track>,
    pub col_gap: Option<f32>,
    pub span: u16,
    pub rowspan: u16,
    pub col: Option<u16>,
    pub row: Option<u16>,
    pub ch: Pin,
    pub cv: Pin,
    pub design_w: Option<f32>,
    pub design_h: Option<f32>,
    pub responsive: Option<(f32, f32)>,
}

impl El {
    pub fn new(kind: Kind) -> El {
        El {
            id: 0,
            inner: false,
            kind,
            src_kind: kind.as_str().to_string(),
            name: None,
            component: None,
            line: 0,
            w: SizeSpec::Hug,
            h: SizeSpec::Hug,
            minw: None,
            maxw: None,
            minh: None,
            maxh: None,
            dir: Dir::Col,
            gap: 0.0,
            row_gap: None,
            pad: [0.0; 4],
            align: Align::Start,
            justify: Justify::Start,
            wrap: false,
            abs: false,
            x: None,
            y: None,
            right: None,
            bottom: None,
            self_align: None,
            grow: None,
            aspect: None,
            clip: false,
            fill: None,
            stroke: None,
            radius: [0.0; 4],
            shadows: Vec::new(),
            opacity: 1.0,
            visible: true,
            text: None,
            font_size: 16.0,
            weight: 400.0,
            line_height: None,
            color: Color::rgba8(0x11, 0x18, 0x27, 255),
            color_set: false,
            text_align: TextAlign::Left,
            max_lines: None,
            tracking: 0.0,
            underline: false,
            strike: false,
            upper: false,
            src: None,
            fit: Fit::Cover,
            alt: None,
            icon: None,
            icon_stroke: 2.0,
            colors: Vec::new(),
            role: None,
            label: None,
            overlap_ok: false,
            ignore: Vec::new(),
            authored: Vec::new(),
            children: Vec::new(),
            font_family: None,
            italic: false,
            text_case: crate::text::Case::None,
            features: Vec::new(),
            text_justify: false,
            valign: crate::text::VAlign::Top,
            spans: Vec::new(),
            fills: Vec::new(),
            stroke_align: crate::paint::StrokeAlign::Inside,
            stroke_align_set: false,
            dash: Vec::new(),
            stroke_sides: [true; 4],
            cap: tiny_skia::LineCap::Butt,
            join: tiny_skia::LineJoin::Miter,
            inner_shadows: Vec::new(),
            blur: 0.0,
            bgblur: 0.0,
            blend: crate::paint::Blend::Normal,
            rotate: 0.0,
            shape: None,
            chart: None,
            cols: Vec::new(),
            rows: Vec::new(),
            col_gap: None,
            span: 1,
            rowspan: 1,
            col: None,
            row: None,
            ch: Pin::Start,
            cv: Pin::Start,
            design_w: None,
            design_h: None,
            responsive: None,
        }
    }

    pub fn paint_list(&self) -> Vec<Paint> {
        if !self.fills.is_empty() {
            self.fills.clone()
        } else {
            self.fill.clone().into_iter().collect()
        }
    }

    pub fn has_text(&self) -> bool {
        !self.text.as_deref().unwrap_or("").is_empty() || self.spans.iter().any(|s| !s.text.is_empty())
    }

    pub fn needs_layer(&self) -> bool {
        self.opacity < 0.999 || self.blend != crate::paint::Blend::Normal || self.blur > 0.0
    }

    pub fn text_wraps(&self) -> bool {
        self.kind == Kind::Text && (!matches!(self.w, SizeSpec::Hug) || self.maxw.is_some())
    }

    pub fn effective_line_height(&self) -> f32 {
        match self.line_height {
            Some(v) if v > 0.0 && v <= 4.0 => (v * self.font_size).round(),
            Some(v) => v,
            None => default_line_height(self.font_size),
        }
    }

    pub fn is_interactive(&self) -> bool {
        matches!(
            self.role.as_deref(),
            Some("button")
                | Some("link")
                | Some("input")
                | Some("textbox")
                | Some("checkbox")
                | Some("radio")
                | Some("switch")
                | Some("toggle")
                | Some("tab")
                | Some("menuitem")
                | Some("option")
                | Some("slider")
                | Some("select")
                | Some("icon-button")
        )
    }
}

pub fn default_line_height(size: f32) -> f32 {
    let v = (size * 1.4 / 4.0).round() * 4.0;
    v.max(size + 4.0)
}

#[derive(Clone, Debug)]
pub struct Diag {
    pub line: usize,
    pub path: String,
    pub msg: String,
    pub error: bool,
}

#[derive(Clone, Debug)]
pub struct Screen {
    pub id: u32,
    pub name: String,
    pub w: f32,
    pub h: SizeSpec,
    pub grid: f32,
    pub target: f32,
    pub responsive: Option<(f32, f32)>,
    pub root: El,
    pub diags: Vec<Diag>,
}

const V1_ALIASES: &[&str] = &[
    "width", "height", "min-w", "max-w", "min-h", "max-h", "dir", "direction", "spacing", "row-gap", "padding", "p",
    "padx", "pady", "items", "text-align", "position", "left", "top", "flex", "ratio", "overflow", "bg", "background",
    "border", "stroke-width", "rounded", "corner", "hidden", "font-size", "font-weight", "line-height", "leading", "fg",
    "lines", "clamp", "letter-spacing", "ls", "aria-label", "tap", "icon", "family", "font-family", "backdrop-blur",
    "mix-blend-mode", "rotation", "type", "values", "cap", "join",
];

pub fn is_prop_name(k: &str) -> bool {
    let low = k.to_ascii_lowercase();
    crate::hints::PROPS.contains(&low.as_str()) || V1_ALIASES.contains(&low.as_str())
}

#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub default: String,
    pub choices: Option<Vec<String>>,
}

pub fn variant_choices(v: &str) -> Option<Vec<String>> {
    if !v.contains('|') {
        return None;
    }
    let parts: Vec<String> = v.split('|').map(|x| x.trim().to_string()).collect();
    if parts.iter().all(|p| !p.is_empty() && !p.contains(char::is_whitespace)) {
        Some(parts)
    } else {
        None
    }
}

pub fn comp_params(c: &Component) -> Vec<Param> {
    c.params
        .iter()
        .map(|(k, v)| {
            let choices = variant_choices(v);
            let default = choices.as_ref().map(|c| c[0].clone()).unwrap_or_else(|| v.clone());
            Param { name: k.clone(), default, choices }
        })
        .collect()
}

pub fn truthy(v: &str) -> bool {
    !matches!(v.trim().to_ascii_lowercase().as_str(), "" | "false" | "0" | "no" | "off" | "none" | "null")
}

fn split_top<'s>(e: &'s str, op: &str) -> Option<(&'s str, &'s str)> {
    let b = e.as_bytes();
    let mut quoted = false;
    let mut i = 0;
    while i + op.len() <= b.len() {
        if b[i] == b'"' || b[i] == b'\'' {
            quoted = !quoted;
        } else if !quoted && e.is_char_boundary(i) && e[i..].starts_with(op) {
            return Some((&e[..i], &e[i + op.len()..]));
        }
        i += 1;
    }
    None
}

fn operand(s: &str, args: &HashMap<String, String>, literal: bool) -> Result<String, String> {
    let t = s.trim();
    if let Some(v) = args.get(t) {
        return Ok(v.clone());
    }
    if t.len() >= 2 && ((t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\''))) {
        return Ok(t[1..t.len() - 1].to_string());
    }
    if literal || t == "true" || t == "false" || t.parse::<f64>().is_ok() {
        return Ok(t.to_string());
    }
    if t.starts_with('!') {
        return eval_expr(t, args);
    }
    Err(t.to_string())
}

pub fn eval_expr(e: &str, args: &HashMap<String, String>) -> Result<String, String> {
    let e = e.trim();
    if let Some(v) = args.get(e) {
        return Ok(v.clone());
    }
    if let Some((c, rest)) = split_top(e, "?") {
        if let Some((a, b)) = split_top(rest, " : ").or_else(|| split_top(rest, ":")) {
            let cv = eval_expr(c, args)?;
            return if truthy(&cv) { operand(a, args, true) } else { operand(b, args, true) };
        }
    }
    if let Some((a, b)) = split_top(e, "||") {
        let x = truthy(&eval_expr(a, args)?) || truthy(&eval_expr(b, args)?);
        return Ok(x.to_string());
    }
    if let Some((a, b)) = split_top(e, "&&") {
        let x = truthy(&eval_expr(a, args)?) && truthy(&eval_expr(b, args)?);
        return Ok(x.to_string());
    }
    if let Some((a, b)) = split_top(e, "!=") {
        return Ok((operand(a, args, false)? != operand(b, args, true)?).to_string());
    }
    if let Some((a, b)) = split_top(e, "==") {
        return Ok((operand(a, args, false)? == operand(b, args, true)?).to_string());
    }
    if let Some(r) = e.strip_prefix('!') {
        return Ok((!truthy(&eval_expr(r, args)?)).to_string());
    }
    if e == "true" || e == "false" {
        return Ok(e.to_string());
    }
    Err(e.to_string())
}

fn looks_like_expr(k: &str) -> bool {
    !k.trim().is_empty() && k.chars().all(|c| c.is_alphanumeric() || " _-.!=&|?:'\"$#".contains(c))
}

fn subst_str(s: &str, args: &HashMap<String, String>, bad: &mut Vec<String>) -> String {
    if !s.contains('{') {
        return s.to_string();
    }
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('{') {
        if i > 0 && rest.as_bytes()[i - 1] == b'\\' {
            out.push_str(&rest[..i - 1]);
            out.push('{');
            rest = &rest[i + 1..];
            continue;
        }
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find('}') {
            Some(j) => {
                let key = &after[..j];
                match eval_expr(key, args) {
                    Ok(v) => out.push_str(&v),
                    Err(name) => {
                        if looks_like_expr(key) {
                            bad.push(name);
                        }
                        out.push('{');
                        out.push_str(key);
                        out.push('}');
                    }
                }
                rest = &after[j + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn subst_params(n: &mut Node, args: &HashMap<String, String>, bad: &mut Vec<(usize, String)>) {
    let mut b = Vec::new();
    if let Some(c) = &n.content {
        n.content = Some(subst_str(c, args, &mut b));
    }
    for p in n.props.iter_mut() {
        p.1 = subst_str(&p.1, args, &mut b);
    }
    for name in b {
        bad.push((n.line, name));
    }
    for c in n.children.iter_mut() {
        subst_params(c, args, bad);
    }
}

fn seg_of(n: &Node) -> &str {
    n.name.as_deref().unwrap_or(&n.kind)
}

fn split_seg(seg: &str) -> (&str, Option<usize>) {
    let s = seg.trim();
    if let Some(open) = s.find(['[', '#']) {
        let base = &s[..open];
        let num = s[open + 1..].trim_end_matches(']');
        if let Ok(k) = num.parse::<usize>() {
            return (base, Some(k));
        }
    }
    (s, None)
}

fn child_by_seg(n: &Node, seg: &str) -> Option<usize> {
    let (base, k) = split_seg(seg);
    let mut count = 0;
    for (i, c) in n.children.iter().enumerate() {
        if seg_of(c) == base {
            count += 1;
            if k.map(|k| k == count).unwrap_or(true) {
                return Some(i);
            }
        }
    }
    None
}

pub(crate) fn find_seg_path(n: &Node, seg: &str) -> Option<Vec<usize>> {
    if let Some(i) = child_by_seg(n, seg) {
        return Some(vec![i]);
    }
    for (i, c) in n.children.iter().enumerate() {
        if c.is_instance() {
            continue;
        }
        if let Some(mut p) = find_seg_path(c, seg) {
            p.insert(0, i);
            return Some(p);
        }
    }
    None
}

fn node_at_path<'n>(n: &'n mut Node, path: &[usize]) -> &'n mut Node {
    let mut cur = n;
    for &i in path {
        cur = &mut cur.children[i];
    }
    cur
}

fn layer_names(root: &Node) -> String {
    let mut names: Vec<String> = Vec::new();
    root.walk(&mut |x| {
        if let Some(nm) = &x.name {
            if !names.contains(nm) {
                names.push(nm.clone());
            }
        }
    });
    names.join(", ")
}

pub fn set_layer(root: &mut Node, key: &str, v: &str, apply: bool) -> Result<(), String> {
    let (path, prop) = match key.rfind('.') {
        Some(i) if i > 0 && i + 1 < key.len() => (&key[..i], &key[i + 1..]),
        _ => return Err(format!("`{}` needs the form layer.prop", key)),
    };
    let mut segs: Vec<&str> = path.split('.').collect();
    if segs[0] == "root" || Some(segs[0]) == root.name.as_deref() {
        segs.remove(0);
    }
    let mut idx: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < segs.len() {
        let cur: &Node = {
            let mut c: &Node = root;
            for &k in &idx {
                c = &c.children[k];
            }
            c
        };
        if cur.is_instance() && !idx.is_empty() {
            let rest = format!("{}.{}", segs[i..].join("."), prop);
            if apply {
                node_at_path(root, &idx).set_prop(&rest, v);
            }
            return Ok(());
        }
        match find_seg_path(cur, segs[i]) {
            Some(p) => idx.extend(p),
            None => {
                let names = layer_names(root);
                let near = crate::hints::did_you_mean(segs[i], names.split(", ").filter(|s| !s.is_empty()), "");
                return Err(format!("no layer named `{}`{}; layers: {}", segs[i], near, names));
            }
        }
        i += 1;
    }
    if apply {
        let target = node_at_path(root, &idx);
        if prop == "text" || prop == "content" {
            target.content = Some(v.to_string());
        } else {
            target.set_prop(prop, v);
        }
    }
    Ok(())
}

fn when_matches(conds: &[(String, String)], args: &HashMap<String, String>) -> bool {
    conds.iter().all(|(k, v)| match args.get(k) {
        Some(a) => v.split('|').any(|x| {
            let x = x.trim();
            x == a || (matches!(x, "true" | "false") && truthy(a) == (x == "true"))
        }),
        None => false,
    })
}

struct Resolver<'a> {
    modes: Vec<String>,
    raw: Vec<HashMap<String, String>>,
    cache: HashMap<(usize, String), String>,
    styles: HashMap<String, &'a Style>,
    comps: HashMap<String, &'a Component>,
    checked: HashSet<String>,
    diags: Vec<Diag>,
}

fn is_token_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-' || c == '.'
}

impl<'a> Resolver<'a> {
    fn new(doc: &'a Doc) -> Resolver<'a> {
        let n = doc.tokens.modes.len().max(1);
        let mut raw = vec![HashMap::new(); n];
        for t in &doc.tokens.items {
            for (m, map) in raw.iter_mut().enumerate() {
                if let Some(v) = t.values.get(m).or(t.values.first()) {
                    map.insert(t.name.clone(), v.clone());
                }
            }
        }
        let mut r = Resolver {
            modes: doc.tokens.modes.clone(),
            raw,
            cache: HashMap::new(),
            styles: HashMap::new(),
            comps: HashMap::new(),
            checked: HashSet::new(),
            diags: Vec::new(),
        };
        for s in &doc.styles.items {
            r.styles.insert(s.name.clone(), s);
        }
        for c in &doc.components {
            r.comps.insert(c.name.clone(), c);
        }
        r
    }

    fn err(&mut self, line: usize, msg: String) {
        if self.diags.iter().any(|d| d.line == line && d.msg == msg) {
            return;
        }
        self.diags.push(Diag { line, path: String::new(), msg, error: true });
    }

    fn token_value(&mut self, name: &str, mode: usize, line: usize, depth: usize) -> Option<String> {
        let key = (mode, name.to_string());
        if let Some(v) = self.cache.get(&key) {
            return Some(v.clone());
        }
        let raw = self.raw.get(mode).and_then(|m| m.get(name)).cloned()?;
        if !raw.contains('$') {
            return Some(raw);
        }
        if depth > 8 {
            self.err(line, format!("token ${} refers to itself through other tokens", name));
            return Some(raw);
        }
        let before = self.diags.len();
        let v = self.subst_tokens(&raw, line, mode, depth + 1).unwrap_or(raw);
        if self.diags.len() == before {
            self.cache.insert(key, v.clone());
        }
        Some(v)
    }

    fn unknown_token(&mut self, name: &str, line: usize) {
        let mut names: Vec<&str> = self.raw[0].keys().map(|s| s.as_str()).collect();
        names.sort();
        let mut msg = format!("unknown token ${}", name);
        if self.styles.contains_key(name) {
            msg.push_str(&format!("; `{}` is a style: write style={}", name, name));
        } else if names.is_empty() {
            msg.push_str("; the document has no tokens block");
        } else {
            let near = crate::hints::did_you_mean(name, names.iter().copied(), "$");
            if near.is_empty() {
                let list = names.iter().take(12).map(|s| format!("${}", s)).collect::<Vec<_>>().join(", ");
                msg.push_str(&format!("; known: {}{}", list, if names.len() > 12 { ", ..." } else { "" }));
            } else {
                msg.push_str(&near);
            }
        }
        self.err(line, msg);
    }

    fn subst_tokens(&mut self, v: &str, line: usize, mode: usize, depth: usize) -> Option<String> {
        if !v.contains('$') {
            return Some(v.to_string());
        }
        let mut out = String::new();
        let mut ok = true;
        let chars: Vec<char> = v.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == '$' {
                let mut j = i + 1;
                while j < chars.len() && is_token_char(chars[j]) {
                    j += 1;
                }
                let mut name: String = chars[i + 1..j].iter().collect();
                while name.ends_with('.') {
                    name.pop();
                    j -= 1;
                }
                if name.is_empty() {
                    out.push('$');
                    i += 1;
                    continue;
                }
                match self.token_value(&name, mode, line, depth) {
                    Some(val) => out.push_str(&val),
                    None => {
                        self.unknown_token(&name, line);
                        ok = false;
                    }
                }
                i = j;
            } else {
                out.push(chars[i]);
                i += 1;
            }
        }
        if ok {
            Some(out)
        } else {
            None
        }
    }

    fn check_component(&mut self, comp: &Component, params: &[Param]) {
        if !self.checked.insert(comp.name.clone()) {
            return;
        }
        let names: Vec<&str> = params.iter().map(|p| p.name.as_str()).collect();
        for w in &comp.whens {
            for (k, v) in &w.conds {
                match params.iter().find(|p| &p.name == k) {
                    None => {
                        let near = crate::hints::did_you_mean(k, names.iter().copied(), "");
                        self.err(w.line, format!("when {}={}: component {} has no parameter `{}`{}; parameters: {}", k, v, comp.name, k, near, names.join(", ")));
                    }
                    Some(p) => {
                        if let Some(ch) = &p.choices {
                            for x in v.split('|') {
                                if !ch.iter().any(|c| c == x.trim()) {
                                    let near = crate::hints::did_you_mean(x.trim(), ch.iter().map(|s| s.as_str()), "");
                                    self.err(w.line, format!("when {}={}: {} is one of {}{}", k, v, k, ch.join(", "), near));
                                }
                            }
                        }
                    }
                }
            }
            let mut scratch = comp.root.clone();
            for l in &w.lines {
                for (k, v) in &l.sets {
                    if let Err(m) = set_layer(&mut scratch, k, v, false) {
                        self.err(l.line, format!("when {}: component {} has {}", k, comp.name, m));
                    }
                }
            }
        }
    }

    fn expand(&mut self, node: &Node, depth: usize) -> Node {
        if depth > 24 {
            self.err(node.line, "components nest too deep (cycle?)".into());
            return Node::new("frame");
        }
        if !node.is_instance() {
            let mut n = node.clone();
            n.children = node.children.iter().map(|c| self.expand(c, depth + 1)).collect();
            return n;
        }
        let comp = match self.comps.get(&node.kind) {
            Some(c) => *c,
            None => {
                let mut names: Vec<&str> = self.comps.keys().map(|s| s.as_str()).collect();
                names.sort();
                let near = crate::hints::did_you_mean(&node.kind, names.iter().copied(), "");
                let msg = if names.is_empty() {
                    format!("unknown component {}; define it first: component {} ... (or use a frame kind such as row, col or stack)", node.kind, node.kind)
                } else {
                    format!("unknown component {}{}; defined: {}", node.kind, near, names.join(", "))
                };
                self.err(node.line, msg);
                let mut n = node.clone();
                n.kind = "frame".into();
                n.children = node.children.iter().map(|c| self.expand(c, depth + 1)).collect();
                return n;
            }
        };
        let params = comp_params(comp);
        self.check_component(comp, &params);
        let mut args: HashMap<String, String> = params.iter().map(|p| (p.name.clone(), p.default.clone())).collect();
        let mut root = comp.root.clone();
        if let Some(c) = &node.content {
            match params.iter().find(|p| p.choices.is_none()) {
                Some(p) => {
                    args.insert(p.name.clone(), c.clone());
                }
                None => {
                    if let Some(t) = find_first_text(&mut root) {
                        t.content = Some(c.clone());
                    }
                }
            }
        }
        let mut root_over: Vec<(String, String)> = Vec::new();
        let mut deep_over: Vec<(String, String)> = Vec::new();
        for (k, v) in &node.props {
            if let Some(p) = params.iter().find(|p| &p.name == k) {
                if let Some(ch) = &p.choices {
                    if !ch.iter().any(|c| c == v) {
                        let near = crate::hints::did_you_mean(v, ch.iter().map(|s| s.as_str()), "");
                        self.err(node.line, format!("{} {}={}: {} is one of {}{}", comp.name, k, v, k, ch.join(", "), near));
                    }
                }
                args.insert(k.clone(), v.clone());
            } else if k.contains('.') && !k.starts_with('.') {
                deep_over.push((k.clone(), v.clone()));
            } else if k.starts_with("__") || is_prop_name(k) {
                root_over.push((k.clone(), v.clone()));
            } else if let Some(h) = crate::hints::css_hint(k, v) {
                self.err(node.line, format!("{}={}: unknown property `{}`: {}", k, v, k, h));
            } else {
                let names: Vec<&str> = params.iter().map(|p| p.name.as_str()).collect();
                let near = crate::hints::did_you_mean(k, names.iter().copied().chain(crate::hints::PROPS.iter().copied()), "");
                let list = if names.is_empty() { "it has none".to_string() } else { format!("parameters: {}", names.join(", ")) };
                self.err(node.line, format!("{}={}: component {} has no parameter `{}` and it is not a property{}; {}", k, v, comp.name, k, near, list));
            }
        }
        for w in &comp.whens {
            if when_matches(&w.conds, &args) {
                for l in &w.lines {
                    for (k, v) in &l.sets {
                        let _ = set_layer(&mut root, k, v, true);
                    }
                }
            }
        }
        let mut bad = Vec::new();
        subst_params(&mut root, &args, &mut bad);
        if !bad.is_empty() {
            let names: Vec<&str> = params.iter().map(|p| p.name.as_str()).collect();
            for (line, b) in bad {
                let near = crate::hints::did_you_mean(&b, names.iter().copied(), "");
                let list = if names.is_empty() { "it has none".to_string() } else { format!("parameters: {}", names.join(", ")) };
                self.err(line, format!("{{{}}}: component {} has no parameter `{}`{}; {}", b, comp.name, b, near, list));
            }
        }
        for (k, v) in root_over {
            root.set_prop(&k, &v);
        }
        for (k, v) in deep_over {
            if let Err(m) = set_layer(&mut root, &k, &v, true) {
                self.err(node.line, format!("override `{}`: component {} has {}", k, comp.name, m));
            }
        }
        let spliced = splice_slot(&mut root, &node.children);
        if !spliced && !node.children.is_empty() {
            let kids = node.children.clone();
            match find_seg_path(&root, "slot") {
                Some(p) => node_at_path(&mut root, &p).children = kids,
                None => root.children.extend(kids),
            }
        }
        root.name = Some(node.name.clone().unwrap_or_else(|| comp.name.clone()));
        root.set_prop("__component", &comp.name);
        root.line = node.line;
        root.id = node.id;
        let mut out = self.expand(&root, depth + 1);
        let mut own: HashSet<u32> = HashSet::new();
        for c in &node.children {
            c.walk(&mut |x| {
                own.insert(x.id);
            });
        }
        let inst = (node.id & !INNER) | INNER;
        for c in out.children.iter_mut() {
            mark_inner(c, inst, &own);
        }
        out
    }

    fn style_item(&mut self, it: &str, pre: &mut Vec<(String, String)>, keep: &mut Vec<String>, line: usize, depth: usize) {
        let it = it.trim();
        if it.is_empty() {
            return;
        }
        let bare = it.trim_start_matches('$');
        if let Some(st) = self.styles.get(bare).copied() {
            if it.starts_with('$') && self.raw[0].contains_key(bare) {
                keep.push(it.to_string());
                return;
            }
            for (k, v) in &st.props {
                if k == "style" && depth < 6 {
                    for sub in v.split(',') {
                        self.style_item(sub, pre, keep, st.line, depth + 1);
                    }
                } else {
                    pre.retain(|(pk, _)| pk != k);
                    pre.push((k.clone(), v.clone()));
                }
            }
            return;
        }
        if it.starts_with('$') || it.starts_with(|c: char| c.is_ascii_digit()) {
            keep.push(it.to_string());
            return;
        }
        if self.raw[0].contains_key(it) {
            keep.push(format!("${}", it));
            return;
        }
        let mut names: Vec<&str> = self.styles.keys().map(|s| s.as_str()).collect();
        names.sort();
        let msg = if names.is_empty() {
            format!("unknown style `{}`; define it in a styles block (styles, then `  {} size=16 weight=600`) or write a type style such as style=16/24/600", it, it)
        } else {
            format!("unknown style `{}`{}; styles: {}", it, crate::hints::did_you_mean(it, names.iter().copied(), ""), names.join(", "))
        };
        self.err(line, msg);
    }

    fn apply_styles(&mut self, n: &mut Node) {
        if let Some(v) = n.prop("style").map(|s| s.to_string()) {
            let mut pre = Vec::new();
            let mut keep = Vec::new();
            for it in v.split(',') {
                self.style_item(it, &mut pre, &mut keep, n.line, 0);
            }
            let own: Vec<(String, String)> = n.props.drain(..).filter(|(k, _)| k != "style").collect();
            pre.retain(|(k, _)| !own.iter().any(|(ok, _)| ok == k));
            n.props = pre;
            for k in keep {
                n.props.push(("style".into(), k));
            }
            n.props.extend(own);
        }
        for c in n.children.iter_mut() {
            self.apply_styles(c);
        }
    }

    fn subst_tree(&mut self, n: &mut Node, mode: usize) {
        let mode = match n.prop("mode") {
            Some(m) => match self.modes.iter().position(|x| x == m) {
                Some(i) => i,
                None => {
                    let msg = if self.modes.is_empty() {
                        format!("mode={}: the tokens block declares no modes; write tokens modes=light,dark and give each token one value per mode", m)
                    } else {
                        format!("unknown mode `{}`{}; modes: {}", m, crate::hints::did_you_mean(m, self.modes.iter().map(|s| s.as_str()), ""), self.modes.join(", "))
                    };
                    self.err(n.line, msg);
                    mode
                }
            },
            None => mode,
        };
        let line = n.line;
        let mut drop: Vec<usize> = Vec::new();
        for i in 0..n.props.len() {
            if n.props[i].1.contains('$') {
                let v = n.props[i].1.clone();
                match self.subst_tokens(&v, line, mode, 0) {
                    Some(nv) => n.props[i].1 = nv,
                    None => drop.push(i),
                }
            }
        }
        for i in drop.into_iter().rev() {
            n.props.remove(i);
        }
        for c in n.children.iter_mut() {
            self.subst_tree(c, mode);
        }
    }
}

pub const INNER: u32 = 0x8000_0000;

fn mark_inner(n: &mut Node, inst: u32, own: &HashSet<u32>) {
    if own.contains(&n.id) {
        return;
    }
    n.id = inst;
    for c in n.children.iter_mut() {
        mark_inner(c, inst, own);
    }
}

fn find_first_text(n: &mut Node) -> Option<&mut Node> {
    if n.kind == "text" {
        return Some(n);
    }
    for c in n.children.iter_mut() {
        if let Some(t) = find_first_text(c) {
            return Some(t);
        }
    }
    None
}

fn splice_slot(n: &mut Node, kids: &[Node]) -> bool {
    if let Some(pos) = n.children.iter().position(|c| c.kind == "slot" && c.name.is_none()) {
        n.children.splice(pos..pos + 1, kids.iter().cloned());
        return true;
    }
    n.children.iter_mut().any(|c| splice_slot(c, kids))
}

pub(crate) fn kind_of(src: &str) -> Option<(Kind, Option<Dir>)> {
    Some(match src {
        "screen" => (Kind::Screen, Some(Dir::Col)),
        "frame" | "box" | "div" | "group" | "view" | "section" | "card" => (Kind::Frame, None),
        "row" | "hstack" => (Kind::Frame, Some(Dir::Row)),
        "col" | "column" | "vstack" => (Kind::Frame, Some(Dir::Col)),
        "stack" | "zstack" | "layers" | "overlay" => (Kind::Frame, Some(Dir::Stack)),
        "grid" => (Kind::Frame, Some(Dir::Grid)),
        "free" => (Kind::Frame, Some(Dir::None)),
        "rect" | "rectangle" | "shape" => (Kind::Rect, None),
        "spacer" => (Kind::Frame, None),
        "slot" => (Kind::Frame, Some(Dir::Col)),
        "divider" | "hr" => (Kind::Rect, None),
        "line" | "ellipse" | "circle" | "oval" | "polygon" | "star" | "path" | "vector" | "chart" => (Kind::Rect, None),
        "text" | "label" | "p" | "h1" | "h2" | "h3" => (Kind::Text, None),
        "image" | "img" | "photo" | "avatar" => (Kind::Image, None),
        "icon" => (Kind::Icon, None),
        _ => return None,
    })
}


fn grid_count(v: &str, what: &str) -> Result<u16, String> {
    match v.trim().parse::<u16>() {
        Ok(n) if (1..=64).contains(&n) => Ok(n),
        _ => Err(format!("{} takes a whole number from 1 (columns and rows count from 1)", what)),
    }
}

fn to_align(v: &str) -> Result<Align, String> {
    Ok(match v.trim().to_ascii_lowercase().as_str() {
        "start" | "top" | "left" | "flex-start" | "leading" => Align::Start,
        "center" | "middle" | "centre" => Align::Center,
        "end" | "bottom" | "right" | "flex-end" | "trailing" => Align::End,
        "stretch" | "fill" => Align::Stretch,
        "baseline" => Align::Baseline,
        other => return Err(format!("align must be start, center, end, stretch or baseline, found `{}`", other)),
    })
}

fn to_justify(v: &str) -> Result<Justify, String> {
    Ok(match v.trim().to_ascii_lowercase().as_str() {
        "start" | "top" | "left" | "flex-start" => Justify::Start,
        "center" | "middle" => Justify::Center,
        "end" | "bottom" | "right" | "flex-end" => Justify::End,
        "between" | "space-between" => Justify::Between,
        "around" | "space-around" => Justify::Around,
        "evenly" | "space-evenly" => Justify::Evenly,
        other => return Err(format!("justify must be start, center, end, between, around or evenly, found `{}`", other)),
    })
}

struct Ctx<'r, 'a> {
    r: &'r mut Resolver<'a>,
}

impl<'r, 'a> Ctx<'r, 'a> {
    fn warn(&mut self, line: usize, msg: String) {
        if self.r.diags.iter().any(|d| d.line == line && d.msg == msg) {
            return;
        }
        self.r.diags.push(Diag { line, path: String::new(), msg, error: true });
    }

    fn convert(&mut self, n: &Node, parent_dir: Dir, inherited_color: Option<Color>) -> El {
        let (kind, dir) = match kind_of(&n.kind) {
            Some(k) => k,
            None => {
                self.warn(n.line, format!("unknown node kind `{}`{}; use screen, row, col, stack, frame, rect, text, image, icon or a Component", n.kind, crate::hints::kind_hint(&n.kind)));
                (Kind::Frame, None)
            }
        };
        let mut e = El::new(kind);
        e.id = n.id & !INNER;
        e.inner = n.id & INNER != 0;
        e.src_kind = n.kind.clone();
        e.name = n.name.clone();
        e.line = n.line;
        if let Some(d) = dir {
            e.dir = d;
        }
        match n.kind.as_str() {
            "spacer" => {
                e.grow = Some(1.0);
            }
            "divider" | "hr" => {
                e.fill = Some(Paint::Solid(Color::rgba8(0xE5, 0xE7, 0xEB, 255)));
                let has_w = n.prop("w").is_some() || n.prop("width").is_some();
                let has_h = n.prop("h").is_some() || n.prop("height").is_some();
                let vertical = if has_w != has_h { has_h } else { parent_dir == Dir::Row };
                if vertical {
                    e.w = SizeSpec::Fixed(1.0);
                    e.h = SizeSpec::Fill;
                } else {
                    e.w = SizeSpec::Fill;
                    e.h = SizeSpec::Fixed(1.0);
                }
            }
            "h1" => {
                e.font_size = 32.0;
                e.weight = 700.0;
            }
            "h2" => {
                e.font_size = 24.0;
                e.weight = 700.0;
            }
            "h3" => {
                e.font_size = 20.0;
                e.weight = 600.0;
            }
            _ => {}
        }
        if kind == Kind::Icon {
            e.w = SizeSpec::Fixed(24.0);
            e.h = SizeSpec::Fixed(24.0);
            e.icon = n.content.clone();
        }
        if kind == Kind::Image {
            e.src = n.content.clone();
        }
        if kind == Kind::Text {
            e.text = Some(n.content.clone().unwrap_or_default());
            if let Some(c) = inherited_color {
                e.color = c;
            }
        }
        if kind == Kind::Icon {
            if let Some(c) = inherited_color {
                e.color = c;
            }
        }
        let mut style_applied = false;
        for (k, v) in &n.props {
            if k == "style" || (k == "font" && v.trim().starts_with(|c: char| c.is_ascii_digit())) {
                match parse_type_style(v) {
                    Ok(ts) => {
                        if let Some(s) = ts.size {
                            e.font_size = s;
                        }
                        if let Some(l) = ts.line_height {
                            e.line_height = Some(l);
                        }
                        if let Some(w) = ts.weight {
                            e.weight = w;
                        }
                        style_applied = true;
                    }
                    Err(m) => self.warn(n.line, format!("style: {}", m)),
                }
            }
        }
        let _ = style_applied;
        for (k, v) in &n.props {
            if let Err(m) = self.apply(&mut e, k, v, n) {
                self.warn(n.line, format!("{}={}: {}", k, v, m));
            }
        }
        if parent_dir == Dir::None {
            e.abs = true;
        }
        if let SizeSpec::Fixed(v) = e.w {
            e.design_w = Some(v);
        }
        if let SizeSpec::Fixed(v) = e.h {
            e.design_h = Some(v);
        }
        if parent_dir != Dir::Grid && (e.span > 1 || e.rowspan > 1 || e.col.is_some() || e.row.is_some()) {
            self.r.diags.push(Diag { line: n.line, path: String::new(), msg: "span, rowspan, col and row place a child in a grid; its parent is not a grid (write `grid cols=3` or layout=grid on the parent)".into(), error: false });
        }
        if e.kind == Kind::Image && !e.colors.is_empty() {
            if let Some(src) = e.src.as_deref().filter(|s| s.starts_with("art:")) {
                e.src = Some(crate::art::with_colors(src, &e.colors));
            }
        }
        let child_color = if e.color_set && matches!(e.kind, Kind::Frame | Kind::Screen) { Some(e.color) } else { inherited_color };
        for c in &n.children {
            if e.kind == Kind::Text && c.kind == "span" {
                let mut sp = crate::text::Span { text: c.content.clone().unwrap_or_default(), line: c.line, ..Default::default() };
                for (k, v) in &c.props {
                    if let Err(m) = sp.apply(k, v) {
                        self.warn(c.line, format!("{}={}: {}", k, v, m));
                    }
                }
                e.spans.push(sp);
                continue;
            }
            e.children.push(self.convert(c, e.dir, child_color));
        }
        self.finish_visual(&mut e, n, parent_dir);
        if e.kind == Kind::Text && e.pad.iter().any(|&p| p != 0.0) {
            self.warn(n.line, "text has no padding; put it in a row with pad (or px/py) instead".into());
            e.pad = [0.0; 4];
            e.authored.retain(|(k, _)| !matches!(k.as_str(), "pad" | "px" | "py" | "pt" | "pr" | "pb" | "pl"));
        }
        if matches!(e.kind, Kind::Rect | Kind::Text | Kind::Image | Kind::Icon) && !e.children.is_empty() {
            if e.kind == Kind::Rect {
                e.kind = Kind::Frame;
            } else {
                self.warn(n.line, format!("{} cannot have children; wrap it in a row, col or stack", e.kind.as_str()));
                e.children.clear();
            }
        }
        e
    }

    fn finish_visual(&mut self, e: &mut El, n: &Node, parent_dir: Dir) {
        if crate::shapes::shape_kind(&n.kind) {
            match crate::shapes::parse_shape(&n.kind, &n.props) {
                Ok(s) => {
                    if let Some((w, h)) = crate::shapes::path_natural_size(&s) {
                        if e.w == SizeSpec::Hug {
                            e.w = SizeSpec::Fixed(w);
                        }
                        if e.h == SizeSpec::Hug {
                            e.h = SizeSpec::Fixed(h);
                        }
                    }
                    if s == crate::shapes::Shape::Line {
                        if e.stroke.is_none() {
                            e.stroke = Some((1.0, Color::rgba8(0xE5, 0xE7, 0xEB, 255)));
                        }
                        if e.w == SizeSpec::Hug && e.h == SizeSpec::Hug {
                            if parent_dir == Dir::Row {
                                e.h = SizeSpec::Fill;
                                e.w = SizeSpec::Fixed(0.0);
                            } else {
                                e.w = SizeSpec::Fill;
                                e.h = SizeSpec::Fixed(0.0);
                            }
                        } else if e.h == SizeSpec::Hug {
                            e.h = SizeSpec::Fixed(0.0);
                        } else if e.w == SizeSpec::Hug {
                            e.w = SizeSpec::Fixed(0.0);
                        }
                    }
                    if e.w == SizeSpec::Hug && e.h == SizeSpec::Hug && matches!(s, crate::shapes::Shape::Ellipse | crate::shapes::Shape::Polygon { .. } | crate::shapes::Shape::Star { .. }) {
                        e.w = SizeSpec::Fixed(24.0);
                        e.h = SizeSpec::Fixed(24.0);
                    }
                    e.shape = Some(s);
                }
                Err(m) => self.warn(n.line, m),
            }
        }
        if n.kind == "chart" {
            match crate::chart::parse(&n.props, &e.paint_list()) {
                Ok(c) => {
                    let donut = c.kind == crate::chart::ChartKind::Donut;
                    e.chart = Some(c);
                    e.fill = None;
                    e.fills.clear();
                    e.radius = [0.0; 4];
                    if e.w == SizeSpec::Hug {
                        e.w = if donut { SizeSpec::Fixed(160.0) } else { SizeSpec::Fill };
                    }
                    if e.h == SizeSpec::Hug {
                        e.h = SizeSpec::Fixed(if donut { 160.0 } else { 120.0 });
                    }
                }
                Err(m) => self.warn(n.line, format!("chart: {}", m)),
            }
        }
    }

    fn apply(&mut self, e: &mut El, k: &str, v: &str, n: &Node) -> Result<(), String> {
        let key = k.to_ascii_lowercase();
        let num = |s: &str| parse_num(s);
        match key.as_str() {
            "w" | "width" => {
                e.w = parse_size(v)?;
                if let SizeSpec::Fixed(x) = e.w {
                    e.authored.push(("w".into(), x));
                }
            }
            "h" | "height" => {
                e.h = parse_size(v)?;
                if let SizeSpec::Fixed(x) = e.h {
                    e.authored.push(("h".into(), x));
                }
            }
            "size" => match e.kind {
                Kind::Text => e.font_size = num(v)?,
                Kind::Icon => {
                    let s = num(v)?;
                    e.w = SizeSpec::Fixed(s);
                    e.h = SizeSpec::Fixed(s);
                }
                _ => {
                    let lower = v.to_ascii_lowercase();
                    let parts: Vec<&str> = lower.split('x').collect();
                    if parts.len() == 2 {
                        e.w = SizeSpec::Fixed(num(parts[0])?);
                        e.h = SizeSpec::Fixed(num(parts[1])?);
                    } else {
                        let s = num(v)?;
                        e.w = SizeSpec::Fixed(s);
                        e.h = SizeSpec::Fixed(s);
                    }
                }
            },
            "minw" | "min-w" => e.minw = Some(num(v)?),
            "maxw" | "max-w" => e.maxw = Some(num(v)?),
            "minh" | "min-h" => e.minh = Some(num(v)?),
            "maxh" | "max-h" => e.maxh = Some(num(v)?),
            "dir" | "direction" => {
                e.dir = match v.to_ascii_lowercase().as_str() {
                    "row" | "horizontal" | "h" | "x" => Dir::Row,
                    "col" | "column" | "vertical" | "v" | "y" => Dir::Col,
                    "stack" | "z" | "none" => Dir::Stack,
                    "grid" => Dir::Grid,
                    "free" => Dir::None,
                    _ => return Err("dir must be row, col, stack, grid or free".into()),
                }
            }
            "layout" => {
                e.dir = match v.to_ascii_lowercase().as_str() {
                    "row" | "horizontal" => Dir::Row,
                    "col" | "column" | "vertical" => Dir::Col,
                    "stack" | "layers" => Dir::Stack,
                    "grid" => Dir::Grid,
                    "none" | "free" | "absolute" => Dir::None,
                    _ => return Err("layout must be row, col, stack, grid or none".into()),
                }
            }
            "cols" | "columns" => e.cols = parse_tracks(v)?,
            "rows" => e.rows = parse_tracks(v)?,
            "colgap" | "col-gap" => {
                let g = num(v)?;
                e.col_gap = Some(g);
                e.authored.push(("colgap".into(), g));
            }
            "span" | "colspan" => e.span = grid_count(v, "span")?,
            "rowspan" => e.rowspan = grid_count(v, "rowspan")?,
            "col" => e.col = Some(grid_count(v, "col")?),
            "row" => e.row = Some(grid_count(v, "row")?),
            "ch" => e.ch = parse_pin(v, true)?,
            "cv" => e.cv = parse_pin(v, false)?,
            "responsive" => e.responsive = Some(parse_range(v)?),
            "gap" | "spacing" => {
                if v == "auto" || v == "between" {
                    e.justify = Justify::Between;
                } else {
                    e.gap = num(v)?;
                    e.authored.push(("gap".into(), e.gap));
                }
            }
            "rowgap" | "row-gap" => {
                let g = num(v)?;
                e.row_gap = Some(g);
                e.authored.push(("rowgap".into(), g));
            }
            "pad" | "padding" | "p" => {
                e.pad = parse_box4(v)?;
                for (i, s) in ["pt", "pr", "pb", "pl"].iter().enumerate() {
                    e.authored.push((s.to_string(), e.pad[i]));
                }
            }
            "px" | "padx" => {
                let x = num(v)?;
                e.pad[1] = x;
                e.pad[3] = x;
                e.authored.push(("px".into(), x));
            }
            "py" | "pady" => {
                let x = num(v)?;
                e.pad[0] = x;
                e.pad[2] = x;
                e.authored.push(("py".into(), x));
            }
            "pt" => {
                e.pad[0] = num(v)?;
                e.authored.push(("pt".into(), e.pad[0]));
            }
            "pr" => {
                e.pad[1] = num(v)?;
                e.authored.push(("pr".into(), e.pad[1]));
            }
            "pb" => {
                e.pad[2] = num(v)?;
                e.authored.push(("pb".into(), e.pad[2]));
            }
            "pl" => {
                e.pad[3] = num(v)?;
                e.authored.push(("pl".into(), e.pad[3]));
            }
            "align" | "items" => {
                if e.kind == Kind::Text {
                    e.text_justify = false;
                    e.text_align = match v.to_ascii_lowercase().as_str() {
                        "left" | "start" => TextAlign::Left,
                        "center" | "middle" => TextAlign::Center,
                        "right" | "end" => TextAlign::Right,
                        "justify" => {
                            e.text_justify = true;
                            TextAlign::Left
                        }
                        _ => return Err("text align must be left, center, right or justify".into()),
                    };
                } else {
                    e.align = to_align(v)?;
                }
            }
            "text-align" => {
                e.text_justify = false;
                e.text_align = match v.to_ascii_lowercase().as_str() {
                    "left" | "start" => TextAlign::Left,
                    "center" | "middle" => TextAlign::Center,
                    "right" | "end" => TextAlign::Right,
                    "justify" => {
                        e.text_justify = true;
                        TextAlign::Left
                    }
                    _ => return Err("text-align must be left, center, right or justify".into()),
                };
            }
            "justify" => e.justify = to_justify(v)?,
            "wrap" => e.wrap = parse_bool(v)?,
            "pos" | "position" => {
                e.abs = match v.to_ascii_lowercase().as_str() {
                    "abs" | "absolute" | "fixed" => true,
                    "flow" | "auto" | "relative" | "static" => false,
                    _ => return Err("pos must be abs or flow".into()),
                }
            }
            "x" | "left" => {
                e.x = Some(num(v)?);
                e.abs = true;
                e.authored.push(("x".into(), e.x.unwrap()));
            }
            "y" | "top" => {
                e.y = Some(num(v)?);
                e.abs = true;
                e.authored.push(("y".into(), e.y.unwrap()));
            }
            "right" => {
                e.right = Some(num(v)?);
                e.abs = true;
                e.authored.push(("right".into(), e.right.unwrap()));
            }
            "bottom" => {
                e.bottom = Some(num(v)?);
                e.abs = true;
                e.authored.push(("bottom".into(), e.bottom.unwrap()));
            }
            "self" => e.self_align = Some(to_align(v)?),
            "grow" | "flex" => e.grow = Some(num(v)?),
            "aspect" | "ratio" => {
                let parts: Vec<&str> = v.split(|c| c == ':' || c == '/').collect();
                e.aspect = Some(if parts.len() == 2 { num(parts[0])? / num(parts[1])?.max(0.0001) } else { num(v)? });
            }
            "clip" => e.clip = parse_bool(v)?,
            "overflow" => e.clip = matches!(v, "hidden" | "clip"),
            "fill" | "bg" | "background" => {
                let list: Vec<Paint> = crate::paint::parse_fills(v)?.into_iter().filter(|p| p.is_visible()).collect();
                e.fill = match list.len() {
                    0 => None,
                    1 => Some(list[0].clone()),
                    _ => Some(Paint::Solid(crate::paint::composite(&list))),
                };
                e.fills = list;
            }
            "stroke" | "border" => {
                let args = split_args(v);
                let mut width = 1.0;
                let mut col = None;
                for a in args {
                    if let Ok(x) = num(&a) {
                        width = x;
                    } else if let Some(al) = crate::paint::StrokeAlign::parse(&a) {
                        e.stroke_align = al;
                        e.stroke_align_set = true;
                    } else {
                        col = Some(parse_color(&a)?);
                    }
                }
                match col {
                    Some(c) if width > 0.0 && c.a > 0.0 => e.stroke = Some((width, c)),
                    Some(_) => e.stroke = None,
                    None => return Err("stroke needs a colour, for example stroke=#E2E8F0 or stroke=2,#2563EB".into()),
                }
            }
            "sw" | "stroke-width" => {
                let x = num(v)?;
                if e.kind == Kind::Icon {
                    e.icon_stroke = x;
                } else if let Some(s) = e.stroke.as_mut() {
                    s.0 = x;
                } else {
                    e.icon_stroke = x;
                }
            }
            "radius" | "rounded" | "corner" => {
                if v == "full" || v == "pill" || v == "round" {
                    e.radius = [9999.0; 4];
                } else {
                    e.radius = parse_box4(v)?;
                }
            }
            "shadow" => e.shadows = parse_shadows(v)?,
            "opacity" => e.opacity = num(v)?.clamp(0.0, 1.0),
            "visible" => e.visible = parse_bool(v)?,
            "hidden" => e.visible = !parse_bool(v)?,
            "font-size" => e.font_size = num(v)?,
            "weight" | "font-weight" => e.weight = parse_weight(v)?,
            "lh" | "line-height" | "leading" => e.line_height = Some(num(v)?),
            "color" | "fg" => {
                e.color = parse_color(v)?;
                e.color_set = true;
            }
            "maxlines" | "lines" | "clamp" => {
                let x = num(v)?;
                e.max_lines = if x >= 1.0 { Some(x as usize) } else { None };
            }
            "tracking" | "letter-spacing" | "ls" => e.tracking = num(v)?,
            "underline" => e.underline = parse_bool(v)?,
            "strike" => e.strike = parse_bool(v)?,
            "case" => {
                e.text_case = crate::text::Case::parse(v)?;
                e.upper = e.text_case == crate::text::Case::Upper;
            }
            "src" => e.src = Some(v.to_string()),
            "colors" if e.kind == Kind::Image => {
                e.colors = split_args(v).iter().filter(|a| !a.trim().is_empty()).map(|a| parse_color(a)).collect::<Result<Vec<_>, _>>()?;
            }
            "fit" => {
                e.fit = match v.to_ascii_lowercase().as_str() {
                    "cover" | "crop" => Fit::Cover,
                    "contain" | "fit" => Fit::Contain,
                    "fill" | "stretch" => Fit::Fill,
                    _ => return Err("fit must be cover, contain or fill".into()),
                }
            }
            "alt" => e.alt = Some(v.to_string()),
            "icon" => e.icon = Some(v.to_string()),
            "role" => e.role = Some(v.to_ascii_lowercase()),
            "tap" => {
                if parse_bool(v)? && e.role.is_none() {
                    e.role = Some("button".into());
                }
            }
            "label" | "aria-label" => e.label = Some(v.to_string()),
            "overlap" => e.overlap_ok = matches!(v.to_ascii_lowercase().as_str(), "ok" | "true" | "yes" | "allow"),
            "ignore" => e.ignore.extend(v.split(',').map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty())),
            "text" => {
                if e.kind == Kind::Text {
                    e.text = Some(v.to_string());
                }
            }
            "name" => e.name = Some(v.to_string()),
            "__component" => e.component = Some(v.to_string()),
            "font" | "family" | "font-family" => {
                if !v.trim().starts_with(|c: char| c.is_ascii_digit()) {
                    let name = v.trim().trim_matches('"').to_string();
                    if !crate::fonts::is_known_family(&name) {
                        let msg = format!("font `{}` is not bundled; using Inter{}. Bundled: {}. Add your own with use font \"File.ttf\"", name, crate::fonts::suggest_family(&name), crate::fonts::bundled_families().join(", "));
                        self.r.diags.push(Diag { line: n.line, path: String::new(), msg, error: false });
                    }
                    e.font_family = Some(name);
                }
            }
            "italic" => e.italic = parse_bool(v)?,
            "valign" => e.valign = crate::text::VAlign::parse(v)?,
            "features" => e.features = crate::text::merge_features(std::mem::take(&mut e.features), crate::text::parse_features(v)?),
            "tabular" => {
                let f = crate::text::Feature { tag: *b"tnum", value: parse_bool(v)? as u32 };
                e.features = crate::text::merge_features(std::mem::take(&mut e.features), vec![f]);
            }
            "dash" => {
                e.dash = if v.trim() == "none" { Vec::new() } else { split_args(v).iter().map(|a| num(a)).collect::<Result<Vec<_>, _>>()? };
            }
            "sides" => {
                if n.kind != "polygon" {
                    e.stroke_sides = crate::paint::parse_sides(v)?;
                }
            }
            "cap" => e.cap = crate::shapes::parse_cap(v)?,
            "join" => e.join = crate::shapes::parse_join(v)?,
            "inner" => {
                if n.kind != "star" {
                    e.inner_shadows = parse_shadows(v)?;
                }
            }
            "blur" => e.blur = num(v)?.max(0.0),
            "bgblur" | "backdrop-blur" => e.bgblur = num(v)?.max(0.0),
            "blend" | "mix-blend-mode" => e.blend = crate::paint::Blend::parse(v)?,
            "rotate" | "rotation" => e.rotate = num(v)?,
            "points" | "d" | "vw" | "vh" | "kind" | "type" | "data" | "values" | "min" | "max" | "colors" | "smooth" | "barwidth" | "highlight" | "thickness" | "dots" | "gridcolor" => {}
            "device" => {
                if let Some((w, h)) = crate::doc::device_size(&v.to_ascii_lowercase()) {
                    if n.prop("w").is_none() && n.prop("width").is_none() {
                        e.w = SizeSpec::Fixed(w);
                    }
                    if n.prop("h").is_none() && n.prop("height").is_none() {
                        e.h = match h {
                            Some(h) => SizeSpec::Fixed(h),
                            None => SizeSpec::Hug,
                        };
                    }
                } else {
                    return Err("device must be iphone, iphone-se, iphone-max, android, ipad, laptop, desktop or web".into());
                }
            }
            "style" | "grid" | "target" => {}
            "mode" | "href" => {}
            _ if key.contains('.') => {}
            _ => return Err(crate::hints::unknown_prop(k, v)),
        }
        Ok(())
    }
}

pub const MAX_SIDE: f32 = 16384.0;

pub fn token_map(doc: &Doc, mode: Option<&str>) -> HashMap<String, String> {
    let mi = doc.tokens.mode_index(mode);
    let mut m = HashMap::new();
    for t in &doc.tokens.items {
        if let Some(v) = t.values.get(mi).or(t.values.first()) {
            m.insert(t.name.clone(), v.clone());
        }
    }
    m
}

pub fn subst_tokens(tokens: &HashMap<String, String>, v: &str) -> String {
    let doc = Doc::default();
    let mut r = Resolver::new(&doc);
    r.raw = vec![tokens.clone()];
    r.subst_tokens(v, 0, 0, 0).unwrap_or_else(|| v.to_string())
}

pub fn tokens_used(doc: &Doc, frame: &Node) -> HashSet<String> {
    let mut r = Resolver::new(doc);
    let mut n = r.expand(frame, 0);
    r.apply_styles(&mut n);
    let mut out = HashSet::new();
    n.walk(&mut |x| {
        for (_, v) in &x.props {
            let mut rest = v.as_str();
            while let Some(i) = rest.find('$') {
                let tail = &rest[i + 1..];
                let end = tail.find(|c: char| !is_token_char(c)).unwrap_or(tail.len());
                let name = tail[..end].trim_end_matches('.');
                if !name.is_empty() {
                    out.insert(name.to_string());
                }
                rest = &tail[end..];
            }
        }
    });
    out
}

pub fn resolve(doc: &Doc) -> Vec<Screen> {
    let frames: Vec<&Node> = doc.screens().collect();
    resolve_frames(doc, &frames, None)
}

pub fn expand_frame(doc: &Doc, frame: &Node, mode: Option<&str>) -> (Node, Vec<Diag>) {
    let mut r = Resolver::new(doc);
    let base = mode.and_then(|m| r.modes.iter().position(|x| x == m)).unwrap_or(0);
    let mut expanded = r.expand(frame, 0);
    r.apply_styles(&mut expanded);
    r.subst_tree(&mut expanded, base);
    (expanded, r.diags)
}

pub fn resolve_frames(doc: &Doc, frames: &[&Node], mode: Option<&str>) -> Vec<Screen> {
    let mut r = Resolver::new(doc);
    let base = mode.and_then(|m| r.modes.iter().position(|x| x == m)).unwrap_or(0);
    let mut out = Vec::new();
    for s in frames.iter().copied() {
        r.diags.clear();
        let mut expanded = r.expand(s, 0);
        expanded.props.retain(|(k, _)| !matches!(k.as_str(), "x" | "y" | "left" | "top"));
        r.apply_styles(&mut expanded);
        r.subst_tree(&mut expanded, base);
        let mut ctx = Ctx { r: &mut r };
        let mut root = ctx.convert(&expanded, Dir::Col, None);
        root.kind = Kind::Screen;
        let w = match root.w {
            SizeSpec::Fixed(v) => v,
            _ => {
                ctx.warn(s.line, "screen needs a fixed width, for example w=390".into());
                390.0
            }
        };
        let h = match root.h {
            SizeSpec::Fixed(v) => SizeSpec::Fixed(v),
            SizeSpec::Hug => {
                if expanded.prop("h").is_some() || expanded.prop("height").is_some() || expanded.prop("size").is_some() || expanded.prop("device").is_some() {
                    SizeSpec::Hug
                } else {
                    ctx.warn(s.line, "screen has no height; using h=844 (write h=hug for a scrolling page)".into());
                    SizeSpec::Fixed(844.0)
                }
            }
            other => other,
        };
        let w = if w > MAX_SIDE || w < 1.0 {
            ctx.warn(s.line, format!("screen width {} is outside 1..{}; using {}", fmt_px(w), MAX_SIDE, fmt_px(w.clamp(1.0, MAX_SIDE))));
            w.clamp(1.0, MAX_SIDE)
        } else {
            w
        };
        let h = match h {
            SizeSpec::Fixed(v) if v > MAX_SIDE || v < 1.0 => {
                ctx.warn(s.line, format!("screen height {} is outside 1..{}; using {}", fmt_px(v), MAX_SIDE, fmt_px(v.clamp(1.0, MAX_SIDE))));
                SizeSpec::Fixed(v.clamp(1.0, MAX_SIDE))
            }
            other => other,
        };
        root.w = SizeSpec::Fixed(w);
        root.h = h;
        if root.fill.is_none() {
            root.fill = Some(Paint::Solid(Color::WHITE));
        }
        let grid = expanded.prop("grid").and_then(|g| parse_num(g).ok()).unwrap_or(4.0);
        let target = expanded.prop("target").and_then(|g| parse_num(g).ok()).unwrap_or(44.0);
        let diags = std::mem::take(&mut ctx.r.diags);
        let responsive = root.responsive;
        out.push(Screen { id: s.id, name: s.name.clone().unwrap_or_else(|| "screen".into()), w, h, grid, target, responsive, root, diags });
    }
    out
}

pub fn merge_docs(base: &mut Doc, other: Doc) {
    let modes = if base.tokens.modes.is_empty() { other.tokens.modes.len() } else { base.tokens.modes.len() };
    let own: Vec<String> = base.tokens.items.iter().filter(|t| !base.tokens.imported.contains(&t.name)).map(|t| t.name.clone()).collect();
    let pending: Vec<String> = base.tokens.items.iter().filter(|t| t.values.len() < modes && other.tokens.get(&t.name).is_some()).map(|t| t.name.clone()).collect();
    let model = if pending.is_empty() { None } else { Some(other.tokens.clone()) };
    let mut items = other.tokens.items;
    for t in base.tokens.items.drain(..) {
        items.retain(|x| x.name != t.name);
        items.push(t);
    }
    base.tokens.items = items;
    if base.tokens.modes.is_empty() {
        base.tokens.modes = other.tokens.modes;
    }
    base.tokens.imported = base.tokens.items.iter().filter(|t| !own.contains(&t.name)).map(|t| t.name.clone()).collect();
    if let Some(model) = model {
        crate::brand::derive_missing(&mut base.tokens, &model, &pending);
    }
    for st in other.styles.items {
        if !base.styles.items.iter().any(|b| b.name == st.name) {
            base.styles.items.push(st);
        }
    }
    for mut c in other.components {
        if !base.components.iter().any(|b| b.name == c.name) {
            base.assign_ids(&mut c.root);
            base.components.push(c);
        }
    }
}

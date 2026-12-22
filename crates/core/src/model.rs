use crate::ast::{Component, Doc, Node};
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
        }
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
    pub root: El,
    pub diags: Vec<Diag>,
}

struct Resolver<'a> {
    tokens: HashMap<String, String>,
    comps: HashMap<String, &'a Component>,
    diags: Vec<Diag>,
}

fn is_token_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-' || c == '.'
}

impl<'a> Resolver<'a> {
    fn subst_tokens(&mut self, v: &str, line: usize, depth: usize) -> String {
        if !v.contains('$') || depth > 8 {
            return v.to_string();
        }
        let mut out = String::new();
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
                match self.tokens.get(&name).cloned() {
                    Some(val) => {
                        let inner = self.subst_tokens(&val, line, depth + 1);
                        out.push_str(&inner);
                    }
                    None => {
                        let mut names: Vec<&String> = self.tokens.keys().collect();
                        names.sort();
                        let hint = names.iter().take(12).map(|s| format!("${}", s)).collect::<Vec<_>>().join(", ");
                        self.diags.push(Diag {
                            line,
                            path: String::new(),
                            msg: format!("unknown token ${}{}", name, if hint.is_empty() { String::new() } else { format!("; known: {}", hint) }),
                            error: true,
                        });
                        out.push_str("transparent");
                    }
                }
                i = j;
            } else {
                out.push(chars[i]);
                i += 1;
            }
        }
        out
    }

    fn expand(&mut self, node: &Node, depth: usize) -> Node {
        if depth > 24 {
            self.diags.push(Diag { line: node.line, path: String::new(), msg: "components nest too deep (cycle?)".into(), error: true });
            return Node::new("frame");
        }
        let is_instance = node.kind.chars().next().map(|c| c.is_uppercase()).unwrap_or(false);
        if !is_instance {
            let mut n = node.clone();
            n.children = node.children.iter().map(|c| self.expand(c, depth + 1)).collect();
            return n;
        }
        let comp = match self.comps.get(&node.kind) {
            Some(c) => *c,
            None => {
                let mut names: Vec<&String> = self.comps.keys().collect();
                names.sort();
                self.diags.push(Diag {
                    line: node.line,
                    path: String::new(),
                    msg: format!(
                        "unknown component {}{}",
                        node.kind,
                        if names.is_empty() { String::new() } else { format!("; defined: {}", names.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")) }
                    ),
                    error: true,
                });
                let mut n = node.clone();
                n.kind = "frame".into();
                n.children = node.children.iter().map(|c| self.expand(c, depth + 1)).collect();
                return n;
            }
        };
        let mut args: Vec<(String, String)> = comp.params.clone();
        let mut root_over: Vec<(String, String)> = Vec::new();
        let mut deep_over: Vec<(String, String)> = Vec::new();
        let mut root = comp.root.clone();
        if let Some(c) = &node.content {
            if let Some(first) = args.first_mut() {
                first.1 = c.clone();
            } else if let Some(t) = find_first_text(&mut root) {
                t.content = Some(c.clone());
            }
        }
        for (k, v) in &node.props {
            if let Some(a) = args.iter_mut().find(|(pk, _)| pk == k) {
                a.1 = v.clone();
            } else if k.contains('.') && !k.starts_with('.') {
                deep_over.push((k.clone(), v.clone()));
            } else {
                root_over.push((k.clone(), v.clone()));
            }
        }
        let args_map: HashMap<String, String> = args.into_iter().collect();
        subst_params(&mut root, &args_map);
        for (k, v) in root_over {
            root.set_prop(&k, &v);
        }
        for (k, v) in deep_over {
            let (path, prop) = match k.rfind('.') {
                Some(i) => (&k[..i], &k[i + 1..]),
                None => continue,
            };
            let segs: Vec<&str> = path.split('.').collect();
            match find_named(&mut root, &segs) {
                Some(target) => {
                    if prop == "text" || prop == "content" {
                        target.content = Some(v.clone());
                    } else {
                        target.set_prop(prop, &v);
                    }
                }
                None => self.diags.push(Diag {
                    line: node.line,
                    path: String::new(),
                    msg: format!("override `{}`: component {} has no layer named `{}`", k, comp.name, path),
                    error: true,
                }),
            }
        }
        let spliced = splice_slot(&mut root, &node.children);
        if !spliced && !node.children.is_empty() {
            let kids = node.children.clone();
            match find_named(&mut root, &["slot"]) {
                Some(slot) => slot.children = kids,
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

fn find_named<'n>(n: &'n mut Node, segs: &[&str]) -> Option<&'n mut Node> {
    if segs.is_empty() {
        return Some(n);
    }
    let idx = find_named_index(n, segs[0]);
    match idx {
        Some(path) => {
            let mut cur = n;
            for i in path {
                cur = &mut cur.children[i];
            }
            find_named(cur, &segs[1..])
        }
        None => None,
    }
}

fn find_named_index(n: &Node, name: &str) -> Option<Vec<usize>> {
    for (i, c) in n.children.iter().enumerate() {
        if c.name.as_deref() == Some(name) {
            return Some(vec![i]);
        }
    }
    for (i, c) in n.children.iter().enumerate() {
        if let Some(mut p) = find_named_index(c, name) {
            p.insert(0, i);
            return Some(p);
        }
    }
    None
}

fn subst_str(s: &str, args: &HashMap<String, String>) -> String {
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
                match args.get(key) {
                    Some(v) => out.push_str(v),
                    None => {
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

fn subst_params(n: &mut Node, args: &HashMap<String, String>) {
    if let Some(c) = &n.content {
        n.content = Some(subst_str(c, args));
    }
    for p in n.props.iter_mut() {
        p.1 = subst_str(&p.1, args);
    }
    for c in n.children.iter_mut() {
        subst_params(c, args);
    }
}

fn kind_of(src: &str) -> Option<(Kind, Option<Dir>)> {
    Some(match src {
        "screen" => (Kind::Screen, Some(Dir::Col)),
        "frame" | "box" | "div" | "group" | "view" | "section" | "card" => (Kind::Frame, None),
        "row" | "hstack" => (Kind::Frame, Some(Dir::Row)),
        "col" | "column" | "vstack" => (Kind::Frame, Some(Dir::Col)),
        "stack" | "zstack" | "layers" | "overlay" => (Kind::Frame, Some(Dir::Stack)),
        "rect" | "rectangle" | "shape" => (Kind::Rect, None),
        "spacer" => (Kind::Frame, None),
        "slot" => (Kind::Frame, Some(Dir::Col)),
        "divider" | "line" | "hr" => (Kind::Rect, None),
        "text" | "label" | "p" | "h1" | "h2" | "h3" => (Kind::Text, None),
        "image" | "img" | "photo" | "avatar" => (Kind::Image, None),
        "icon" => (Kind::Icon, None),
        _ => return None,
    })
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
                self.warn(n.line, format!("unknown node kind `{}`; use screen, row, col, stack, frame, rect, text, image, icon or a Component", n.kind));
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
            "divider" | "line" | "hr" => {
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
            if k == "style" || k == "font" {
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
        if e.kind == Kind::Image && !e.colors.is_empty() {
            if let Some(src) = e.src.as_deref().filter(|s| s.starts_with("art:")) {
                e.src = Some(crate::art::with_colors(src, &e.colors));
            }
        }
        let child_color = if e.color_set && matches!(e.kind, Kind::Frame | Kind::Screen) { Some(e.color) } else { inherited_color };
        for c in &n.children {
            e.children.push(self.convert(c, e.dir, child_color));
        }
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
                    _ => return Err("dir must be row, col or stack".into()),
                }
            }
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
                    e.text_align = match v.to_ascii_lowercase().as_str() {
                        "left" | "start" => TextAlign::Left,
                        "center" | "middle" => TextAlign::Center,
                        "right" | "end" => TextAlign::Right,
                        _ => return Err("text align must be left, center or right".into()),
                    };
                } else {
                    e.align = to_align(v)?;
                }
            }
            "text-align" => {
                e.text_align = match v.to_ascii_lowercase().as_str() {
                    "left" | "start" => TextAlign::Left,
                    "center" | "middle" => TextAlign::Center,
                    "right" | "end" => TextAlign::Right,
                    _ => return Err("text-align must be left, center or right".into()),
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
                let p = parse_paint(v)?;
                e.fill = if p.is_visible() { Some(p) } else { None };
            }
            "stroke" | "border" => {
                let args = split_args(v);
                let mut width = 1.0;
                let mut col = None;
                for a in args {
                    if let Ok(x) = num(&a) {
                        width = x;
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
            "case" => e.upper = matches!(v.to_ascii_lowercase().as_str(), "upper" | "uppercase"),
            "src" => e.src = Some(v.to_string()),
            "colors" => {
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
            "style" | "font" | "grid" | "target" => {}
            _ if key.contains('.') => {}
            _ => return Err(format!("unknown property `{}`", k)),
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
    let mut r = Resolver { tokens: tokens.clone(), comps: HashMap::new(), diags: Vec::new() };
    r.subst_tokens(v, 0, 0)
}

pub fn resolve(doc: &Doc) -> Vec<Screen> {
    let frames: Vec<&Node> = doc.screens().collect();
    resolve_frames(doc, &frames, None)
}

pub fn resolve_frames(doc: &Doc, frames: &[&Node], mode: Option<&str>) -> Vec<Screen> {
    let mut r = Resolver { tokens: token_map(doc, mode), comps: HashMap::new(), diags: Vec::new() };
    for c in &doc.components {
        r.comps.insert(c.name.clone(), c);
    }
    let names: Vec<String> = r.tokens.keys().cloned().collect();
    for k in names {
        let v = r.tokens[&k].clone();
        if v.contains('$') {
            let nv = r.subst_tokens(&v, 0, 0);
            r.tokens.insert(k, nv);
        }
    }
    let mut out = Vec::new();
    for s in frames.iter().copied() {
        r.diags.clear();
        let mut expanded = r.expand(s, 0);
        expanded.props.retain(|(k, _)| !matches!(k.as_str(), "x" | "y" | "left" | "top"));
        subst_all_tokens(&mut r, &mut expanded);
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
        out.push(Screen { id: s.id, name: s.name.clone().unwrap_or_else(|| "screen".into()), w, h, grid, target, root, diags });
    }
    out
}

fn subst_all_tokens(r: &mut Resolver, n: &mut Node) {
    let line = n.line;
    for p in n.props.iter_mut() {
        if p.1.contains('$') {
            p.1 = r.subst_tokens(&p.1, line, 0);
        }
    }
    for c in n.children.iter_mut() {
        subst_all_tokens(r, c);
    }
}

pub fn merge_docs(base: &mut Doc, other: Doc) {
    let mut items = other.tokens.items;
    for t in base.tokens.items.drain(..) {
        items.retain(|x| x.name != t.name);
        items.push(t);
    }
    base.tokens.items = items;
    if base.tokens.modes.is_empty() {
        base.tokens.modes = other.tokens.modes;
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

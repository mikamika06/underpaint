use crate::layout::{Rect, Scene};
use crate::model::{Align, Dir, Fit, Justify, Kind, Pin, TextAlign, Track};
use super::theme::Theme;
use crate::value::{Color, Paint, Shadow, SizeSpec};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Len {
    Px(f32),
    Pct(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Top,
    Right,
    Bottom,
}

impl Side {
    pub fn css(self) -> &'static str {
        match self {
            Side::Left => "left",
            Side::Top => "top",
            Side::Right => "right",
            Side::Bottom => "bottom",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Decl {
    Flex,
    Column,
    Wrap,
    ContentStart,
    StackGrid,
    GridCell,
    AlignItems(&'static str),
    JustifyContent(&'static str),
    JustifyItems(&'static str),
    Gap(f32, f32),
    Pad([f32; 4]),
    Relative,
    Absolute,
    Inset(Side, f32),
    Margin(Side, f32),
    CenterX,
    W(Len),
    H(Len),
    MinW(f32),
    MinH(f32),
    MaxW(f32),
    MaxH(f32),
    Aspect(f32),
    Grow(f32),
    NoShrink,
    AlignSelf(&'static str),
    JustifySelf(&'static str),
    Clip,
    Fill(Vec<Paint>),
    Placeholder,
    Radius([f32; 4]),
    Shadows(Vec<Shadow>),
    InsetShadows(Vec<Shadow>, Vec<Shadow>),
    Stroke { w: f32, color: Color },
    StrokeOverlay { w: f32, color: Color, out: f32, dashed: bool, sides: [bool; 4], radius: [f32; 4] },
    Css(&'static str, String),
    Mode(String),
    Opacity(f32),
    Hidden,
    FontSize(f32),
    Weight(f32),
    Leading(f32),
    Color(Color),
    Tracking(f32),
    TextAlign(&'static str),
    Pre,
    PreWrap,
    Upper,
    Underline,
    Strike,
    Clamp(usize),
    Fit(&'static str),
    FieldSizing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag {
    Main,
    Div,
    P,
    Span,
    H(u8),
    Button,
    A,
    Img,
    Svg,
    Label,
    Input,
    Shape,
}

impl Tag {
    pub fn name(self) -> &'static str {
        match self {
            Tag::Main => "main",
            Tag::Div => "div",
            Tag::P => "p",
            Tag::Span => "span",
            Tag::H(1) => "h1",
            Tag::H(2) => "h2",
            Tag::H(_) => "h3",
            Tag::Button => "button",
            Tag::A => "a",
            Tag::Img => "img",
            Tag::Svg => "svg",
            Tag::Label => "label",
            Tag::Input => "input",
            Tag::Shape => "svg",
        }
    }
}

pub struct Ctx {
    pub tags: Vec<Tag>,
    pub relative: Vec<bool>,
    pub no_shrink: Vec<bool>,
    pub color: Color,
    pub modes: Vec<Option<usize>>,
}

pub fn is_shape(e: &crate::model::El) -> bool {
    e.shape.is_some() || e.chart.is_some()
}

pub fn node_modes(s: &Scene, doc: &crate::ast::Doc) -> Vec<Option<usize>> {
    let mut own: std::collections::HashMap<u32, usize> = std::collections::HashMap::new();
    if !doc.tokens.modes.is_empty() {
        for scr in doc.screens() {
            scr.walk(&mut |n| {
                if let Some(m) = n.prop("mode") {
                    if let Some(k) = doc.tokens.modes.iter().position(|x| x == m) {
                        own.insert(n.id, k);
                    }
                }
            });
        }
    }
    s.nodes.iter().map(|n| if n.el.inner || n.el.id == 0 { None } else { own.get(&n.el.id).copied() }).collect()
}

pub fn align_css(a: Align) -> &'static str {
    match a {
        Align::Start => "flex-start",
        Align::Center => "center",
        Align::End => "flex-end",
        Align::Stretch => "stretch",
        Align::Baseline => "baseline",
    }
}

fn grid_align_css(a: Align) -> &'static str {
    match a {
        Align::Start => "start",
        Align::Center => "center",
        Align::End => "end",
        Align::Stretch => "stretch",
        Align::Baseline => "baseline",
    }
}

fn justify_css(j: Justify) -> &'static str {
    match j {
        Justify::Start => "flex-start",
        Justify::Center => "center",
        Justify::End => "flex-end",
        Justify::Between => "space-between",
        Justify::Around => "space-around",
        Justify::Evenly => "space-evenly",
    }
}

fn interactive_ancestor(s: &Scene, i: usize) -> bool {
    let mut cur = s.nodes[i].parent;
    while let Some(p) = cur {
        if matches!(s.nodes[p].el.role.as_deref(), Some("button") | Some("link") | Some("tab")) {
            return true;
        }
        cur = s.nodes[p].parent;
    }
    false
}

fn input_text_child(s: &Scene, i: usize) -> Option<usize> {
    s.nodes[i].children.iter().copied().find(|&c| {
        let n = &s.nodes[c];
        n.el.kind == Kind::Text && !n.el.abs && n.rect.h < n.el.effective_line_height() * 1.5
    })
}

pub fn tags(s: &Scene) -> Vec<Tag> {
    let mut out = vec![Tag::Div; s.nodes.len()];
    for (i, n) in s.nodes.iter().enumerate() {
        let e = &n.el;
        out[i] = if i == 0 {
            Tag::Main
        } else {
            match e.kind {
                Kind::Text => {
                    if interactive_ancestor(s, i) {
                        Tag::Span
                    } else {
                        match e.src_kind.as_str() {
                            "h1" => Tag::H(1),
                            "h2" => Tag::H(2),
                            "h3" => Tag::H(3),
                            _ => Tag::P,
                        }
                    }
                }
                Kind::Image => {
                    if n.image.is_some() {
                        Tag::Img
                    } else {
                        Tag::Div
                    }
                }
                Kind::Icon => Tag::Svg,
                _ if is_shape(e) => Tag::Shape,
                _ => match e.role.as_deref() {
                    Some("button") | Some("tab") | Some("icon-button") if !interactive_ancestor(s, i) => Tag::Button,
                    Some("link") if !interactive_ancestor(s, i) => Tag::A,
                    Some("input") | Some("textbox") if input_text_child(s, i).is_some() && !interactive_ancestor(s, i) => Tag::Label,
                    _ => Tag::Div,
                },
            }
        };
    }
    for i in 0..s.nodes.len() {
        if out[i] == Tag::Label {
            if let Some(c) = input_text_child(s, i) {
                out[c] = Tag::Input;
            }
        }
    }
    out
}

fn paint_rect(s: &Scene, i: usize) -> Rect {
    let e = &s.nodes[i].el;
    let mut r = s.nodes[i].rect;
    for sh in &e.shadows {
        let ext = sh.blur + sh.spread.max(0.0);
        let sr = Rect::new(r.x + sh.x - ext, r.y + sh.y - ext, r.w + 2.0 * ext, r.h + 2.0 * ext);
        r = r.union(&sr);
    }
    if let Some(c) = s.nodes[i].clip {
        r = r.intersect(&c).unwrap_or(Rect::new(r.x, r.y, 0.0, 0.0));
    }
    r
}

fn raises(s: &Scene, i: usize) -> bool {
    let e = &s.nodes[i].el;
    i != 0 && (e.abs || e.opacity < 1.0 || stacking(e))
}

pub fn stacking(e: &crate::model::El) -> bool {
    e.rotate != 0.0 || e.blur > 0.0 || e.bgblur > 0.0 || e.blend != crate::paint::Blend::Normal
}

pub fn relative(s: &Scene) -> Vec<bool> {
    let n = s.nodes.len();
    let mut need = vec![false; n];
    for i in 0..n {
        if s.nodes[i].children.iter().any(|&c| s.nodes[c].el.abs) {
            need[i] = true;
        }
    }
    let mut raised: Vec<(usize, Rect)> = Vec::new();
    for j in 0..n {
        let rj = paint_rect(s, j);
        let positioned = raises(s, j) || need[j];
        if !positioned && raised.iter().any(|(a, ra)| !s.is_ancestor(*a, j) && rj.intersect(ra).is_some()) {
            need[j] = !s.nodes[j].el.abs;
        }
        if raises(s, j) || need[j] {
            raised.push((j, rj));
        }
    }
    for j in 0..n {
        if s.nodes[j].el.abs {
            need[j] = false;
        }
    }
    need
}

pub fn no_shrink(s: &Scene) -> Vec<bool> {
    let mut out = vec![false; s.nodes.len()];
    for (i, n) in s.nodes.iter().enumerate() {
        let e = &n.el;
        if !matches!(e.kind, Kind::Frame | Kind::Screen) || e.dir == Dir::Stack || e.wrap {
            continue;
        }
        let row = e.dir == Dir::Row;
        let flow: Vec<usize> = n.children.iter().copied().filter(|&c| !s.nodes[c].el.abs).collect();
        if flow.is_empty() {
            continue;
        }
        let avail = if row { n.rect.w - e.pad[1] - e.pad[3] } else { n.rect.h - e.pad[0] - e.pad[2] };
        let grows = |c: usize| {
            let ce = &s.nodes[c].el;
            ce.grow.map(|g| g > 0.0).unwrap_or(false) || (if row { ce.w } else { ce.h }) == SizeSpec::Fill
        };
        let mut used: f32 = flow
            .iter()
            .map(|&c| {
                let ce = &s.nodes[c].el;
                if grows(c) {
                    if row { ce.minw.unwrap_or(0.0) } else { ce.minh.unwrap_or(0.0) }
                } else if row {
                    s.nodes[c].rect.w
                } else {
                    s.nodes[c].rect.h
                }
            })
            .sum();
        used += e.gap * (flow.len() as f32 - 1.0);
        let hug = (if row { e.w } else { e.h }) == SizeSpec::Hug;
        if used > avail - 1.0 && !(hug && (used - avail).abs() < 1.0) {
            out[i] = true;
        }
    }
    out
}

fn stroke_overlay(s: &Scene, i: usize, relative: &[bool], w: f32) -> bool {
    let r = s.nodes[i].rect;
    let inner = Rect::new(r.x + w, r.y + w, (r.w - 2.0 * w).max(0.0), (r.h - 2.0 * w).max(0.0));
    (i + 1..s.nodes.len()).take_while(|&j| s.is_ancestor(i, j)).any(|j| {
        let e = &s.nodes[j].el;
        (e.abs || e.opacity < 1.0 || stacking(e) || relative[j]) && !inner.contains(&paint_rect(s, j), 0.0)
    })
}

pub fn text_color(s: &Scene) -> Color {
    let mut counts: Vec<(Color, usize)> = Vec::new();
    for n in &s.nodes {
        if n.el.kind == Kind::Text {
            match counts.iter_mut().find(|(c, _)| *c == n.el.color) {
                Some(e) => e.1 += 1,
                None => counts.push((n.el.color, 1)),
            }
        }
    }
    counts.sort_by(|a, b| b.1.cmp(&a.1));
    counts.first().map(|c| c.0).unwrap_or(Color::rgba8(0x11, 0x18, 0x27, 255))
}

pub fn ctx(s: &Scene) -> Ctx {
    Ctx { tags: tags(s), relative: relative(s), no_shrink: no_shrink(s), color: text_color(s), modes: vec![None; s.nodes.len()] }
}

pub fn ctx_doc(s: &Scene, doc: &crate::ast::Doc) -> Ctx {
    Ctx { modes: node_modes(s, doc), ..ctx(s) }
}

pub fn ctx_explicit(s: &Scene) -> Ctx {
    Ctx { color: Color { r: -1.0, g: -1.0, b: -1.0, a: -1.0 }, ..ctx(s) }
}

fn tracks_css(tracks: &[Track]) -> String {
    tracks
        .iter()
        .map(|t| match *t {
            Track::Px(v) => format!("{}px", fmt(v)),
            Track::Fr(f) => format!("minmax(0, {}fr)", fmt(f)),
            Track::Auto => "auto".to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn placement(at: Option<u16>, span: u16) -> Option<String> {
    match at {
        Some(c) => Some(if span > 1 { format!("{} / span {}", c, span) } else { c.to_string() }),
        None if span > 1 => Some(format!("span {}", span)),
        None => None,
    }
}

fn reference(s: &Scene, p: usize, horizontal: bool) -> f32 {
    let pn = &s.nodes[p];
    let e = &pn.el;
    if let Some(v) = if horizontal { e.design_w } else { e.design_h } {
        return v;
    }
    let mut extent = 0.0f32;
    for &c in &pn.children {
        let ce = &s.nodes[c].el;
        if !ce.abs || !ce.visible {
            continue;
        }
        let r = s.nodes[c].rect;
        let (at, size, pin, rect, pad) = if horizontal {
            (ce.x, ce.w, ce.ch, (r.x - pn.rect.x, r.w), e.pad[1])
        } else {
            (ce.y, ce.h, ce.cv, (r.y - pn.rect.y, r.h), e.pad[2])
        };
        let len = match size {
            SizeSpec::Fixed(v) => v,
            _ => rect.1,
        };
        let start = if pin == Pin::Start { rect.0 } else { at.unwrap_or(rect.0) };
        extent = extent.max(start + len + pad);
    }
    if extent > 0.0 {
        extent
    } else if horizontal {
        pn.rect.w
    } else {
        pn.rect.h
    }
}

struct Pinned {
    start: Option<f32>,
    end: Option<f32>,
    css: Vec<Decl>,
    drop_size: bool,
}

fn pin_axis(pin: Pin, at: f32, len: f32, reference: f32, horizontal: bool) -> Pinned {
    let (start_prop, size_prop) = if horizontal { ("left", "width") } else { ("top", "height") };
    let mut out = Pinned { start: Some(at), end: None, css: Vec::new(), drop_size: false };
    match pin {
        Pin::Start => {}
        Pin::End => {
            out.start = None;
            out.end = Some(reference - at - len);
        }
        Pin::Both => {
            out.end = Some(reference - at - len);
            out.drop_size = true;
        }
        Pin::Center => {
            out.start = None;
            let off = at - reference / 2.0;
            let v = format!("calc(50% {} {}px)", if off < 0.0 { "-" } else { "+" }, fmt(off.abs()));
            out.css.push(Decl::Css(start_prop, v));
        }
        Pin::Scale => {
            out.start = None;
            if reference > 0.0 {
                out.css.push(Decl::Css(start_prop, format!("{}%", fmt(at / reference * 100.0))));
                out.css.push(Decl::Css(size_prop, format!("{}%", fmt(len / reference * 100.0))));
                out.drop_size = true;
            }
        }
    }
    out
}

pub fn node(s: &Scene, i: usize, cx: &Ctx) -> Vec<Decl> {
    let n = &s.nodes[i];
    let e = &n.el;
    let parent_dir = n.parent.map(|p| s.nodes[p].el.dir);
    let is_root = i == 0;
    let tag = cx.tags[i];
    let mut d: Vec<Decl> = Vec::new();
    let container = matches!(e.kind, Kind::Frame | Kind::Screen) && !n.children.is_empty();
    if container && e.dir == Dir::None {
    } else if container && e.dir == Dir::Grid {
        d.push(Decl::Css("display", "grid".into()));
        let cols = if e.cols.is_empty() { "minmax(0, 1fr)".to_string() } else { tracks_css(&e.cols) };
        d.push(Decl::Css("grid-template-columns", cols));
        if !e.rows.is_empty() {
            d.push(Decl::Css("grid-template-rows", tracks_css(&e.rows)));
        }
        d.push(Decl::AlignItems(grid_align_css(e.align)));
        d.push(Decl::JustifyItems(match e.justify {
            Justify::Center => "center",
            Justify::End => "end",
            _ => "start",
        }));
        d.push(Decl::Css("align-content", "start".into()));
        d.push(Decl::Css("justify-content", "start".into()));
        let rg = e.row_gap.unwrap_or(e.gap).max(0.0);
        let cg = e.col_gap.unwrap_or(e.gap).max(0.0);
        if rg != 0.0 || cg != 0.0 {
            d.push(Decl::Gap(rg, cg));
        }
    } else if container {
        if e.dir == Dir::Stack {
            d.push(Decl::StackGrid);
            d.push(Decl::AlignItems(grid_align_css(e.align)));
            let ji = match e.justify {
                Justify::Center => "center",
                Justify::End => "end",
                _ => "start",
            };
            d.push(Decl::JustifyItems(ji));
        } else {
            d.push(Decl::Flex);
            if e.dir == Dir::Col {
                d.push(Decl::Column);
            }
            if e.wrap {
                d.push(Decl::Wrap);
                d.push(Decl::ContentStart);
            }
            d.push(Decl::AlignItems(align_css(e.align)));
            if e.justify != Justify::Start {
                d.push(Decl::JustifyContent(justify_css(e.justify)));
            }
        }
        let main_gap = if e.gap < 0.0 && !e.wrap { 0.0 } else { e.gap };
        let cross_gap = e.row_gap.unwrap_or(e.gap).max(0.0);
        let (rg, cg) = if e.dir == Dir::Row { (cross_gap, main_gap) } else { (main_gap, cross_gap) };
        let (rg, cg) = if e.dir == Dir::Stack { (0.0, 0.0) } else { (rg, cg) };
        if rg != 0.0 || cg != 0.0 {
            d.push(Decl::Gap(rg, cg));
        }
    }
    if e.pad.iter().any(|v| *v != 0.0) && tag != Tag::Input {
        d.push(Decl::Pad(e.pad));
    }
    let size = |sz: SizeSpec| -> Option<Len> {
        match sz {
            SizeSpec::Fixed(v) => Some(Len::Px(v)),
            SizeSpec::Percent(p) => Some(Len::Pct(p * 100.0)),
            _ => None,
        }
    };
    let mut width = size(e.w);
    let mut height = size(e.h);
    if is_root {
        width = Some(Len::Px(s.w));
        height = if matches!(e.h, SizeSpec::Fixed(_)) { Some(Len::Px(s.h)) } else { None };
    }
    if is_root {
        d.push(Decl::CenterX);
    }
    if e.dir == Dir::None && matches!(e.kind, Kind::Frame | Kind::Screen) {
        if e.w == SizeSpec::Hug {
            width = Some(Len::Px(n.rect.w));
        }
        if e.h == SizeSpec::Hug {
            height = Some(Len::Px(n.rect.h));
        }
    }
    let shape = is_shape(e);
    let fancy = e.stroke_align != crate::paint::StrokeAlign::Inside || !e.dash.is_empty() || e.stroke_sides.iter().any(|v| !v);
    let overlay = !shape && e.stroke.map(|(w, _)| fancy || stroke_overlay(s, i, &cx.relative, w)).unwrap_or(false);
    if !is_root && e.abs {
        d.push(Decl::Absolute);
    } else if cx.relative[i] || overlay {
        d.push(Decl::Relative);
    }
    let mut min_w: Option<f32> = e.minw;
    let mut min_h: Option<f32> = e.minh;
    let mut align_self: Option<&'static str> = e.self_align.map(align_css);
    let mut justify_self: Option<&'static str> = None;
    let mut grow: Option<f32> = None;
    if !is_root {
        if e.abs {
            let mut l = e.x;
            let mut r = e.right;
            let mut t = e.y;
            let mut b = e.bottom;
            if e.w == SizeSpec::Fill {
                l = Some(e.x.unwrap_or(0.0));
                r = Some(e.right.unwrap_or(0.0));
            }
            if e.h == SizeSpec::Fill {
                t = Some(e.y.unwrap_or(0.0));
                b = Some(e.bottom.unwrap_or(0.0));
            }
            let mut own: Vec<Decl> = Vec::new();
            if l.is_none() && r.is_none() {
                l = Some(0.0);
            }
            if t.is_none() && b.is_none() {
                t = Some(0.0);
            }
            if let Some(p) = n.parent {
                if e.ch != Pin::Start && e.x.is_some() && e.w != SizeSpec::Fill {
                    let len = if let SizeSpec::Fixed(v) = e.w { v } else { n.rect.w };
                    let pin = pin_axis(e.ch, e.x.unwrap_or(0.0), len, reference(s, p, true), true);
                    l = pin.start;
                    r = pin.end;
                    own.extend(pin.css);
                    if pin.drop_size {
                        width = None;
                    }
                }
                if e.cv != Pin::Start && e.y.is_some() && e.h != SizeSpec::Fill {
                    let len = if let SizeSpec::Fixed(v) = e.h { v } else { n.rect.h };
                    let pin = pin_axis(e.cv, e.y.unwrap_or(0.0), len, reference(s, p, false), false);
                    t = pin.start;
                    b = pin.end;
                    own.extend(pin.css);
                    if pin.drop_size {
                        height = None;
                    }
                }
            }
            d.extend(own);
            for (side, v) in [(Side::Left, l), (Side::Top, t), (Side::Right, r), (Side::Bottom, b)] {
                if let Some(v) = v {
                    d.push(Decl::Inset(side, v));
                }
            }
        } else {
            match parent_dir {
                Some(Dir::Stack) => {
                    d.push(Decl::GridCell);
                    if e.w == SizeSpec::Fill {
                        justify_self = Some("stretch");
                        min_w = Some(e.minw.unwrap_or(0.0));
                    }
                    if e.h == SizeSpec::Fill {
                        align_self = Some("stretch");
                        min_h = Some(e.minh.unwrap_or(0.0));
                    }
                }
                Some(Dir::Grid) => {
                    if let Some(v) = placement(e.col, e.span) {
                        d.push(Decl::Css("grid-column", v));
                    }
                    if let Some(v) = placement(e.row, e.rowspan) {
                        d.push(Decl::Css("grid-row", v));
                    }
                    if e.w == SizeSpec::Fill {
                        justify_self = Some("stretch");
                        min_w = Some(e.minw.unwrap_or(0.0));
                        width = None;
                    }
                    if e.h == SizeSpec::Fill {
                        align_self = Some("stretch");
                        min_h = Some(e.minh.unwrap_or(0.0));
                        height = None;
                    }
                }
                Some(Dir::None) => {}
                Some(dir) => {
                    let row = dir == Dir::Row;
                    if let Some(p) = n.parent {
                        let pe = &s.nodes[p].el;
                        let first = s.nodes[p].children.iter().copied().find(|&k| !s.nodes[k].el.abs);
                        if pe.gap < 0.0 && !pe.wrap && first != Some(i) {
                            d.push(Decl::Margin(if row { Side::Left } else { Side::Top }, pe.gap));
                        }
                    }
                    let (main, cross) = if row { (e.w, e.h) } else { (e.h, e.w) };
                    grow = match (main, e.grow) {
                        (_, Some(g)) if g > 0.0 => Some(g),
                        (SizeSpec::Fill, _) => Some(1.0),
                        _ => None,
                    };
                    if grow.is_some() {
                        if row {
                            width = None;
                            min_w = Some(e.minw.unwrap_or(0.0));
                        } else {
                            height = None;
                            min_h = Some(e.minh.unwrap_or(0.0));
                        }
                    }
                    if cross == SizeSpec::Fill {
                        align_self = Some("stretch");
                        if row {
                            height = None;
                        } else {
                            width = None;
                        }
                    }
                }
                None => {}
            }
        }
    }
    if let Some(g) = grow {
        d.push(Decl::Grow(g));
    } else if !is_root && !e.abs && n.parent.map(|p| cx.no_shrink[p] && !matches!(s.nodes[p].el.dir, Dir::Grid | Dir::None)).unwrap_or(false) {
        d.push(Decl::NoShrink);
    }
    if let Some(a) = align_self {
        d.push(Decl::AlignSelf(if matches!(parent_dir, Some(Dir::Stack) | Some(Dir::Grid)) { a.trim_start_matches("flex-") } else { a }));
    }
    if let Some(j) = justify_self {
        d.push(Decl::JustifySelf(j));
    }
    let mut aspect = e.aspect;
    if e.kind == Kind::Image {
        let (iw, ih) = n.image.as_ref().map(|im| (im.w as f32, im.h as f32)).unwrap_or((100.0, 100.0));
        if aspect.is_none() && crate::layout::image_keeps_aspect(e) {
            aspect = Some(if ih > 0.0 { iw / ih } else { 1.0 });
        }
        if width.is_none() && height.is_none() && e.w == SizeSpec::Hug && e.h == SizeSpec::Hug {
            width = Some(Len::Px(iw));
            height = Some(Len::Px(ih));
        }
    }
    if tag == Tag::Input {
        if e.w == SizeSpec::Hug && grow.is_none() {
            d.push(Decl::FieldSizing);
        }
        if height.is_none() && e.h == SizeSpec::Hug {
            height = Some(Len::Px(e.effective_line_height()));
        }
    }
    if let Some(w) = width {
        d.push(Decl::W(w));
    }
    if let Some(h) = height {
        d.push(Decl::H(h));
    }
    if let Some(a) = aspect {
        d.push(Decl::Aspect(a));
    }
    if let Some(v) = min_w {
        d.push(Decl::MinW(v));
    }
    if let Some(v) = min_h {
        d.push(Decl::MinH(v));
    }
    if let Some(v) = e.maxw {
        d.push(Decl::MaxW(v));
    }
    if let Some(v) = e.maxh {
        d.push(Decl::MaxH(v));
    }
    if e.clip {
        d.push(Decl::Clip);
    }
    let paints = e.paint_list();
    if !shape && !paints.is_empty() && !(e.kind == Kind::Text && paints.len() == 1 && matches!(paints[0], Paint::Solid(c) if c.a == 0.0)) {
        d.push(Decl::Fill(paints));
    }
    if e.kind == Kind::Image && n.image.is_none() {
        d.push(Decl::Placeholder);
    }
    if e.radius.iter().any(|v| *v > 0.0) {
        d.push(Decl::Radius(e.radius));
    }
    if !e.inner_shadows.is_empty() {
        d.push(Decl::InsetShadows(e.shadows.clone(), e.inner_shadows.clone()));
    } else if !e.shadows.is_empty() {
        d.push(Decl::Shadows(e.shadows.clone()));
    }
    if let (Some((w, col)), false) = (e.stroke, shape) {
        if overlay {
            let out = match e.stroke_align {
                crate::paint::StrokeAlign::Inside => 0.0,
                crate::paint::StrokeAlign::Center => w / 2.0,
                crate::paint::StrokeAlign::Outside => w,
            };
            let radius = e.radius.map(|r| if r > 0.0 { r + out } else { 0.0 });
            d.push(Decl::StrokeOverlay { w, color: col, out, dashed: !e.dash.is_empty(), sides: e.stroke_sides, radius });
        } else {
            d.push(Decl::Stroke { w, color: col });
        }
    }
    if e.blur > 0.0 {
        d.push(Decl::Css("filter", format!("blur({}px)", fmt(e.blur))));
    }
    if e.bgblur > 0.0 {
        d.push(Decl::Css("backdrop-filter", format!("blur({}px)", fmt(e.bgblur))));
    }
    if e.blend != crate::paint::Blend::Normal {
        d.push(Decl::Css("mix-blend-mode", e.blend.css().to_string()));
    }
    if e.rotate != 0.0 {
        d.push(Decl::Css("transform", format!("rotate({}deg)", fmt(e.rotate))));
    }
    if let Some(m) = cx.modes.get(i).copied().flatten() {
        d.push(Decl::Mode(m.to_string()));
    }
    if e.opacity < 1.0 {
        d.push(Decl::Opacity(e.opacity));
    }
    if !e.visible {
        d.push(Decl::Hidden);
    }
    if e.kind == Kind::Text {
        let lh = e.effective_line_height();
        d.push(Decl::FontSize(e.font_size));
        d.push(Decl::Weight(e.weight.round()));
        d.push(Decl::Leading(lh));
        if e.color != cx.color || tag == Tag::Input {
            d.push(Decl::Color(e.color));
        }
        if tag != Tag::Input && e.weight.round() == 400.0 {
            d.retain(|x| *x != Decl::Weight(400.0));
        }
        if e.tracking != 0.0 {
            d.push(Decl::Tracking(e.tracking));
        }
        if tag != Tag::Input {
            d.push(if e.text_wraps() { Decl::PreWrap } else { Decl::Pre });
        }
        match e.text_align {
            TextAlign::Left => {}
            TextAlign::Center => d.push(Decl::TextAlign("center")),
            TextAlign::Right => d.push(Decl::TextAlign("right")),
        }
        let case = if e.text_case != crate::text::Case::None { e.text_case } else if e.upper { crate::text::Case::Upper } else { crate::text::Case::None };
        match case {
            crate::text::Case::None => {}
            crate::text::Case::Upper => d.push(Decl::Upper),
            other => d.push(Decl::Css("text-transform", other.css().to_string())),
        }
        let spans_deco = e.spans.iter().any(|sp| sp.underline.is_some() || sp.strike.is_some());
        if !spans_deco {
            if e.underline && e.strike {
                d.push(Decl::Css("text-decoration", "underline line-through".into()));
            } else if e.underline {
                d.push(Decl::Underline);
            } else if e.strike {
                d.push(Decl::Strike);
            }
        }
        if let Some(f) = e.font_family.as_deref().filter(|f| !f.is_empty() && !f.eq_ignore_ascii_case(crate::fonts::DEFAULT_FAMILY)) {
            d.push(Decl::Css("font-family", crate::text::css_stack(f)));
        }
        if e.italic {
            d.push(Decl::Css("font-style", "italic".into()));
        }
        if !e.features.is_empty() {
            d.push(Decl::Css("font-feature-settings", e.features.iter().map(|f| f.css()).collect::<Vec<_>>().join(", ")));
        }
        if e.text_justify {
            d.retain(|x| !matches!(x, Decl::TextAlign(_)));
            d.push(Decl::TextAlign("justify"));
        }
        if e.visible && e.valign != crate::text::VAlign::Top && e.max_lines.is_none() {
            d.push(Decl::Flex);
            d.push(Decl::Column);
            d.push(Decl::JustifyContent(if e.valign == crate::text::VAlign::Center { "center" } else { "flex-end" }));
        }
        if let (Some(ml), true, true) = (e.max_lines, e.text_wraps(), e.visible) {
            d.push(Decl::Clamp(ml));
        }
    }
    if is_root && e.kind != Kind::Text {
        d.push(Decl::Color(cx.color));
    }
    if e.kind == Kind::Icon && e.color != cx.color {
        d.push(Decl::Color(e.color));
    }
    if e.kind == Kind::Image && n.image.is_some() {
        d.push(Decl::Fit(match e.fit {
            Fit::Cover => "cover",
            Fit::Contain => "contain",
            Fit::Fill => "fill",
        }));
    }
    d
}

pub fn fmt(v: f32) -> String {
    let r = (v * 1000.0).round() / 1000.0;
    if (r - r.round()).abs() < 1e-6 {
        format!("{}", r.round() as i64)
    } else {
        format!("{}", r)
    }
}

pub fn box_shadow(outer: &[Shadow], inner: &[Shadow], theme: &Theme) -> String {
    let mut list: Vec<String> = outer.iter().map(|sh| shadow_css(sh, false, theme)).collect();
    list.extend(inner.iter().map(|sh| shadow_css(sh, true, theme)));
    list.join(", ")
}

fn shadow_css(sh: &Shadow, inset: bool, theme: &Theme) -> String {
    let p = |v: f32| if v == 0.0 { "0".to_string() } else { format!("{}px", fmt(v)) };
    let color = match theme.vary(sh.color) {
        Some((name, _)) => format!("var(--color-{})", name),
        None => sh.color.hex(),
    };
    format!("{}{} {} {} {} {}", if inset { "inset " } else { "" }, p(sh.x), p(sh.y), p(sh.blur), p(sh.spread), color)
}

pub fn text_content(s: &Scene, i: usize) -> String {
    s.nodes[i].el.text.clone().unwrap_or_default()
}

use crate::layout::{Rect, Scene};
use crate::model::{Align, Dir, Fit, Justify, Kind, TextAlign};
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
    Stroke { w: f32, color: Color },
    StrokeOverlay { w: f32, color: Color },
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
        }
    }
}

pub struct Ctx {
    pub tags: Vec<Tag>,
    pub relative: Vec<bool>,
    pub no_shrink: Vec<bool>,
    pub color: Color,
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
    s.nodes[i].children.iter().copied().find(|&c| s.nodes[c].el.kind == Kind::Text && !s.nodes[c].el.abs)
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
    i != 0 && (e.abs || e.opacity < 1.0)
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
        (e.abs || e.opacity < 1.0 || relative[j]) && !inner.contains(&paint_rect(s, j), 0.0)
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
    Ctx { tags: tags(s), relative: relative(s), no_shrink: no_shrink(s), color: text_color(s) }
}

pub fn ctx_explicit(s: &Scene) -> Ctx {
    Ctx { color: Color { r: -1.0, g: -1.0, b: -1.0, a: -1.0 }, ..ctx(s) }
}

pub fn node(s: &Scene, i: usize, cx: &Ctx) -> Vec<Decl> {
    let n = &s.nodes[i];
    let e = &n.el;
    let parent_dir = n.parent.map(|p| s.nodes[p].el.dir);
    let is_root = i == 0;
    let tag = cx.tags[i];
    let mut d: Vec<Decl> = Vec::new();
    let container = matches!(e.kind, Kind::Frame | Kind::Screen) && !n.children.is_empty();
    if container {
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
    let overlay = e.stroke.map(|(w, _)| stroke_overlay(s, i, &cx.relative, w)).unwrap_or(false);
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
            if l.is_none() && r.is_none() {
                l = Some(0.0);
            }
            if t.is_none() && b.is_none() {
                t = Some(0.0);
            }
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
    } else if !is_root && !e.abs && n.parent.map(|p| cx.no_shrink[p]).unwrap_or(false) {
        d.push(Decl::NoShrink);
    }
    if let Some(a) = align_self {
        d.push(Decl::AlignSelf(if parent_dir == Some(Dir::Stack) { a.trim_start_matches("flex-") } else { a }));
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
    if let Some(f) = &e.fill {
        d.push(Decl::Fill(vec![f.clone()]));
    }
    if e.kind == Kind::Image && n.image.is_none() {
        d.push(Decl::Placeholder);
    }
    if e.radius.iter().any(|v| *v > 0.0) {
        d.push(Decl::Radius(e.radius));
    }
    if !e.shadows.is_empty() {
        d.push(Decl::Shadows(e.shadows.clone()));
    }
    if let Some((w, col)) = e.stroke {
        d.push(if overlay { Decl::StrokeOverlay { w, color: col } } else { Decl::Stroke { w, color: col } });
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
        if e.upper {
            d.push(Decl::Upper);
        }
        if e.underline {
            d.push(Decl::Underline);
        } else if e.strike {
            d.push(Decl::Strike);
        }
        if let (Some(ml), true) = (e.max_lines, e.text_wraps()) {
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

pub fn text_content(s: &Scene, i: usize) -> String {
    s.nodes[i].el.text.clone().unwrap_or_default()
}

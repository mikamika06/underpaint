use crate::image::{b64_decode, decode, ImageData, Loader};
use std::cell::RefCell;
use std::collections::HashMap;
use crate::model::*;
use crate::text::{TextEngine, TextLayout, TextSpec};
use crate::value::SizeSpec;
use std::rc::Rc;
use taffy::prelude::*;
use taffy::style::{AlignContent, AlignItems, Position};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn intersect(&self, o: &Rect) -> Option<Rect> {
        let x0 = self.x.max(o.x);
        let y0 = self.y.max(o.y);
        let x1 = self.right().min(o.right());
        let y1 = self.bottom().min(o.bottom());
        if x1 > x0 && y1 > y0 {
            Some(Rect::new(x0, y0, x1 - x0, y1 - y0))
        } else {
            None
        }
    }
    pub fn union(&self, o: &Rect) -> Rect {
        let x0 = self.x.min(o.x);
        let y0 = self.y.min(o.y);
        let x1 = self.right().max(o.right());
        let y1 = self.bottom().max(o.bottom());
        Rect::new(x0, y0, x1 - x0, y1 - y0)
    }
    pub fn contains(&self, o: &Rect, tol: f32) -> bool {
        o.x >= self.x - tol && o.y >= self.y - tol && o.right() <= self.right() + tol && o.bottom() <= self.bottom() + tol
    }
    pub fn inset(&self, pad: [f32; 4]) -> Rect {
        Rect::new(self.x + pad[3], self.y + pad[0], (self.w - pad[1] - pad[3]).max(0.0), (self.h - pad[0] - pad[2]).max(0.0))
    }
    pub fn area(&self) -> f32 {
        self.w.max(0.0) * self.h.max(0.0)
    }
}

pub struct SNode {
    pub el: El,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub path: String,
    pub rect: Rect,
    pub text: Option<TextLayout>,
    pub clip: Option<Rect>,
    pub opacity: f32,
    pub depth: usize,
    pub image: Option<Rc<ImageData>>,
    pub image_error: Option<String>,
    pub in_stack: bool,
    pub paint_images: Vec<(String, Rc<ImageData>)>,
    pub sub: Option<String>,
}

impl SNode {
    pub fn label(&self) -> String {
        match self.el.kind {
            Kind::Text => {
                let t = self.el.text.clone().unwrap_or_default();
                let short: String = t.chars().take(40).collect();
                if t.chars().count() > 40 {
                    format!("\"{}\u{2026}\"", short)
                } else {
                    format!("\"{}\"", short)
                }
            }
            Kind::Icon => format!("icon {}", self.el.icon.clone().unwrap_or_default()),
            _ => self.path.rsplit('/').next().unwrap_or("").to_string(),
        }
    }

    pub fn ink(&self) -> Rect {
        match &self.text {
            Some(t) if self.el.kind == Kind::Text => {
                let mut r: Option<Rect> = None;
                for (i, l) in t.lines.iter().enumerate() {
                    if l.glyphs.is_empty() {
                        continue;
                    }
                    let x = line_x(self.rect, l.width, self.el.text_align);
                    let lr = Rect::new(x, self.rect.y + i as f32 * t.line_height, l.width, t.line_height);
                    r = Some(match r {
                        Some(a) => a.union(&lr),
                        None => lr,
                    });
                }
                r.unwrap_or(Rect::new(self.rect.x, self.rect.y, 0.0, 0.0))
            }
            _ => self.rect,
        }
    }
}

pub fn line_x(r: Rect, line_w: f32, align: TextAlign) -> f32 {
    if line_w > r.w + 0.01 {
        return r.x;
    }
    match align {
        TextAlign::Left => r.x,
        TextAlign::Center => r.x + (r.w - line_w) / 2.0,
        TextAlign::Right => r.x + r.w - line_w,
    }
}

pub struct Scene {
    pub name: String,
    pub w: f32,
    pub h: f32,
    pub grid: f32,
    pub target: f32,
    pub nodes: Vec<SNode>,
    pub diags: Vec<Diag>,
}

impl Scene {
    pub fn is_ancestor(&self, a: usize, b: usize) -> bool {
        let mut cur = self.nodes[b].parent;
        while let Some(p) = cur {
            if p == a {
                return true;
            }
            cur = self.nodes[p].parent;
        }
        false
    }

    pub fn ancestors(&self, i: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut cur = self.nodes[i].parent;
        while let Some(p) = cur {
            out.push(p);
            cur = self.nodes[p].parent;
        }
        out
    }

    pub fn find(&self, path: &str) -> Option<usize> {
        let p = path.trim_matches('/');
        self.nodes.iter().position(|n| n.path == p).or_else(|| {
            let suffix = format!("/{}", p);
            self.nodes.iter().position(|n| n.path.ends_with(&suffix))
        })
    }

    pub fn ignored(&self, i: usize, check: &str) -> bool {
        let mut cur = Some(i);
        while let Some(c) = cur {
            let ig = &self.nodes[c].el.ignore;
            if ig.iter().any(|s| s == check || s == "all") {
                return true;
            }
            cur = self.nodes[c].parent;
        }
        false
    }

    pub fn visible(&self, i: usize) -> bool {
        let mut cur = Some(i);
        while let Some(c) = cur {
            if !self.nodes[c].el.visible || self.nodes[c].el.opacity <= 0.0 {
                return false;
            }
            cur = self.nodes[c].parent;
        }
        true
    }
}

fn seg_name(el: &El) -> String {
    if let Some(n) = &el.name {
        return n.clone();
    }
    if let Some(c) = &el.component {
        return c.clone();
    }
    match el.src_kind.as_str() {
        k if k.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) => k.to_string(),
        k => k.to_string(),
    }
}

fn flatten(el: &El, parent: Option<usize>, parent_path: &str, seg: String, depth: usize, in_stack: bool, out: &mut Vec<SNode>) -> usize {
    let path = if parent_path.is_empty() { seg } else { format!("{}/{}", parent_path, seg) };
    let mut me = el.clone();
    me.children = Vec::new();
    let idx = out.len();
    out.push(SNode {
        el: me,
        parent,
        children: Vec::new(),
        path: path.clone(),
        rect: Rect::default(),
        text: None,
        clip: None,
        opacity: 1.0,
        depth,
        image: None,
        image_error: None,
        in_stack,
        paint_images: Vec::new(),
        sub: None,
    });
    let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for c in &el.children {
        *counts.entry(seg_name(c)).or_insert(0) += 1;
    }
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut kids = Vec::new();
    for c in &el.children {
        let base = seg_name(c);
        let n = seen.entry(base.clone()).or_insert(0);
        *n += 1;
        let s = if counts[&base] > 1 { format!("{}[{}]", base, n) } else { base };
        let child_in_stack = el.dir == Dir::Stack && el.kind != Kind::Text;
        let ci = flatten(c, Some(idx), &path, s, depth + 1, child_in_stack, out);
        kids.push(ci);
    }
    out[idx].children = kids;
    idx
}

fn la(v: f32) -> LengthPercentageAuto {
    LengthPercentageAuto::length(v)
}

fn to_align_items(a: Align) -> AlignItems {
    match a {
        Align::Start => AlignItems::START,
        Align::Center => AlignItems::CENTER,
        Align::End => AlignItems::END,
        Align::Stretch => AlignItems::STRETCH,
        Align::Baseline => AlignItems::BASELINE,
    }
}

fn to_justify(j: Justify) -> AlignContent {
    match j {
        Justify::Start => AlignContent::START,
        Justify::Center => AlignContent::CENTER,
        Justify::End => AlignContent::END,
        Justify::Between => AlignContent::SPACE_BETWEEN,
        Justify::Around => AlignContent::SPACE_AROUND,
        Justify::Evenly => AlignContent::SPACE_EVENLY,
    }
}

fn style_for(n: &SNode, parent_dir: Option<Dir>, is_root: bool) -> Style {
    let e = &n.el;
    let mut s = Style::default();
    s.display = if e.dir == Dir::Stack && matches!(e.kind, Kind::Frame | Kind::Screen) { Display::Grid } else { Display::Flex };
    s.position = if e.abs && !is_root { Position::Absolute } else { Position::Relative };
    s.flex_direction = if e.dir == Dir::Row { FlexDirection::Row } else { FlexDirection::Column };
    s.flex_wrap = if e.wrap { FlexWrap::Wrap } else { FlexWrap::NoWrap };
    let main_gap = e.gap;
    let cross_gap = e.row_gap.unwrap_or(e.gap);
    s.gap = if e.dir == Dir::Row {
        Size { width: LengthPercentage::length(main_gap), height: LengthPercentage::length(cross_gap) }
    } else {
        Size { width: LengthPercentage::length(cross_gap), height: LengthPercentage::length(main_gap) }
    };
    s.padding = taffy::geometry::Rect {
        left: LengthPercentage::length(e.pad[3]),
        right: LengthPercentage::length(e.pad[1]),
        top: LengthPercentage::length(e.pad[0]),
        bottom: LengthPercentage::length(e.pad[2]),
    };
    if e.dir == Dir::Stack {
        s.grid_auto_columns = vec![taffy::style_helpers::minmax(taffy::style_helpers::length(0.0), taffy::style_helpers::fr(1.0))];
        s.grid_auto_rows = vec![taffy::style_helpers::minmax(taffy::style_helpers::length(0.0), taffy::style_helpers::fr(1.0))];
        s.align_items = to_align_items(e.align);
        s.justify_items = match e.justify {
            Justify::Center => AlignItems::CENTER,
            Justify::End => AlignItems::END,
            _ => AlignItems::START,
        };
    } else {
        s.align_items = to_align_items(e.align);
        s.justify_content = to_justify(e.justify);
        s.align_content = AlignContent::START;
    }
    s.flex_shrink = 0.0;
    s.flex_grow = 0.0;
    if let Some(a) = e.aspect {
        s.aspect_ratio = Some(a);
    }
    if let Some(v) = e.minw {
        s.min_size.width = la(v);
    }
    if let Some(v) = e.minh {
        s.min_size.height = la(v);
    }
    if let Some(v) = e.maxw {
        s.max_size.width = la(v);
    }
    if let Some(v) = e.maxh {
        s.max_size.height = la(v);
    }
    let dim = |sz: SizeSpec| -> Dimension {
        match sz {
            SizeSpec::Fixed(v) => Dimension::length(v),
            SizeSpec::Percent(p) => Dimension::percent(p),
            _ => Dimension::auto(),
        }
    };
    s.size = Size { width: dim(e.w), height: dim(e.h) };
    if is_root {
        return s;
    }
    if let Some(a) = e.self_align {
        s.align_self = Some(to_align_items(a));
    }
    if e.abs {
        s.inset = taffy::geometry::Rect {
            left: e.x.map(la).unwrap_or(LengthPercentageAuto::auto()),
            right: e.right.map(la).unwrap_or(LengthPercentageAuto::auto()),
            top: e.y.map(la).unwrap_or(LengthPercentageAuto::auto()),
            bottom: e.bottom.map(la).unwrap_or(LengthPercentageAuto::auto()),
        };
        if e.w == SizeSpec::Fill {
            s.inset.left = la(e.x.unwrap_or(0.0));
            s.inset.right = la(e.right.unwrap_or(0.0));
        }
        if e.h == SizeSpec::Fill {
            s.inset.top = la(e.y.unwrap_or(0.0));
            s.inset.bottom = la(e.bottom.unwrap_or(0.0));
        }
        if e.x.is_none() && e.right.is_none() && e.w != SizeSpec::Fill {
            s.inset.left = la(0.0);
        }
        if e.y.is_none() && e.bottom.is_none() && e.h != SizeSpec::Fill {
            s.inset.top = la(0.0);
        }
        return s;
    }
    match parent_dir {
        Some(Dir::Stack) => {
            if e.w == SizeSpec::Fill {
                s.justify_self = Some(AlignItems::STRETCH);
                s.min_size.width = la(e.minw.unwrap_or(0.0));
            }
            if e.h == SizeSpec::Fill {
                s.align_self = Some(AlignItems::STRETCH);
                s.min_size.height = la(e.minh.unwrap_or(0.0));
            }
            s.grid_row = taffy::geometry::Line { start: line(1), end: auto() };
            s.grid_column = taffy::geometry::Line { start: line(1), end: auto() };
        }
        Some(dir) => {
            let row = dir == Dir::Row;
            let (main, cross) = if row { (e.w, e.h) } else { (e.h, e.w) };
            let grow = match (main, e.grow) {
                (_, Some(g)) if g > 0.0 => Some(g),
                (SizeSpec::Fill, _) => Some(1.0),
                _ => None,
            };
            if let Some(g) = grow {
                s.flex_grow = g;
                s.flex_shrink = 1.0;
                s.flex_basis = Dimension::length(0.0);
                if row {
                    s.size.width = Dimension::auto();
                    s.min_size.width = la(e.minw.unwrap_or(0.0));
                } else {
                    s.size.height = Dimension::auto();
                    s.min_size.height = la(e.minh.unwrap_or(0.0));
                }
            }
            if cross == SizeSpec::Fill {
                s.align_self = Some(AlignItems::STRETCH);
                if row {
                    s.size.height = Dimension::auto();
                } else {
                    s.size.width = Dimension::auto();
                }
            }
        }
        None => {}
    }
    s
}

pub struct LayoutCtx<'a> {
    pub text: &'a TextEngine,
    pub loader: &'a Loader<'a>,
}

pub fn text_spec(e: &El) -> TextSpec {
    TextSpec {
        text: e.text.clone().unwrap_or_default(),
        size: e.font_size,
        weight: e.weight,
        tracking: e.tracking,
        line_height: e.effective_line_height(),
        upper: e.upper,
    }
}

fn measure_text(engine: &TextEngine, e: &El, known: Size<Option<f32>>, avail: Size<AvailableSpace>) -> Size<f32> {
    if !e.has_text() {
        return Size { width: known.width.unwrap_or(0.0), height: known.height.unwrap_or(0.0) };
    }
    let wraps = e.text_wraps();
    let natural = engine.natural_el(e);
    let box_w: f32 = if !wraps {
        natural
    } else if let Some(w) = known.width {
        w
    } else {
        let w = match avail.width {
            AvailableSpace::Definite(a) => natural.min(a.max(engine.min_content_el(e))),
            AvailableSpace::MinContent => engine.min_content_el(e),
            AvailableSpace::MaxContent => natural,
        };
        match e.maxw {
            Some(m) => w.min(m),
            None => w,
        }
    };
    let tl = engine.layout_el(e, if wraps { Some(box_w) } else { None }, if wraps { e.max_lines } else { None });
    Size { width: known.width.unwrap_or(box_w), height: known.height.unwrap_or(tl.height) }
}

fn measure_image(img: Option<&ImageData>, e: &El, known: Size<Option<f32>>) -> Size<f32> {
    let (iw, ih) = img.map(|i| (i.w as f32, i.h as f32)).unwrap_or((100.0, 100.0));
    let aspect = e.aspect.unwrap_or(if ih > 0.0 { iw / ih } else { 1.0 });
    let hug_w = e.w == SizeSpec::Hug;
    let hug_h = e.h == SizeSpec::Hug;
    match (known.width, known.height) {
        (Some(w), Some(h)) => Size { width: w, height: h },
        (Some(w), None) => Size { width: w, height: if hug_h { w / aspect } else { 0.0 } },
        (None, Some(h)) => Size { width: if hug_w { h * aspect } else { 0.0 }, height: h },
        (None, None) => Size { width: if hug_w { iw } else { 0.0 }, height: if hug_h { ih } else { 0.0 } },
    }
}

const IMAGE_CACHE_BYTES: usize = 256 << 20;

thread_local! {
    static DECODED: RefCell<(HashMap<u64, Rc<ImageData>>, usize)> = RefCell::new((HashMap::new(), 0));
}

fn content_hash(b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ (b.len() as u64);
    let mut chunks = b.chunks_exact(8);
    for c in &mut chunks {
        let v = u64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]);
        h = (h ^ v).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(29);
    }
    for &x in chunks.remainder() {
        h = (h ^ x as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

pub fn load_image_cached(loader: &Loader, src: &str) -> Result<Rc<ImageData>, String> {
    if src.starts_with("art:") {
        let key = content_hash(src.as_bytes()) ^ 0x0A27_0A27;
        if let Some(img) = DECODED.with(|c| c.borrow().0.get(&key).cloned()) {
            return Ok(img);
        }
        let img = Rc::new(crate::image::load_image(loader, src)?);
        DECODED.with(|c| c.borrow_mut().0.insert(key, img.clone()));
        return Ok(img);
    }
    let bytes = match src.strip_prefix("data:") {
        Some(rest) => b64_decode(&rest[rest.find(',').ok_or("bad data URI")? + 1..])?,
        None if src.starts_with("lib:") => match crate::library::bytes(src) {
            Some(b) => b.to_vec(),
            None => match loader(src) {
                Ok(b) => b,
                Err(_) if crate::library::get(src).is_some() => return Err(format!("{}: not loaded; this build fetches library photos at run time", src)),
                Err(_) => return Err(format!("no library image `{}`; {}", src, crate::library::hint(src))),
            },
        },
        None => loader(src)?,
    };
    let key = content_hash(&bytes);
    if let Some(img) = DECODED.with(|c| c.borrow().0.get(&key).cloned()) {
        return Ok(img);
    }
    let img = Rc::new(decode(&bytes)?);
    let size = img.w as usize * img.h as usize * 4;
    DECODED.with(|c| {
        let mut c = c.borrow_mut();
        if c.1 + size > IMAGE_CACHE_BYTES {
            c.0.clear();
            c.1 = 0;
        }
        c.0.insert(key, img.clone());
        c.1 += size;
    });
    Ok(img)
}

pub fn image_keeps_aspect(e: &El) -> bool {
    e.aspect.is_some() || e.w == SizeSpec::Hug || e.h == SizeSpec::Hug
}

pub fn build_scene(screen: &Screen, ctx: &LayoutCtx) -> Scene {
    let mut nodes = Vec::new();
    flatten(&screen.root, None, "", screen.name.clone(), 0, false, &mut nodes);
    for i in 0..nodes.len() {
        if !nodes[i].el.inner {
            continue;
        }
        let id = nodes[i].el.id;
        let mut cur = nodes[i].parent;
        while let Some(p) = cur {
            if nodes[p].el.id == id && !nodes[p].el.inner {
                let base = nodes[p].path.len() + 1;
                nodes[i].sub = nodes[i].path.get(base..).map(|s| s.to_string());
                break;
            }
            cur = nodes[p].parent;
        }
    }
    let mut diags = screen.diags.clone();
    let mut hidden = vec![false; nodes.len()];
    for i in 0..nodes.len() {
        hidden[i] = !nodes[i].el.visible || nodes[i].parent.map(|p| hidden[p]).unwrap_or(false);
    }
    for (i, n) in nodes.iter_mut().enumerate() {
        if n.el.kind == Kind::Image {
            match &n.el.src {
                Some(src) => match load_image_cached(ctx.loader, src) {
                    Ok(img) => n.image = Some(img),
                    Err(e) => n.image_error = Some(e),
                },
                None => n.image_error = Some("image has no src".into()),
            }
        }
        for p in n.el.paint_list() {
            if let crate::value::Paint::Image { src, .. } = p {
                if n.paint_images.iter().any(|(s, _)| *s == src) {
                    continue;
                }
                match load_image_cached(ctx.loader, &src) {
                    Ok(img) => n.paint_images.push((src, img)),
                    Err(e) => n.image_error = Some(e),
                }
            }
        }
        if n.el.kind == Kind::Icon && !hidden[i] {
            let name = n.el.icon.clone().unwrap_or_default();
            if crate::icons::lookup(&name).is_none() {
                let drew = crate::icons::substitute(&name);
                diags.push(Diag {
                    line: n.el.line,
                    path: n.path.clone(),
                    msg: match &drew {
                        Some(d) => format!("unknown icon `{}`; drew `{}` (closest by meaning); write `icon \"{}\"` or search `underpaint icons {}`{}", name, d, d, name.replace([':', '-'], " "), crate::icons::suggest(&name)),
                        None => format!("unknown icon `{}`; search by meaning with `underpaint icons QUERY`{}", name, crate::icons::suggest(&name)),
                    },
                    error: drew.is_none(),
                });
            }
        }
    }
    let mut tree: TaffyTree<usize> = TaffyTree::new();
    tree.disable_rounding();
    let mut ids: Vec<NodeId> = vec![NodeId::from(0u64); nodes.len()];
    for i in (0..nodes.len()).rev() {
        let parent_dir = nodes[i].parent.map(|p| nodes[p].el.dir);
        let mut style = style_for(&nodes[i], parent_dir, i == 0);
        if i > 0 && !nodes[i].el.visible {
            style.display = Display::None;
        }
        if i == 0 {
            style.size.width = Dimension::length(screen.w);
            style.size.height = match screen.h {
                SizeSpec::Fixed(h) => Dimension::length(h),
                _ => Dimension::auto(),
            };
        }
        if nodes[i].el.kind == Kind::Image && nodes[i].el.aspect.is_none() && image_keeps_aspect(&nodes[i].el) {
            if let Some(img) = &nodes[i].image {
                if img.h > 0 {
                    style.aspect_ratio = Some(img.w as f32 / img.h as f32);
                }
            } else {
                style.aspect_ratio = Some(1.0);
            }
        }
        let kids: Vec<NodeId> = nodes[i].children.iter().map(|&c| ids[c]).collect();
        let id = if kids.is_empty() {
            tree.new_leaf_with_context(style, i).unwrap()
        } else {
            let id = tree.new_with_children(style, &kids).unwrap();
            tree.set_node_context(id, Some(i)).unwrap();
            id
        };
        ids[i] = id;
    }
    let avail = Size {
        width: AvailableSpace::Definite(screen.w),
        height: match screen.h {
            SizeSpec::Fixed(h) => AvailableSpace::Definite(h),
            _ => AvailableSpace::MaxContent,
        },
    };
    let engine = ctx.text;
    let nodes_ref = &nodes;
    tree.compute_layout_with_measure(ids[0], avail, |inputs, _id, nctx, style| {
        let idx = nctx.map(|c| *c);
        let mut out = taffy::compute_leaf_layout(inputs, style, |_, _| 0.0, |known, avail| match idx {
            Some(i) => {
                let n = &nodes_ref[i];
                match n.el.kind {
                    Kind::Text => measure_text(engine, &n.el, known, avail),
                    Kind::Image => measure_image(n.image.as_deref(), &n.el, known),
                    _ => Size { width: known.width.unwrap_or(0.0), height: known.height.unwrap_or(0.0) },
                }
            }
            None => Size::ZERO,
        });
        if let Some(i) = idx {
            let n = &nodes_ref[i];
            if n.el.kind == Kind::Text && n.el.has_text() {
                let tl = engine.layout_el(&n.el, None, Some(1));
                out.baselines.first = Some(tl.baseline);
            }
        }
        out
    })
    .unwrap();
    let mut stack: Vec<(usize, f32, f32)> = vec![(0, 0.0, 0.0)];
    while let Some((i, px, py)) = stack.pop() {
        let l = tree.layout(ids[i]).unwrap();
        let r = Rect::new(px + l.location.x, py + l.location.y, l.size.width, l.size.height);
        nodes[i].rect = r;
        for &c in nodes[i].children.clone().iter() {
            stack.push((c, r.x, r.y));
        }
    }
    let n = nodes.len();
    for i in 0..n {
        let (clip, op) = match nodes[i].parent {
            Some(p) => {
                let pc = nodes[p].clip;
                let own = if nodes[p].el.clip { Some(nodes[p].rect) } else { None };
                let c = match (pc, own) {
                    (Some(a), Some(b)) => Some(a.intersect(&b).unwrap_or(Rect::new(b.x, b.y, 0.0, 0.0))),
                    (a, None) => a,
                    (None, b) => b,
                };
                (c, nodes[p].opacity * nodes[i].el.opacity)
            }
            None => (None, nodes[i].el.opacity),
        };
        nodes[i].clip = clip;
        nodes[i].opacity = op;
        if nodes[i].el.kind == Kind::Text {
            let wraps = nodes[i].el.text_wraps();
            let w = nodes[i].rect.w;
            let tl = ctx.text.layout_el(&nodes[i].el, if wraps { Some(w) } else { None }, if wraps { nodes[i].el.max_lines } else { None });
            nodes[i].text = Some(tl);
        }
    }
    let h = match screen.h {
        SizeSpec::Fixed(h) => h,
        _ => nodes[0].rect.h,
    };
    for d in diags.iter_mut() {
        if d.path.is_empty() {
            if let Some(n) = nodes.iter().find(|n| n.el.line == d.line && d.line > 0) {
                d.path = n.path.clone();
            }
        }
    }
    let h = if h > crate::model::MAX_SIDE {
        diags.push(Diag { line: 0, path: nodes[0].path.clone(), msg: format!("screen content is {} px tall; drawing the first {} px", crate::value::fmt_px(h), crate::model::MAX_SIDE), error: false });
        crate::model::MAX_SIDE
    } else {
        h
    };
    Scene { name: screen.name.clone(), w: screen.w, h, grid: screen.grid, target: screen.target, nodes, diags }
}

pub fn layout_at_width(screen: &Screen, ctx: &LayoutCtx, w: f32) -> Scene {
    let mut s = screen.clone();
    s.w = w;
    s.root.w = SizeSpec::Fixed(w);
    build_scene(&s, ctx)
}

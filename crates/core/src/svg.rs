use crate::checks::{Report, Severity};
use crate::image::b64_encode;
use crate::layout::{line_x, Rect, Scene};
use crate::model::{Fit, Kind};
use crate::render::rrect_path;
use crate::text::{TextEngine, TextLayout};
use crate::value::{Color, Paint};
use std::fmt::Write as _;
use tiny_skia::{Path, PathSegment, Transform};

fn f(v: f32) -> String {
    let r = (v * 100.0).round() / 100.0;
    if (r - r.round()).abs() < 1e-4 {
        format!("{}", r.round() as i64)
    } else {
        format!("{}", r)
    }
}

pub fn path_d(p: &Path) -> String {
    let mut d = String::new();
    for seg in p.segments() {
        match seg {
            PathSegment::MoveTo(a) => {
                let _ = write!(d, "M{} {}", f(a.x), f(a.y));
            }
            PathSegment::LineTo(a) => {
                let _ = write!(d, "L{} {}", f(a.x), f(a.y));
            }
            PathSegment::QuadTo(a, b) => {
                let _ = write!(d, "Q{} {} {} {}", f(a.x), f(a.y), f(b.x), f(b.y));
            }
            PathSegment::CubicTo(a, b, c) => {
                let _ = write!(d, "C{} {} {} {} {} {}", f(a.x), f(a.y), f(b.x), f(b.y), f(c.x), f(c.y));
            }
            PathSegment::Close => d.push('Z'),
        }
    }
    d
}

fn fill_attr(c: Color) -> String {
    if c.a >= 0.999 {
        format!("fill=\"{}\"", c.hex())
    } else {
        format!("fill=\"{}\" fill-opacity=\"{}\"", Color { a: 1.0, ..c }.hex(), f(c.a))
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

struct W<'a> {
    s: &'a Scene,
    engine: &'a TextEngine,
    defs: String,
    body: String,
    next: usize,
}

impl<'a> W<'a> {
    fn id(&mut self, p: &str) -> String {
        self.next += 1;
        format!("{}{}", p, self.next)
    }

    fn text_paths(&self, tl: &TextLayout, r: Rect, align: crate::model::TextAlign) -> String {
        let k = tl.font_size / self.engine.upem;
        let mut d = String::new();
        for (li, line) in tl.lines.iter().enumerate() {
            let x0 = line_x(r, line.width, align);
            let base = r.y + li as f32 * tl.line_height + tl.baseline;
            for g in &line.glyphs {
                if let Some(p) = self.engine.glyph_path(g.gid, tl.wght, tl.opsz) {
                    if let Some(tp) = p.transform(Transform::from_row(k, 0.0, 0.0, -k, x0 + g.x, base - g.dy)) {
                        d.push_str(&path_d(&tp));
                    }
                }
            }
        }
        d
    }

    fn node(&mut self, i: usize) {
        let s = self.s;
        let n = &s.nodes[i];
        let e = &n.el;
        if !e.visible {
            return;
        }
        let r = n.rect;
        let mut open = 0;
        let label = match e.kind {
            Kind::Text => format!(" aria-label=\"{}\"", esc(e.text.as_deref().unwrap_or(""))),
            _ => String::new(),
        };
        let _ = write!(self.body, "<g data-p=\"{}\"{}", esc(&n.path), label);
        if e.opacity < 0.999 {
            let _ = write!(self.body, " opacity=\"{}\"", f(e.opacity));
        }
        self.body.push('>');
        open += 1;
        let rr = rrect_path(r, e.radius);
        for sh in &e.shadows {
            let sr = Rect::new(r.x + sh.x - sh.spread, r.y + sh.y - sh.spread, r.w + 2.0 * sh.spread, r.h + 2.0 * sh.spread);
            if let Some(p) = rrect_path(sr, e.radius.map(|v| if v > 0.0 { v + sh.spread } else { v })) {
                if sh.blur > 0.0 {
                    let fid = self.id("f");
                    let _ = write!(self.defs, "<filter id=\"{}\" x=\"-50%\" y=\"-50%\" width=\"200%\" height=\"200%\"><feGaussianBlur stdDeviation=\"{}\"/></filter>", fid, f(sh.blur / 2.0));
                    let _ = write!(self.body, "<path d=\"{}\" {} filter=\"url(#{})\"/>", path_d(&p), fill_attr(sh.color), fid);
                } else {
                    let _ = write!(self.body, "<path d=\"{}\" {}/>", path_d(&p), fill_attr(sh.color));
                }
            }
        }
        if let (Some(fill), Some(p)) = (&e.fill, &rr) {
            match fill {
                Paint::Solid(c) => {
                    let _ = write!(self.body, "<path d=\"{}\" {}/>", path_d(p), fill_attr(*c));
                }
                Paint::Linear { angle, stops } => {
                    let gid = self.id("g");
                    let rad = angle.to_radians();
                    let (dx, dy) = (rad.sin(), -rad.cos());
                    let half = (r.w * dx.abs() + r.h * dy.abs()) / 2.0;
                    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
                    let _ = write!(
                        self.defs,
                        "<linearGradient id=\"{}\" gradientUnits=\"userSpaceOnUse\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\">",
                        gid,
                        f(cx - dx * half),
                        f(cy - dy * half),
                        f(cx + dx * half),
                        f(cy + dy * half)
                    );
                    for (p, c) in stops {
                        let _ = write!(self.defs, "<stop offset=\"{}\" stop-color=\"{}\" stop-opacity=\"{}\"/>", f(*p), Color { a: 1.0, ..*c }.hex(), f(c.a));
                    }
                    self.defs.push_str("</linearGradient>");
                    let _ = write!(self.body, "<path d=\"{}\" fill=\"url(#{})\"/>", path_d(p), gid);
                }
            }
        }
        match e.kind {
            Kind::Image => {
                if let (Some(img), Some(p)) = (&n.image, &rr) {
                    let cid = self.id("c");
                    let _ = write!(self.defs, "<clipPath id=\"{}\"><path d=\"{}\"/></clipPath>", cid, path_d(p));
                    let par = match e.fit {
                        Fit::Cover => "xMidYMid slice",
                        Fit::Contain => "xMidYMid meet",
                        Fit::Fill => "none",
                    };
                    let data = img.png.as_ref().map(|b| b64_encode(b)).unwrap_or_default();
                    let alt = e.alt.clone().unwrap_or_default();
                    let _ = write!(
                        self.body,
                        "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" preserveAspectRatio=\"{}\" clip-path=\"url(#{})\" href=\"data:image/png;base64,{}\"><title>{}</title></image>",
                        f(r.x),
                        f(r.y),
                        f(r.w),
                        f(r.h),
                        par,
                        cid,
                        data,
                        esc(&alt)
                    );
                } else if let Some(p) = &rr {
                    let _ = write!(self.body, "<path d=\"{}\" fill=\"#E5E7EB\"/>", path_d(p));
                }
            }
            Kind::Icon => {
                if let Some(icon) = crate::icons::lookup(e.icon.as_deref().unwrap_or("")) {
                    let k = (r.w / 24.0).min(r.h / 24.0);
                    let ox = r.x + (r.w - 24.0 * k) / 2.0;
                    let oy = r.y + (r.h - 24.0 * k) / 2.0;
                    let c = e.color;
                    let _ = write!(
                        self.body,
                        "<g transform=\"translate({} {}) scale({})\" fill=\"none\" stroke=\"{}\" stroke-opacity=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\">{}</g>",
                        f(ox),
                        f(oy),
                        f(k),
                        Color { a: 1.0, ..c }.hex(),
                        f(c.a),
                        f(e.icon_stroke),
                        icon.svg
                    );
                }
            }
            Kind::Text => {
                if let Some(tl) = &n.text {
                    let d = self.text_paths(tl, r, e.text_align);
                    if !d.is_empty() {
                        let _ = write!(self.body, "<path d=\"{}\" {}/>", d, fill_attr(e.color));
                    }
                }
            }
            _ => {}
        }
        if !n.children.is_empty() {
            if e.clip {
                if let Some(p) = &rr {
                    let cid = self.id("c");
                    let _ = write!(self.defs, "<clipPath id=\"{}\"><path d=\"{}\"/></clipPath>", cid, path_d(p));
                    let _ = write!(self.body, "<g clip-path=\"url(#{})\">", cid);
                    open += 1;
                }
            }
            for &c in &n.children.clone() {
                self.node(c);
            }
            if e.clip && rr.is_some() {
                self.body.push_str("</g>");
                open -= 1;
            }
        }
        if let Some((sw, col)) = e.stroke {
            let inset = Rect::new(r.x + sw / 2.0, r.y + sw / 2.0, (r.w - sw).max(0.0), (r.h - sw).max(0.0));
            if let Some(p) = rrect_path(inset, e.radius.map(|v| (v - sw / 2.0).max(0.0))) {
                let _ = write!(
                    self.body,
                    "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-opacity=\"{}\" stroke-width=\"{}\"/>",
                    path_d(&p),
                    Color { a: 1.0, ..col }.hex(),
                    f(col.a),
                    f(sw)
                );
            }
        }
        for _ in 0..open {
            self.body.push_str("</g>");
        }
    }
}

pub fn export(s: &Scene, engine: &TextEngine, overlay: Option<&Report>) -> String {
    let mut w = W { s, engine, defs: String::new(), body: String::new(), next: 0 };
    w.node(0);
    if let Some(rep) = overlay {
        for d in &rep.defects {
            if d.rect.w <= 0.0 && d.rect.h <= 0.0 {
                continue;
            }
            let col = if d.severity == Severity::Error { "#E11D48" } else { "#D97706" };
            let r = d.rect;
            let _ = write!(
                w.body,
                "<g data-defect=\"{}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" fill-opacity=\"0.12\" stroke=\"{}\" stroke-width=\"2\"{}/>",
                d.id,
                f(r.x),
                f(r.y),
                f(r.w.max(1.0)),
                f(r.h.max(1.0)),
                col,
                col,
                if d.severity == Severity::Warning { " stroke-dasharray=\"4 3\"" } else { "" }
            );
            let label = format!("{} {}", d.id, d.tag);
            let spec = crate::text::TextSpec { text: label.clone(), size: 11.0, weight: 600.0, tracking: 0.0, line_height: 16.0, upper: false };
            let tl = engine.layout(&spec, None, None);
            let lx = r.x.max(2.0).min(s.w - tl.width - 12.0).max(0.0);
            let ly = if r.y >= 20.0 { r.y - 18.0 } else { r.bottom() + 2.0 };
            let _ = write!(w.body, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"16\" rx=\"3\" fill=\"{}\"/>", f(lx), f(ly), f(tl.width + 10.0), col);
            let d_text = w.text_paths(&tl, Rect::new(lx + 5.0, ly, tl.width, 16.0), crate::model::TextAlign::Left);
            let _ = write!(w.body, "<path d=\"{}\" fill=\"#FFFFFF\"><title>{}</title></path></g>", d_text, esc(&d.message));
        }
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\"><title>{}</title><defs>{}</defs>{}</svg>\n",
        f(s.w),
        f(s.h),
        f(s.w),
        f(s.h),
        esc(&s.name),
        w.defs,
        w.body
    )
}

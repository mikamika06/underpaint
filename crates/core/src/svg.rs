use crate::checks::{Report, Severity};
use crate::image::b64_encode;
use crate::layout::{Rect, Scene, SNode};
use crate::model::{Fit, Kind};
use crate::paint::{self, StrokeAlign};
use crate::shapes::{self, ShapePath};
use crate::text::{Placed, TextEngine, TextLayout};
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

fn col(c: Color) -> String {
    Color { a: 1.0, ..c }.hex()
}

fn fill_attr(c: Color) -> String {
    if c.a >= 0.999 {
        format!("fill=\"{}\"", col(c))
    } else {
        format!("fill=\"{}\" fill-opacity=\"{}\"", col(c), f(c.a))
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
    w: f32,
    h: f32,
}

fn is_box(e: &crate::model::El) -> bool {
    e.shape.is_none() && e.chart.is_none() && e.kind != Kind::Icon && !(e.kind == Kind::Text && e.paint_list().is_empty() && e.stroke.is_none())
}

impl<'a> W<'a> {
    fn id(&mut self, p: &str) -> String {
        self.next += 1;
        format!("{}{}", p, self.next)
    }

    fn stops(&mut self, stops: &[(f32, Color)]) {
        for (p, c) in paint::premul_stops(stops) {
            let _ = write!(self.defs, "<stop offset=\"{}\" stop-color=\"{}\" stop-opacity=\"{}\"/>", (p.clamp(0.0, 1.0) * 10000.0).round() / 10000.0, col(c), (c.a * 1000.0).round() / 1000.0);
        }
    }

    fn paint_ref(&mut self, p: &Paint, r: Rect) -> Option<String> {
        match p {
            Paint::Solid(c) => Some(fill_attr(*c)),
            Paint::Linear { angle, stops } => {
                let gid = self.id("g");
                let (a, b) = paint::linear_points(*angle, r);
                let _ = write!(self.defs, "<linearGradient id=\"{}\" gradientUnits=\"userSpaceOnUse\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\">", gid, f(a.x), f(a.y), f(b.x), f(b.y));
                self.stops(stops);
                self.defs.push_str("</linearGradient>");
                Some(format!("fill=\"url(#{})\"", gid))
            }
            Paint::Radial { cx, cy, stops } => {
                let gid = self.id("g");
                let (c, rad) = paint::radial_geometry(*cx, *cy, r);
                let _ = write!(self.defs, "<radialGradient id=\"{}\" gradientUnits=\"userSpaceOnUse\" cx=\"{}\" cy=\"{}\" r=\"{}\">", gid, f(c.x), f(c.y), f(rad.max(0.01)));
                self.stops(stops);
                self.defs.push_str("</radialGradient>");
                Some(format!("fill=\"url(#{})\"", gid))
            }
            Paint::Image { .. } => None,
        }
    }

    fn clip_def(&mut self, d: &str, rule_evenodd: bool) -> String {
        let cid = self.id("c");
        let _ = write!(self.defs, "<clipPath id=\"{}\"><path d=\"{}\"{}/></clipPath>", cid, d, if rule_evenodd { " clip-rule=\"evenodd\"" } else { "" });
        cid
    }

    fn image_el(&mut self, n: &SNode, src: &str, fit: Fit, opacity: f32, r: Rect, clip_d: &str) {
        let img = if n.el.kind == Kind::Image && n.el.src.as_deref() == Some(src) { n.image.clone() } else { n.paint_images.iter().find(|(s, _)| s == src).map(|(_, i)| i.clone()) };
        let Some(img) = img else { return };
        let cid = self.clip_def(clip_d, false);
        let sharp = src.starts_with("art:").then(|| {
            let side = |v: f32| ((v * 2.0).ceil().max(1.0) as u32).min(4096);
            crate::art::render_src(src, side(r.w), side(r.h), 2.0).ok().map(|pm| crate::image::encode_png(&pm))
        }).flatten();
        let (dest, data) = match &sharp {
            Some(png) => (r, b64_encode(png)),
            None => (paint::snap_image(fit, r, img.w as f32, img.h as f32, Transform::identity()).1, img.png.as_ref().map(|b| b64_encode(b)).unwrap_or_default()),
        };
        let alt = n.el.alt.clone().unwrap_or_default();
        let _ = write!(
            self.body,
            "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" preserveAspectRatio=\"none\" clip-path=\"url(#{})\"{} href=\"data:image/png;base64,{}\"><title>{}</title></image>",
            f(dest.x),
            f(dest.y),
            f(dest.w),
            f(dest.h),
            cid,
            if opacity < 0.999 { format!(" opacity=\"{}\"", f(opacity)) } else { String::new() },
            data,
            esc(&alt)
        );
    }

    fn fills(&mut self, n: &SNode, d: &str, r: Rect, list: &[Paint], extra: &str) {
        for p in list.iter().rev() {
            if let Paint::Image { src, fit, opacity } = p {
                self.image_el(n, src, *fit, *opacity, r, d);
                continue;
            }
            if let Some(a) = self.paint_ref(p, r) {
                let _ = write!(self.body, "<path d=\"{}\" {}{}/>", d, a, extra);
            }
        }
    }

    fn glyphs(&mut self, placed: &Placed, color: Option<Color>) {
        for run in &placed.runs {
            let inst = &run.inst;
            let k = run.size / inst.upem;
            let mut d = String::new();
            for &(gid, x, y) in &run.glyphs {
                if let Some(p) = self.engine.fonts.outline(inst, gid) {
                    if let Some(tp) = (*p).clone().transform(Transform::from_row(k, 0.0, 0.0, -k, x, y)) {
                        d.push_str(&path_d(&tp));
                    }
                }
            }
            if d.is_empty() {
                continue;
            }
            let c = color.unwrap_or(run.color);
            let bold = if run.synth_bold { format!(" stroke=\"{}\" stroke-opacity=\"{}\" stroke-width=\"{}\" stroke-linejoin=\"round\"", col(c), f(c.a), f(run.size * crate::fonts::SYNTH_BOLD_EM)) } else { String::new() };
            let _ = write!(self.body, "<path d=\"{}\" {}{}/>", d, fill_attr(c), bold);
        }
        for dd in &placed.deco {
            let c = color.unwrap_or(dd.color);
            let _ = write!(self.body, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" {}/>", f(dd.x), f(dd.y), f(dd.w), f(dd.h), fill_attr(c));
        }
    }

    fn text_paths(&self, tl: &TextLayout, r: Rect, align: crate::model::TextAlign) -> String {
        let placed = tl.place(r, align);
        let mut d = String::new();
        for run in &placed.runs {
            let k = run.size / run.inst.upem;
            for &(gid, x, y) in &run.glyphs {
                if let Some(p) = self.engine.fonts.outline(&run.inst, gid) {
                    if let Some(tp) = (*p).clone().transform(Transform::from_row(k, 0.0, 0.0, -k, x, y)) {
                        d.push_str(&path_d(&tp));
                    }
                }
            }
        }
        d
    }

    fn shape_paths(&mut self, n: &SNode, paths: &[ShapePath]) {
        let r = n.rect;
        let lr = Rect::new(0.0, 0.0, r.w, r.h);
        let _ = write!(self.body, "<g transform=\"translate({} {})\">", f(r.x), f(r.y));
        for sp in paths {
            let d = path_d(&sp.path);
            let pr = if n.el.chart.is_some() {
                let b = sp.path.bounds();
                Rect::new(b.left(), b.top(), b.width(), b.height())
            } else {
                lr
            };
            let op = if sp.opacity < 0.999 { format!(" opacity=\"{}\"", f(sp.opacity)) } else { String::new() };
            self.fills(n, &d, pr, &sp.fills, &op);
            if let Some(st) = &sp.stroke {
                if st.width <= 0.0 || st.color.a <= 0.0 {
                    continue;
                }
                let dash = if st.dash.is_empty() { String::new() } else { format!(" stroke-dasharray=\"{}\"", st.dash.iter().map(|v| f(*v)).collect::<Vec<_>>().join(" ")) };
                let base = format!(
                    "fill=\"none\" stroke=\"{}\" stroke-opacity=\"{}\" stroke-linecap=\"{}\" stroke-linejoin=\"{}\"{}{}",
                    col(st.color),
                    f(st.color.a),
                    shapes::cap_name(st.cap),
                    shapes::join_name(st.join),
                    dash,
                    op
                );
                match (st.align, sp.closed) {
                    (StrokeAlign::Inside, true) => {
                        let cid = self.clip_def(&d, false);
                        let _ = write!(self.body, "<path d=\"{}\" {} stroke-width=\"{}\" clip-path=\"url(#{})\"/>", d, base, f(st.width * 2.0), cid);
                    }
                    (StrokeAlign::Outside, true) => {
                        let mid = self.id("m");
                        let _ = write!(self.defs, "<mask id=\"{}\" maskUnits=\"userSpaceOnUse\" x=\"-10000\" y=\"-10000\" width=\"20000\" height=\"20000\"><rect x=\"-10000\" y=\"-10000\" width=\"20000\" height=\"20000\" fill=\"#fff\"/><path d=\"{}\" fill=\"#000\" transform=\"translate({} {})\"/></mask>", mid, d, f(r.x), f(r.y));
                        let _ = write!(self.body, "<path d=\"{}\" {} stroke-width=\"{}\" mask=\"url(#{})\"/>", d, base, f(st.width * 2.0), mid);
                    }
                    _ => {
                        let _ = write!(self.body, "<path d=\"{}\" {} stroke-width=\"{}\"/>", d, base, f(st.width));
                    }
                }
            }
        }
        self.body.push_str("</g>");
    }

    fn shadow_filter(&mut self, shadows: &[crate::value::Shadow]) -> String {
        let fid = self.id("f");
        let _ = write!(self.defs, "<filter id=\"{}\" x=\"-100%\" y=\"-100%\" width=\"300%\" height=\"300%\" color-interpolation-filters=\"sRGB\">", fid);
        let mut outs = Vec::new();
        for (k, s) in shadows.iter().enumerate() {
            let _ = write!(
                self.defs,
                "<feGaussianBlur in=\"SourceAlpha\" stdDeviation=\"{}\" result=\"b{k}\"/><feOffset in=\"b{k}\" dx=\"{}\" dy=\"{}\" result=\"o{k}\"/><feFlood flood-color=\"{}\" flood-opacity=\"{}\"/><feComposite in2=\"o{k}\" operator=\"in\" result=\"s{k}\"/>",
                f(s.blur / 2.0),
                f(s.x),
                f(s.y),
                col(s.color),
                f(s.color.a),
                k = k
            );
            outs.push(format!("s{}", k));
        }
        self.defs.push_str("<feMerge>");
        for o in outs.iter().rev() {
            let _ = write!(self.defs, "<feMergeNode in=\"{}\"/>", o);
        }
        self.defs.push_str("<feMergeNode in=\"SourceGraphic\"/></feMerge></filter>");
        fid
    }

    fn backdrop_blur(&mut self, i: usize, shape: &Path, sigma: f32) {
        let s = self.s;
        let mut chain = vec![i];
        while let Some(p) = s.nodes[*chain.last().unwrap_or(&0)].parent {
            chain.push(p);
        }
        chain.reverse();
        let mut refs = Vec::new();
        for w in chain.windows(2) {
            let (a, c) = (w[0], w[1]);
            refs.push(format!("o{}", a));
            for &sib in &s.nodes[a].children {
                if sib == c {
                    break;
                }
                refs.push(format!("s{}", sib));
            }
        }
        let b = shape.bounds();
        let p = (b.left(), b.top(), b.right(), b.bottom());
        let cid = self.clip_def(&path_d(shape), false);
        let fid = self.id("f");
        let _ = write!(
            self.defs,
            "<filter id=\"{}\" filterUnits=\"userSpaceOnUse\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" color-interpolation-filters=\"sRGB\"><feGaussianBlur stdDeviation=\"{}\" edgeMode=\"mirror\"/></filter>",
            fid,
            f(p.0),
            f(p.1),
            f(p.2 - p.0),
            f(p.3 - p.1),
            f(sigma)
        );
        let _ = write!(self.body, "<g clip-path=\"url(#{})\"><g filter=\"url(#{})\">", cid, fid);
        for r in refs {
            let _ = write!(self.body, "<use href=\"#{}\"/>", r);
        }
        self.body.push_str("</g></g>");
    }

    fn node(&mut self, i: usize) {
        let s = self.s;
        let n = &s.nodes[i];
        let e = &n.el;
        if !e.visible || e.opacity <= 0.0 {
            return;
        }
        let r = n.rect;
        let mut open = 0;
        let label = match e.kind {
            Kind::Text => format!(" aria-label=\"{}\"", esc(&crate::text::apply_case(&[(e.text.clone().unwrap_or_default(), crate::text::RunStyle::plain(16.0, 400.0))]).concat())),
            _ => String::new(),
        };
        let mut attrs = String::new();
        if e.opacity < 0.999 && i != 0 {
            let _ = write!(attrs, " opacity=\"{}\"", f(e.opacity));
        }
        if e.rotate != 0.0 {
            let _ = write!(attrs, " transform=\"rotate({} {} {})\"", f(e.rotate), f(r.x + r.w / 2.0), f(r.y + r.h / 2.0));
        }
        if e.blend != paint::Blend::Normal {
            let _ = write!(attrs, " style=\"mix-blend-mode:{}\"", e.blend.css());
        }
        if e.blur > 0.0 {
            let fid = self.id("f");
            let _ = write!(self.defs, "<filter id=\"{}\" x=\"-50%\" y=\"-50%\" width=\"200%\" height=\"200%\" color-interpolation-filters=\"sRGB\"><feGaussianBlur stdDeviation=\"{}\"/></filter>", fid, f(e.blur));
            let _ = write!(attrs, " filter=\"url(#{})\"", fid);
        }
        let _ = write!(self.body, "<g id=\"s{}\" data-p=\"{}\"{}{}>", i, esc(&n.path), label, attrs);
        open += 1;
        let boxy = is_box(e);
        let rr = shapes::rrect_path(r, e.radius);
        let rd = rr.as_ref().map(path_d).unwrap_or_default();
        let _ = write!(self.body, "<g id=\"o{}\">", i);
        if boxy {
            for sh in e.shadows.clone() {
                let rrs = shapes::css_radii(r, e.radius);
                let (sr, srr) = shapes::outset(r, &rrs, [sh.spread; 4], false);
                let Some(p) = shapes::rrect(Rect::new(sr.x + sh.x, sr.y + sh.y, sr.w, sr.h), &srr) else { continue };
                let outside = format!("M-10000 -10000H{}V{}H-10000Z{}", f(self.w + 10000.0), f(self.h + 10000.0), rd);
                let cid = self.clip_def(&outside, true);
                if sh.blur > 0.0 {
                    let fid = self.id("f");
                    let _ = write!(self.defs, "<filter id=\"{}\" x=\"-100%\" y=\"-100%\" width=\"300%\" height=\"300%\" color-interpolation-filters=\"sRGB\"><feGaussianBlur stdDeviation=\"{}\"/></filter>", fid, f(sh.blur / 2.0));
                    let _ = write!(self.body, "<g clip-path=\"url(#{})\"><path d=\"{}\" {} filter=\"url(#{})\"/></g>", cid, path_d(&p), fill_attr(sh.color), fid);
                } else {
                    let _ = write!(self.body, "<g clip-path=\"url(#{})\"><path d=\"{}\" {}/></g>", cid, path_d(&p), fill_attr(sh.color));
                }
            }
        }
        if e.bgblur > 0.0 {
            let shape = if boxy { rr.clone() } else { shapes::node_paths(e, r.w, r.h).iter().find(|p| p.closed).and_then(|p| p.path.clone().transform(Transform::from_translate(r.x, r.y))) };
            if let Some(sp) = shape {
                self.backdrop_blur(i, &sp, e.bgblur);
            }
        }
        if boxy && !rd.is_empty() {
            let list = e.paint_list();
            self.fills(n, &rd, r, &list, "");
            for sh in e.inner_shadows.clone() {
                let rrs = shapes::css_radii(r, e.radius);
                let (hr, hrr) = shapes::outset(r, &rrs, [-sh.spread; 4], false);
                let hole = if hr.w > 0.0 && hr.h > 0.0 { shapes::rrect(Rect::new(hr.x + sh.x, hr.y + sh.y, hr.w, hr.h), &hrr).map(|p| path_d(&p)).unwrap_or_default() } else { String::new() };
                let pad = sh.blur * 2.0 + sh.x.abs() + sh.y.abs() + sh.spread.abs() + 10.0;
                let outer = format!("M{} {}H{}V{}H{}Z{}", f(r.x - pad), f(r.y - pad), f(r.right() + pad), f(r.bottom() + pad), f(r.x - pad), hole);
                let cid = self.clip_def(&rd, false);
                let fid = self.id("f");
                let _ = write!(self.defs, "<filter id=\"{}\" x=\"-50%\" y=\"-50%\" width=\"200%\" height=\"200%\" color-interpolation-filters=\"sRGB\"><feGaussianBlur stdDeviation=\"{}\"/></filter>", fid, f(sh.blur / 2.0));
                let _ = write!(self.body, "<g clip-path=\"url(#{})\"><path d=\"{}\" fill-rule=\"evenodd\" {} filter=\"url(#{})\"/></g>", cid, outer, fill_attr(sh.color), fid);
            }
        }
        let silhouette = !boxy && !e.shadows.is_empty();
        if silhouette {
            let fid = self.shadow_filter(&e.shadows);
            let _ = write!(self.body, "<g filter=\"url(#{})\">", fid);
        }
        match e.kind {
            Kind::Image => {
                if let Some(src) = e.src.clone() {
                    if n.image.is_some() {
                        self.image_el(n, &src, e.fit, 1.0, r, &rd);
                    } else if !rd.is_empty() {
                        let _ = write!(self.body, "<path d=\"{}\" fill=\"#E5E7EB\"/>", rd);
                    }
                }
            }
            Kind::Text => {
                if let Some(tl) = &n.text {
                    let placed = tl.place(r, e.text_align);
                    self.glyphs(&placed, None);
                }
            }
            _ => {}
        }
        if !boxy {
            let paths = shapes::node_paths(e, r.w, r.h);
            if !paths.is_empty() {
                self.shape_paths(n, &paths);
            }
        }
        if silhouette {
            self.body.push_str("</g>");
        }
        self.body.push_str("</g>");
        if !n.children.is_empty() {
            let clipped = e.clip && !rd.is_empty();
            if clipped {
                let cid = self.clip_def(&rd, false);
                let _ = write!(self.body, "<g clip-path=\"url(#{})\">", cid);
            }
            for &c in &n.children.clone() {
                self.node(c);
            }
            if clipped {
                self.body.push_str("</g>");
            }
        }
        if boxy {
            if let Some((sw, c)) = e.stroke {
                if e.dash.is_empty() {
                    if let Some(p) = shapes::border_ring(r, e.radius, e.stroke_align, sw, e.stroke_sides) {
                        let _ = write!(self.body, "<path d=\"{}\" fill-rule=\"evenodd\" {}/>", path_d(&p), fill_attr(c));
                    }
                } else if let Some(p) = shapes::stroke_center_path(r, e.radius, e.stroke_align, sw) {
                    let _ = write!(
                        self.body,
                        "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-opacity=\"{}\" stroke-width=\"{}\" stroke-dasharray=\"{}\"/>",
                        path_d(&p),
                        col(c),
                        f(c.a),
                        f(sw),
                        e.dash.iter().map(|v| f(*v)).collect::<Vec<_>>().join(" ")
                    );
                }
            }
        }
        for _ in 0..open {
            self.body.push_str("</g>");
        }
    }
}

pub fn export(s: &Scene, engine: &TextEngine, overlay: Option<&Report>) -> String {
    let mut w = W { s, engine, defs: String::new(), body: String::new(), next: 0, w: s.w, h: s.h };
    if !s.nodes.is_empty() {
        w.node(0);
    }
    if let Some(rep) = overlay {
        for d in &rep.defects {
            if d.rect.w <= 0.0 && d.rect.h <= 0.0 {
                continue;
            }
            let c = if d.severity == Severity::Error { "#E11D48" } else { "#D97706" };
            let r = d.rect;
            let _ = write!(
                w.body,
                "<g data-defect=\"{}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" fill-opacity=\"0.12\" stroke=\"{}\" stroke-width=\"2\"{}/>",
                d.id,
                f(r.x),
                f(r.y),
                f(r.w.max(1.0)),
                f(r.h.max(1.0)),
                c,
                c,
                if d.severity == Severity::Warning { " stroke-dasharray=\"4 3\"" } else { "" }
            );
            let label = format!("{} {}", d.id, d.tag);
            let spec = crate::text::TextSpec { text: label.clone(), size: 11.0, weight: 600.0, tracking: 0.0, line_height: 16.0, upper: false };
            let tl = engine.layout(&spec, None, None);
            let lx = r.x.max(2.0).min(s.w - tl.width - 12.0).max(0.0);
            let ly = if r.y >= 20.0 { r.y - 18.0 } else { r.bottom() + 2.0 };
            let _ = write!(w.body, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"16\" rx=\"3\" fill=\"{}\"/>", f(lx), f(ly), f(tl.width + 10.0), c);
            let d_text = w.text_paths(&tl, Rect::new(lx + 5.0, ly, tl.width, 16.0), crate::model::TextAlign::Left);
            let _ = write!(w.body, "<path d=\"{}\" fill=\"#FFFFFF\"><title>{}</title></path></g>", d_text, esc(&d.message));
        }
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\" style=\"isolation:isolate\"><title>{}</title><defs>{}</defs>{}</svg>\n",
        f(s.w),
        f(s.h),
        f(s.w),
        f(s.h),
        esc(&s.name),
        w.defs,
        w.body
    )
}

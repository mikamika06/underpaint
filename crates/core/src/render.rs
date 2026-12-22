use crate::effects;
use crate::fonts::SYNTH_BOLD_EM;
use crate::image::ImageData;
use crate::layout::{Rect, Scene, SNode};
use crate::model::{El, Fit, Kind, TextAlign};
use crate::paint::{self, StrokeAlign};
use crate::shapes::{self, ShapePath};
use crate::text::{Placed, TextEngine, TextLayout};
use crate::value::{Color, Paint as VPaint, Shadow};
use std::borrow::Cow;
use tiny_skia::{FillRule, FilterQuality, IntRect, LineJoin, Mask, Paint, Path, PathBuilder, Pattern, Pixmap, PixmapPaint, SpreadMode, Stroke, StrokeDash, Transform};

#[derive(Clone, Copy, Debug)]
pub struct RenderOpts {
    pub scale: f32,
    pub hide_text: bool,
    pub hide_icons: bool,
}

impl Default for RenderOpts {
    fn default() -> Self {
        RenderOpts { scale: 1.0, hide_text: false, hide_icons: false }
    }
}

pub fn rrect_path(r: Rect, radii: [f32; 4]) -> Option<Path> {
    shapes::rrect_path(r, radii)
}

pub fn skia_paint(p: &VPaint, r: Rect) -> Paint<'static> {
    let mut paint = Paint { anti_alias: true, ..Default::default() };
    match paint::shader(p, r, None, 1.0) {
        Some(tiny_skia::Shader::Pattern(_)) | None => paint.set_color(p.average().skia()),
        Some(s) => paint.shader = s,
    }
    paint
}

pub fn blur(pm: &mut Pixmap, sigma: f32) {
    effects::blur_rgba(pm, sigma);
}

fn solid(c: Color) -> Paint<'static> {
    let mut p = Paint { anti_alias: true, ..Default::default() };
    p.set_color(c.skia());
    p
}

fn mask_mul(a: &mut Mask, b: &Mask) {
    for (x, y) in a.data_mut().iter_mut().zip(b.data().iter()) {
        *x = ((*x as u32 * *y as u32 + 127) / 255) as u8;
    }
}

fn downsample(src: &Pixmap, f: u32) -> Option<Pixmap> {
    let (w, h) = (src.width(), src.height());
    let (nw, nh) = ((w / f).max(1), (h / f).max(1));
    let mut out = Pixmap::new(nw, nh)?;
    let s = src.data();
    let d = out.data_mut();
    for y in 0..nh {
        for x in 0..nw {
            let mut acc = [0u32; 4];
            let mut n = 0u32;
            for yy in y * f..((y + 1) * f).min(h) {
                for xx in x * f..((x + 1) * f).min(w) {
                    let p = ((yy * w + xx) * 4) as usize;
                    for c in 0..4 {
                        acc[c] += s[p + c] as u32;
                    }
                    n += 1;
                }
            }
            let q = ((y * nw + x) * 4) as usize;
            for c in 0..4 {
                d[q + c] = ((acc[c] + n / 2) / n.max(1)) as u8;
            }
        }
    }
    Some(out)
}

fn image_for(img: &ImageData, k: f32) -> (Cow<'_, Pixmap>, f32) {
    if k < 0.5 && k > 0.0 {
        let f = (1.0 / k).floor() as u32;
        if f >= 2 {
            if let Some(p) = downsample(&img.pixmap, f) {
                return (Cow::Owned(p), f as f32);
            }
        }
    }
    (Cow::Borrowed(&img.pixmap), 1.0)
}

pub fn draw_glyph_runs(pm: &mut Pixmap, engine: &TextEngine, placed: &Placed, ts: Transform, mask: Option<&Mask>, color: Option<Color>) {
    for run in &placed.runs {
        let inst = &run.inst;
        let k = run.size / inst.upem;
        let paint = solid(color.unwrap_or(run.color));
        for &(gid, x, y) in &run.glyphs {
            let Some(path) = engine.fonts.outline(inst, gid) else { continue };
            let gts = ts.pre_concat(Transform::from_row(k, 0.0, 0.0, -k, x, y));
            pm.fill_path(&path, &paint, FillRule::Winding, gts, mask);
            if run.synth_bold {
                let st = Stroke { width: inst.upem * SYNTH_BOLD_EM, line_join: LineJoin::Round, ..Default::default() };
                pm.stroke_path(&path, &paint, &st, gts, mask);
            }
        }
    }
    for d in &placed.deco {
        if let Some(rr) = tiny_skia::Rect::from_xywh(d.x, d.y, d.w, d.h) {
            pm.fill_rect(rr, &solid(color.unwrap_or(d.color)), ts, mask);
        }
    }
}

struct Painter<'a> {
    scene: &'a Scene,
    engine: &'a TextEngine,
    opts: RenderOpts,
    pw: u32,
    ph: u32,
    ts: Vec<Transform>,
}

fn rotation(r: Rect, deg: f32) -> Transform {
    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    Transform::from_translate(cx, cy).pre_concat(Transform::from_rotate(deg)).pre_concat(Transform::from_translate(-cx, -cy))
}

pub fn node_transforms(scene: &Scene, base: Transform) -> Vec<Transform> {
    let mut out = vec![base; scene.nodes.len()];
    for i in 0..scene.nodes.len() {
        let n = &scene.nodes[i];
        let parent = n.parent.map(|p| out[p]).unwrap_or(base);
        out[i] = if n.el.rotate != 0.0 { parent.pre_concat(rotation(n.rect, n.el.rotate)) } else { parent };
    }
    out
}

fn is_box(e: &El) -> bool {
    e.shape.is_none() && e.chart.is_none() && e.kind != Kind::Icon && !(e.kind == Kind::Text && e.paint_list().is_empty() && e.stroke.is_none())
}

fn local_ts(r: Rect) -> Transform {
    Transform::from_translate(r.x, r.y)
}

impl<'a> Painter<'a> {
    fn path_mask(&self, path: &Path, ts: Transform, parent: Option<&Mask>) -> Option<Mask> {
        match parent {
            Some(m) => {
                let mut m2 = m.clone();
                m2.intersect_path(path, FillRule::Winding, true, ts);
                Some(m2)
            }
            None => {
                let mut m = Mask::new(self.pw, self.ph)?;
                m.fill_path(path, FillRule::Winding, true, ts);
                Some(m)
            }
        }
    }

    fn subtree_bounds(&self, i: usize) -> Option<(f32, f32, f32, f32)> {
        let mut acc: Option<(f32, f32, f32, f32)> = None;
        let mut stack = vec![i];
        while let Some(j) = stack.pop() {
            let n = &self.scene.nodes[j];
            let e = &n.el;
            let mut grow = e.blur * 3.0 + 2.0;
            for s in e.shadows.iter() {
                grow = grow.max(s.blur * 1.5 + s.x.abs().max(s.y.abs()) + s.spread.max(0.0) + 2.0);
            }
            if let Some((sw, _)) = e.stroke {
                grow += sw;
            }
            if let Some(sp) = &e.shape {
                if !sp.closed() {
                    grow += e.stroke.map(|s| s.0).unwrap_or(1.0);
                }
            }
            if e.chart.is_some() {
                grow += 12.0;
            }
            let r = n.rect;
            let mut pb = PathBuilder::new();
            if let Some(rr) = tiny_skia::Rect::from_ltrb(r.x - grow, r.y - grow, r.right() + grow.max(0.0) + 0.01, r.bottom() + grow.max(0.0) + 0.01) {
                pb.push_rect(rr);
            }
            if let Some(p) = pb.finish() {
                if let Some(b) = effects::device_bounds(&p, self.ts[j]) {
                    acc = Some(match acc {
                        Some(a) => (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)),
                        None => b,
                    });
                }
            }
            if n.text.is_some() {
                let r = n.rect;
                if let Some(t) = &n.text {
                    let extra = t.width.max(r.w) - r.w + t.font_size;
                    if let Some(rr) = tiny_skia::Rect::from_ltrb(r.x - t.font_size, r.y - t.font_size, r.right() + extra, r.y + t.height.max(r.h) + t.font_size) {
                        let mut pb = PathBuilder::new();
                        pb.push_rect(rr);
                        if let Some(b) = pb.finish().and_then(|p| effects::device_bounds(&p, self.ts[j])) {
                            acc = acc.map(|a| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)));
                        }
                    }
                }
            }
            if !e.clip || j == i {
                stack.extend(n.children.iter().copied());
            }
        }
        acc
    }

    fn paint(&self, i: usize, pm: &mut Pixmap, clip: Option<&Mask>) {
        let n = &self.scene.nodes[i];
        let e = &n.el;
        if !e.visible || e.opacity <= 0.0 {
            return;
        }
        if i != 0 && e.needs_layer() {
            let Some(b) = self.subtree_bounds(i) else { return };
            let margin = (e.blur * self.opts.scale * 3.0).ceil() + 2.0;
            let Some(ir) = effects::layer_bounds(self.pw, self.ph, b, margin) else { return };
            let Some(mut layer) = Pixmap::new(self.pw, self.ph) else { return };
            self.paint_node(i, &mut layer, None);
            if e.blur > 0.0 {
                let wide = IntRect::from_xywh(0, 0, self.pw, self.ph).and_then(|full| {
                    let x0 = (ir.x() - margin as i32).max(0);
                    let y0 = (ir.y() - margin as i32).max(0);
                    let x1 = (ir.right() + margin as i32).min(full.right());
                    let y1 = (ir.bottom() + margin as i32).min(full.bottom());
                    IntRect::from_ltrb(x0, y0, x1, y1)
                });
                if let Some(wr) = wide {
                    if let Some(mut part) = layer.clone_rect(wr) {
                        effects::blur_rgba(&mut part, e.blur * self.opts.scale);
                        layer.fill(tiny_skia::Color::TRANSPARENT);
                        layer.draw_pixmap(wr.x(), wr.y(), part.as_ref(), &PixmapPaint { blend_mode: tiny_skia::BlendMode::Source, ..Default::default() }, Transform::identity(), None);
                    }
                }
            }
            let pp = PixmapPaint { opacity: e.opacity, blend_mode: e.blend.skia(), quality: FilterQuality::Nearest };
            if let Some(part) = layer.clone_rect(ir) {
                let sub_clip = clip.and_then(|c| {
                    let mut m = Mask::new(ir.width(), ir.height())?;
                    let cw = c.width() as usize;
                    let w = ir.width() as usize;
                    let src = c.data();
                    let dst = m.data_mut();
                    for y in 0..ir.height() as usize {
                        let gy = y + ir.y() as usize;
                        let s = gy * cw + ir.x() as usize;
                        dst[y * w..y * w + w].copy_from_slice(&src[s..s + w]);
                    }
                    Some(m)
                });
                if clip.is_some() && sub_clip.is_none() {
                    return;
                }
                let mut tmp = Pixmap::new(ir.width(), ir.height());
                if let (Some(t), Some(sc)) = (tmp.as_mut(), sub_clip.as_ref()) {
                    t.draw_pixmap(0, 0, part.as_ref(), &PixmapPaint { blend_mode: tiny_skia::BlendMode::Source, ..Default::default() }, Transform::identity(), Some(sc));
                    pm.draw_pixmap(ir.x(), ir.y(), t.as_ref(), &pp, Transform::identity(), None);
                } else {
                    pm.draw_pixmap(ir.x(), ir.y(), part.as_ref(), &pp, Transform::identity(), None);
                }
            }
            return;
        }
        self.paint_node(i, pm, clip);
    }

    fn paint_node(&self, i: usize, pm: &mut Pixmap, clip: Option<&Mask>) {
        let n = &self.scene.nodes[i];
        let e = &n.el;
        let ts = self.ts[i];
        let r = n.rect;
        let boxy = is_box(e);
        let box_path = shapes::rrect_path(r, e.radius);
        let own_paths: Vec<ShapePath> = if boxy || (e.kind == Kind::Icon && self.opts.hide_icons) { Vec::new() } else { shapes::node_paths(e, r.w, r.h) };
        let lts = ts.pre_concat(local_ts(r));
        for s in &e.shadows {
            if boxy {
                self.box_shadow(pm, n, s, ts, clip);
            } else {
                self.silhouette_shadow(pm, i, s, ts, clip, &own_paths);
            }
        }
        if e.bgblur > 0.0 {
            let shape = if boxy { box_path.clone() } else { own_paths.iter().find(|p| p.closed).map(|p| p.path.clone()).and_then(|p| p.transform(local_ts(r))) };
            if let Some(p) = shape {
                effects::backdrop_blur(pm, &p, ts, e.bgblur * self.opts.scale, clip);
            }
        }
        if boxy {
            if let Some(p) = &box_path {
                for f in e.paint_list().iter().rev() {
                    self.fill_with(pm, p, r, f, n, ts, clip);
                }
                for s in &e.inner_shadows {
                    self.box_inner_shadow(pm, n, s, ts, clip, p);
                }
            }
        }
        match e.kind {
            Kind::Image => self.image(pm, i, ts, clip),
            Kind::Text if !self.opts.hide_text => {
                if let Some(tl) = &n.text {
                    let placed = tl.place(r, e.text_align);
                    draw_glyph_runs(pm, self.engine, &placed, ts, clip, None);
                }
            }
            Kind::Icon if self.opts.hide_icons => {}
            Kind::Icon if crate::icons::resolve(e.icon.as_deref().unwrap_or("")).is_none() => self.missing_icon(pm, n, ts, clip),
            _ => {}
        }
        if !own_paths.is_empty() {
            self.shape_paths(pm, &own_paths, n, lts, clip);
        }
        if !n.children.is_empty() {
            let own;
            let child_clip = if e.clip {
                own = box_path.as_ref().and_then(|p| self.path_mask(p, ts, clip));
                if own.is_none() {
                    return self.stroke_box(pm, n, ts, clip, boxy);
                }
                own.as_ref()
            } else {
                clip
            };
            for &c in &n.children {
                self.paint(c, pm, child_clip);
            }
        }
        self.stroke_box(pm, n, ts, clip, boxy);
    }

    fn fill_with(&self, pm: &mut Pixmap, path: &Path, r: Rect, f: &VPaint, n: &SNode, ts: Transform, clip: Option<&Mask>) {
        if let VPaint::Image { src, fit, opacity } = f {
            if src.starts_with("art:") && self.art_fill(pm, src, *opacity, r, path, ts, clip) {
                return;
            }
            let Some((_, img)) = n.paint_images.iter().find(|(s, _)| s == src) else { return };
            self.draw_image(pm, img, *fit, *opacity, r, path, ts, clip);
            return;
        }
        let Some(shader) = paint::shader(f, r, None, self.opts.scale) else { return };
        let paint = Paint { shader, anti_alias: true, ..Default::default() };
        pm.fill_path(path, &paint, FillRule::Winding, ts, clip);
    }

    #[allow(clippy::too_many_arguments)]
    fn art_fill(&self, pm: &mut Pixmap, src: &str, opacity: f32, r: Rect, path: &Path, ts: Transform, clip: Option<&Mask>) -> bool {
        let k = ts.sx.hypot(ts.ky).max(0.01);
        let pw = ((r.w * k).ceil().max(1.0) as u32).min(4096);
        let ph = ((r.h * k).ceil().max(1.0) as u32).min(4096);
        let Ok(art) = crate::art::render_src(src, pw, ph, k) else { return false };
        let pat_ts = Transform::from_row(r.w / pw as f32, 0.0, 0.0, r.h / ph as f32, r.x, r.y);
        let mut paint = Paint { anti_alias: true, ..Default::default() };
        paint.shader = Pattern::new(art.as_ref(), SpreadMode::Pad, FilterQuality::Bilinear, opacity, pat_ts);
        pm.fill_path(path, &paint, FillRule::Winding, ts, clip);
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_image(&self, pm: &mut Pixmap, img: &ImageData, fit: Fit, opacity: f32, r: Rect, path: &Path, ts: Transform, clip: Option<&Mask>) {
        let (its, dest) = paint::snap_image(fit, r, img.w as f32, img.h as f32, ts);
        let k = its.sx.abs().min(its.sy.abs()) * ts.sx.hypot(ts.ky).max(1e-6);
        let (pix, f) = image_for(img, k);
        let pts = its.pre_scale(f, f);
        let q = if k < 1.0 { FilterQuality::Bilinear } else { FilterQuality::Bicubic };
        let mut paint = Paint { anti_alias: true, ..Default::default() };
        paint.shader = Pattern::new(pix.as_ref().as_ref(), SpreadMode::Pad, q, opacity, pts);
        if fit == Fit::Contain {
            let m = self.path_mask(path, ts, clip);
            let mut pb = PathBuilder::new();
            if let Some(rr) = tiny_skia::Rect::from_xywh(dest.x, dest.y, dest.w, dest.h) {
                pb.push_rect(rr);
            }
            if let Some(dp) = pb.finish() {
                pm.fill_path(&dp, &paint, FillRule::Winding, ts, m.as_ref());
            }
        } else {
            pm.fill_path(path, &paint, FillRule::Winding, ts, clip);
        }
    }

    fn box_shadow(&self, pm: &mut Pixmap, n: &SNode, s: &Shadow, ts: Transform, clip: Option<&Mask>) {
        let r = n.rect;
        let rr = shapes::css_radii(r, n.el.radius);
        let (sr, srr) = shapes::outset(r, &rr, [s.spread; 4], false);
        let sr = Rect::new(sr.x + s.x, sr.y + s.y, sr.w, sr.h);
        let Some(sp) = shapes::rrect(sr, &srr) else { return };
        let cut = shapes::rrect(r, &rr);
        let sigma = s.blur / 2.0 * self.opts.scale;
        if sigma < 0.3 {
            let m = match &cut {
                Some(c) => {
                    let mut m = match clip {
                        Some(m) => m.clone(),
                        None => {
                            let mut m = match Mask::new(self.pw, self.ph) {
                                Some(m) => m,
                                None => return,
                            };
                            m.data_mut().fill(255);
                            m
                        }
                    };
                    let mut inv = match Mask::new(self.pw, self.ph) {
                        Some(m) => m,
                        None => return,
                    };
                    inv.fill_path(c, FillRule::Winding, true, ts);
                    inv.invert();
                    mask_mul(&mut m, &inv);
                    Some(m)
                }
                None => clip.cloned(),
            };
            pm.fill_path(&sp, &solid(s.color), FillRule::Winding, ts, m.as_ref());
            return;
        }
        effects::drop_shadow(pm, &sp, ts, sigma, s.color, clip, cut.as_ref(), ts);
    }

    fn box_inner_shadow(&self, pm: &mut Pixmap, n: &SNode, s: &Shadow, ts: Transform, clip: Option<&Mask>, boxp: &Path) {
        let r = n.rect;
        let rr = shapes::css_radii(r, n.el.radius);
        let (hr, hrr) = shapes::outset(r, &rr, [-s.spread; 4], false);
        let hole = if hr.w > 0.0 && hr.h > 0.0 { shapes::rrect(Rect::new(hr.x + s.x, hr.y + s.y, hr.w, hr.h), &hrr) } else { None };
        let sigma = (s.blur / 2.0 * self.opts.scale).max(0.0);
        effects::inner_shadow(pm, boxp, hole.as_ref(), ts, sigma, s.color, clip);
    }

    fn silhouette_shadow(&self, pm: &mut Pixmap, i: usize, s: &Shadow, ts: Transform, clip: Option<&Mask>, own: &[ShapePath]) {
        let n = &self.scene.nodes[i];
        let Some(mut layer) = Pixmap::new(self.pw, self.ph) else { return };
        let ots = ts.pre_translate(s.x, s.y);
        if let Some(tl) = &n.text {
            if !self.opts.hide_text {
                let placed = tl.place(n.rect, n.el.text_align);
                draw_glyph_runs(&mut layer, self.engine, &placed, ots, None, None);
            }
        }
        if !own.is_empty() {
            self.shape_paths(&mut layer, own, n, ots.pre_concat(local_ts(n.rect)), None);
        }
        let Some(b) = self.subtree_bounds(i) else { return };
        let sigma = s.blur / 2.0 * self.opts.scale;
        let margin = (sigma * 3.0).ceil() + 2.0 + s.x.abs().max(s.y.abs()) * self.opts.scale;
        let Some(ir) = effects::layer_bounds(self.pw, self.ph, b, margin) else { return };
        let Some(part) = layer.clone_rect(ir) else { return };
        let (w, h) = (ir.width() as usize, ir.height() as usize);
        let mut alpha: Vec<f32> = part.pixels().iter().map(|p| p.alpha() as f32 / 255.0).collect();
        effects::blur_alpha(&mut alpha, w, h, sigma, false);
        let Some(mut out) = Pixmap::new(ir.width(), ir.height()) else { return };
        let c = s.color.skia().premultiply();
        {
            let d = out.data_mut();
            for (k, a) in alpha.iter().enumerate() {
                let a = a.clamp(0.0, 1.0);
                d[k * 4] = (c.red() * a * 255.0 + 0.5) as u8;
                d[k * 4 + 1] = (c.green() * a * 255.0 + 0.5) as u8;
                d[k * 4 + 2] = (c.blue() * a * 255.0 + 0.5) as u8;
                d[k * 4 + 3] = (c.alpha() * a * 255.0 + 0.5) as u8;
            }
        }
        let sub_clip = clip.and_then(|cm| {
            let mut m = Mask::new(ir.width(), ir.height())?;
            let cw = cm.width() as usize;
            let src = cm.data();
            let dst = m.data_mut();
            for y in 0..h {
                let s0 = (y + ir.y() as usize) * cw + ir.x() as usize;
                dst[y * w..y * w + w].copy_from_slice(&src[s0..s0 + w]);
            }
            Some(m)
        });
        if let Some(sc) = &sub_clip {
            let Some(mut t) = Pixmap::new(ir.width(), ir.height()) else { return };
            t.draw_pixmap(0, 0, out.as_ref(), &PixmapPaint::default(), Transform::identity(), Some(sc));
            out = t;
        }
        pm.draw_pixmap(ir.x(), ir.y(), out.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    }

    fn shape_paths(&self, pm: &mut Pixmap, paths: &[ShapePath], n: &SNode, lts: Transform, clip: Option<&Mask>) {
        let lr = Rect::new(0.0, 0.0, n.rect.w, n.rect.h);
        for sp in paths {
            for f in sp.fills.iter().rev() {
                if let VPaint::Image { src, fit, opacity } = f {
                    if let Some((_, img)) = n.paint_images.iter().find(|(s, _)| s == src) {
                        self.draw_image(pm, img, *fit, *opacity * sp.opacity, lr, &sp.path, lts, clip);
                    }
                    continue;
                }
                let bounds = sp.path.bounds();
                let pr = if n.el.chart.is_some() { Rect::new(bounds.left(), bounds.top(), bounds.width(), bounds.height()) } else { lr };
                let Some(shader) = paint::shader(f, pr, None, self.opts.scale) else { continue };
                let mut paint = Paint { shader, anti_alias: true, ..Default::default() };
                if sp.opacity < 1.0 {
                    paint.shader.apply_opacity(sp.opacity);
                }
                pm.fill_path(&sp.path, &paint, FillRule::Winding, lts, clip);
            }
            if let Some(st) = &sp.stroke {
                if st.width <= 0.0 || st.color.a <= 0.0 {
                    continue;
                }
                let mut stroke = Stroke { width: st.width, line_cap: st.cap, line_join: st.join, ..Default::default() };
                if !st.dash.is_empty() {
                    let mut d = st.dash.clone();
                    if d.len() % 2 == 1 {
                        d.extend(st.dash.clone());
                    }
                    stroke.dash = StrokeDash::new(d, 0.0);
                }
                let paint = solid(st.color.with_alpha(sp.opacity));
                match (st.align, sp.closed) {
                    (StrokeAlign::Inside, true) => {
                        stroke.width *= 2.0;
                        let m = self.path_mask(&sp.path, lts, clip);
                        pm.stroke_path(&sp.path, &paint, &stroke, lts, m.as_ref());
                    }
                    (StrokeAlign::Outside, true) => {
                        stroke.width *= 2.0;
                        let Some(mut inv) = Mask::new(self.pw, self.ph) else { continue };
                        inv.fill_path(&sp.path, FillRule::Winding, true, lts);
                        inv.invert();
                        if let Some(c) = clip {
                            mask_mul(&mut inv, c);
                        }
                        pm.stroke_path(&sp.path, &paint, &stroke, lts, Some(&inv));
                    }
                    _ => pm.stroke_path(&sp.path, &paint, &stroke, lts, clip),
                }
            }
        }
    }

    fn stroke_box(&self, pm: &mut Pixmap, n: &SNode, ts: Transform, clip: Option<&Mask>, boxy: bool) {
        let e = &n.el;
        if !boxy {
            return;
        }
        let Some((sw, col)) = e.stroke else { return };
        if sw <= 0.0 {
            return;
        }
        let r = n.rect;
        if e.dash.is_empty() {
            if let Some(p) = shapes::border_ring(r, e.radius, e.stroke_align, sw, e.stroke_sides) {
                pm.fill_path(&p, &solid(col), FillRule::EvenOdd, ts, clip);
            }
            return;
        }
        let mut d = e.dash.clone();
        if d.len() % 2 == 1 {
            d.extend(e.dash.clone());
        }
        let stroke = Stroke { width: sw, dash: StrokeDash::new(d, 0.0), ..Default::default() };
        if e.stroke_sides.iter().all(|s| *s) {
            if let Some(p) = shapes::stroke_center_path(r, e.radius, e.stroke_align, sw) {
                pm.stroke_path(&p, &solid(col), &stroke, ts, clip);
            }
            return;
        }
        let off = match e.stroke_align {
            StrokeAlign::Inside => sw / 2.0,
            StrokeAlign::Center => 0.0,
            StrokeAlign::Outside => -sw / 2.0,
        };
        let mut pb = PathBuilder::new();
        let (x0, y0, x1, y1) = (r.x, r.y, r.right(), r.bottom());
        if e.stroke_sides[0] {
            pb.move_to(x0, y0 + off);
            pb.line_to(x1, y0 + off);
        }
        if e.stroke_sides[1] {
            pb.move_to(x1 - off, y0);
            pb.line_to(x1 - off, y1);
        }
        if e.stroke_sides[2] {
            pb.move_to(x0, y1 - off);
            pb.line_to(x1, y1 - off);
        }
        if e.stroke_sides[3] {
            pb.move_to(x0 + off, y0);
            pb.line_to(x0 + off, y1);
        }
        if let Some(p) = pb.finish() {
            pm.stroke_path(&p, &solid(col), &stroke, ts, clip);
        }
    }

    fn image(&self, pm: &mut Pixmap, i: usize, ts: Transform, clip: Option<&Mask>) {
        let n = &self.scene.nodes[i];
        let r = n.rect;
        let Some(path) = shapes::rrect_path(r, n.el.radius) else { return };
        if let Some(src) = n.el.src.as_deref().filter(|s| s.starts_with("art:")) {
            if self.art_fill(pm, src, 1.0, r, &path, ts, clip) {
                return;
            }
        }
        match &n.image {
            Some(img) => self.draw_image(pm, img, n.el.fit, 1.0, r, &path, ts, clip),
            None => {
                pm.fill_path(&path, &solid(Color::rgba8(0xE5, 0xE7, 0xEB, 255)), FillRule::Winding, ts, clip);
                let mut pb = PathBuilder::new();
                pb.move_to(r.x, r.y);
                pb.line_to(r.right(), r.bottom());
                pb.move_to(r.right(), r.y);
                pb.line_to(r.x, r.bottom());
                if let Some(p) = pb.finish() {
                    let stroke = Stroke { width: 1.0, ..Default::default() };
                    let own = self.path_mask(&path, ts, clip);
                    pm.stroke_path(&p, &solid(Color::rgba8(0x9C, 0xA3, 0xAF, 255)), &stroke, ts, own.as_ref().or(clip));
                }
            }
        }
    }

    fn missing_icon(&self, pm: &mut Pixmap, n: &SNode, ts: Transform, clip: Option<&Mask>) {
        if let Some(path) = shapes::rrect_path(n.rect, [2.0; 4]) {
            let stroke = Stroke { width: 1.5, dash: StrokeDash::new(vec![3.0, 2.0], 0.0), ..Default::default() };
            pm.stroke_path(&path, &solid(n.el.color), &stroke, ts, clip);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_text_layout(pm: &mut Pixmap, engine: &TextEngine, tl: &TextLayout, r: Rect, align: TextAlign, color: Color, _underline: bool, _strike: bool, ts: Transform, mask: Option<&Mask>) {
    let placed = tl.place(r, align);
    draw_glyph_runs(pm, engine, &placed, ts, mask, Some(color));
}

pub const MAX_PIXELS: f32 = 64_000_000.0;

pub fn fit_scale(w: f32, h: f32, scale: f32) -> f32 {
    let scale = if scale.is_finite() && scale > 0.0 { scale.min(8.0) } else { 1.0 };
    let px = w.max(1.0) * h.max(1.0) * scale * scale;
    if px > MAX_PIXELS {
        (MAX_PIXELS / (w.max(1.0) * h.max(1.0))).sqrt()
    } else {
        scale
    }
}

pub fn render(scene: &Scene, engine: &TextEngine, mut opts: RenderOpts) -> Pixmap {
    opts.scale = fit_scale(scene.w, scene.h, opts.scale);
    let pw = (scene.w * opts.scale).ceil().max(1.0) as u32;
    let ph = (scene.h * opts.scale).ceil().max(1.0) as u32;
    let mut pm = match Pixmap::new(pw, ph) {
        Some(p) => p,
        None => return Pixmap::new(1, 1).unwrap_or_else(|| unreachable!()),
    };
    if scene.nodes.is_empty() {
        return pm;
    }
    let base = Transform::from_scale(opts.scale, opts.scale);
    let ts = node_transforms(scene, base);
    let p = Painter { scene, engine, opts, pw, ph, ts };
    p.paint(0, &mut pm, None);
    pm
}

pub fn render_subtree(scene: &Scene, engine: &TextEngine, k: usize, scale: f32) -> Option<Pixmap> {
    let n = scene.nodes.get(k)?;
    let base = Transform::from_scale(scale, scale);
    let all = node_transforms(scene, base);
    let mut pb = PathBuilder::new();
    pb.push_rect(tiny_skia::Rect::from_ltrb(n.rect.x, n.rect.y, n.rect.right(), n.rect.bottom())?);
    let (x0, y0, x1, y1) = effects::device_bounds(&pb.finish()?, all[k])?;
    let (ox, oy) = ((x0 + 0.001).floor(), (y0 + 0.001).floor());
    let pw = (x1 - ox - 0.001).ceil().max(1.0).min(MAX_PIXELS) as u32;
    let ph = (y1 - oy - 0.001).ceil().max(1.0).min(MAX_PIXELS) as u32;
    let mut pm = Pixmap::new(pw, ph)?;
    let ts: Vec<Transform> = all.iter().map(|t| t.post_translate(-ox, -oy)).collect();
    let p = Painter { scene, engine, opts: RenderOpts { scale, ..Default::default() }, pw, ph, ts };
    p.paint(k, &mut pm, None);
    Some(pm)
}

pub fn draw_label(pm: &mut Pixmap, engine: &TextEngine, text: &str, x: f32, y: f32, bg: Color, scale: f32) -> Rect {
    let spec = crate::text::TextSpec { text: text.to_string(), size: 11.0, weight: 600.0, tracking: 0.0, line_height: 16.0, upper: false };
    let tl = engine.layout(&spec, None, None);
    let r = Rect::new(x, y, tl.width + 10.0, 16.0);
    let ts = Transform::from_scale(scale, scale);
    if let Some(path) = rrect_path(r, [3.0; 4]) {
        pm.fill_path(&path, &solid(bg), FillRule::Winding, ts, None);
    }
    draw_text_layout(pm, engine, &tl, Rect::new(x + 5.0, y, tl.width, 16.0), TextAlign::Left, Color::WHITE, false, false, ts, None);
    r
}

pub fn outline_rect(pm: &mut Pixmap, r: Rect, color: Color, fill_alpha: f32, width: f32, scale: f32, dashed: bool) {
    let ts = Transform::from_scale(scale, scale);
    let rr = Rect::new(r.x, r.y, r.w.max(1.0), r.h.max(1.0));
    if let Some(path) = rrect_path(rr, [0.0; 4]) {
        if fill_alpha > 0.0 {
            pm.fill_path(&path, &solid(color.with_alpha(fill_alpha)), FillRule::Winding, ts, None);
        }
        let mut stroke = Stroke { width, ..Default::default() };
        if dashed {
            stroke.dash = StrokeDash::new(vec![4.0, 3.0], 0.0);
        }
        pm.stroke_path(&path, &solid(color), &stroke, ts, None);
    }
}

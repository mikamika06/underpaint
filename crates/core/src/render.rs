use crate::layout::{line_x, Rect, Scene};
use crate::model::{Fit, Kind};
use crate::text::TextEngine;
use crate::value::{Color, Paint as VPaint};
use tiny_skia::{
    FillRule, FilterQuality, GradientStop, LineCap, LineJoin, LinearGradient, Mask, Paint, Path, PathBuilder, Pattern,
    Pixmap, PixmapPaint, Point, SpreadMode, Stroke, Transform,
};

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
    if r.w <= 0.0 || r.h <= 0.0 {
        return None;
    }
    let maxr = (r.w.min(r.h)) / 2.0;
    let [tl, tr, br, bl] = radii.map(|v| v.max(0.0).min(maxr));
    let mut pb = PathBuilder::new();
    if tl + tr + br + bl <= 0.0 {
        pb.push_rect(tiny_skia::Rect::from_xywh(r.x, r.y, r.w, r.h)?);
        return pb.finish();
    }
    let k = 0.552_284_8;
    let (x, y, w, h) = (r.x, r.y, r.w, r.h);
    pb.move_to(x + tl, y);
    pb.line_to(x + w - tr, y);
    if tr > 0.0 {
        pb.cubic_to(x + w - tr + tr * k, y, x + w, y + tr - tr * k, x + w, y + tr);
    }
    pb.line_to(x + w, y + h - br);
    if br > 0.0 {
        pb.cubic_to(x + w, y + h - br + br * k, x + w - br + br * k, y + h, x + w - br, y + h);
    }
    pb.line_to(x + bl, y + h);
    if bl > 0.0 {
        pb.cubic_to(x + bl - bl * k, y + h, x, y + h - bl + bl * k, x, y + h - bl);
    }
    pb.line_to(x, y + tl);
    if tl > 0.0 {
        pb.cubic_to(x, y + tl - tl * k, x + tl - tl * k, y, x + tl, y);
    }
    pb.close();
    pb.finish()
}

pub fn skia_paint(p: &VPaint, r: Rect) -> Paint<'static> {
    let mut paint = Paint { anti_alias: true, ..Default::default() };
    match p {
        VPaint::Solid(c) => paint.set_color(c.skia()),
        VPaint::Linear { angle, stops } => {
            let rad = angle.to_radians();
            let (dx, dy) = (rad.sin(), -rad.cos());
            let half = (r.w * dx.abs() + r.h * dy.abs()) / 2.0;
            let cx = r.x + r.w / 2.0;
            let cy = r.y + r.h / 2.0;
            let start = Point::from_xy(cx - dx * half, cy - dy * half);
            let end = Point::from_xy(cx + dx * half, cy + dy * half);
            let gs: Vec<GradientStop> = stops.iter().map(|(p, c)| GradientStop::new(*p, c.skia())).collect();
            match LinearGradient::new(start, end, gs, SpreadMode::Pad, Transform::identity()) {
                Some(sh) => paint.shader = sh,
                None => paint.set_color(p.average().skia()),
            }
        }
    }
    paint
}

fn solid(c: Color) -> Paint<'static> {
    let mut p = Paint { anti_alias: true, ..Default::default() };
    p.set_color(c.skia());
    p
}

fn box_blur_pass(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize, horiz: bool) {
    if r == 0 {
        dst.copy_from_slice(src);
        return;
    }
    let (outer, inner) = if horiz { (h, w) } else { (w, h) };
    let div = (2 * r + 1) as u32;
    for o in 0..outer {
        let idx = |i: usize| if horiz { (o * w + i) * 4 } else { (i * w + o) * 4 };
        let mut acc = [0u32; 4];
        for i in 0..=r.min(inner - 1) {
            let p = idx(i);
            for c in 0..4 {
                acc[c] += src[p + c] as u32;
            }
        }
        for i in 0..inner {
            let p = idx(i);
            for c in 0..4 {
                dst[p + c] = (acc[c] / div) as u8;
            }
            let add = i + r + 1;
            if add < inner {
                let q = idx(add);
                for c in 0..4 {
                    acc[c] += src[q + c] as u32;
                }
            }
            if i >= r {
                let q = idx(i - r);
                for c in 0..4 {
                    acc[c] -= src[q + c] as u32;
                }
            }
        }
    }
}

pub fn blur(pm: &mut Pixmap, sigma: f32) {
    if sigma < 0.3 {
        return;
    }
    let w = pm.width() as usize;
    let h = pm.height() as usize;
    let n = 3.0f32;
    let wi = ((12.0 * sigma * sigma / n) + 1.0).sqrt().floor();
    let wl = if (wi as i32) % 2 == 0 { wi - 1.0 } else { wi };
    let wu = wl + 2.0;
    let m = ((12.0 * sigma * sigma - n * wl * wl - 4.0 * n * wl - 3.0 * n) / (-4.0 * wl - 4.0)).round();
    let sizes: Vec<usize> = (0..3).map(|i| if (i as f32) < m { wl } else { wu }).map(|s| ((s - 1.0) / 2.0).max(0.0) as usize).collect();
    let mut tmp = vec![0u8; w * h * 4];
    for r in sizes {
        let data = pm.data_mut();
        box_blur_pass(data, &mut tmp, w, h, r, true);
        box_blur_pass(&tmp, data, w, h, r, false);
    }
}

struct Painter<'a> {
    scene: &'a Scene,
    engine: &'a TextEngine,
    opts: RenderOpts,
    ts: Transform,
    pw: u32,
    ph: u32,
}

impl<'a> Painter<'a> {
    fn mask_for(&self, parent: Option<&Mask>, r: Rect, radii: [f32; 4]) -> Option<Mask> {
        let path = rrect_path(r, radii)?;
        match parent {
            Some(m) => {
                let mut m2 = m.clone();
                m2.intersect_path(&path, FillRule::Winding, true, self.ts);
                Some(m2)
            }
            None => {
                let mut m = Mask::new(self.pw, self.ph)?;
                m.fill_path(&path, FillRule::Winding, true, self.ts);
                Some(m)
            }
        }
    }

    fn paint(&self, i: usize, pm: &mut Pixmap, mask: Option<&Mask>) {
        let n = &self.scene.nodes[i];
        let e = &n.el;
        if !e.visible || e.opacity <= 0.0 {
            return;
        }
        if e.opacity < 0.999 && i != 0 {
            if let Some(mut layer) = Pixmap::new(self.pw, self.ph) {
                self.paint_inner(i, &mut layer, mask);
                let pp = PixmapPaint { opacity: e.opacity, ..Default::default() };
                pm.draw_pixmap(0, 0, layer.as_ref(), &pp, Transform::identity(), None);
            }
            return;
        }
        self.paint_inner(i, pm, mask);
    }

    fn paint_inner(&self, i: usize, pm: &mut Pixmap, mask: Option<&Mask>) {
        let n = &self.scene.nodes[i];
        let e = &n.el;
        let r = n.rect;
        for s in &e.shadows {
            self.shadow(pm, r, e.radius, s, mask);
        }
        if let Some(fill) = &e.fill {
            if let Some(path) = rrect_path(r, e.radius) {
                let paint = skia_paint(fill, r);
                pm.fill_path(&path, &paint, FillRule::Winding, self.ts, mask);
            }
        }
        match e.kind {
            Kind::Image => self.image(pm, i, mask),
            Kind::Icon if !self.opts.hide_icons => self.icon(pm, i, mask),
            Kind::Text if !self.opts.hide_text => self.text(pm, i, mask),
            _ => {}
        }
        if !n.children.is_empty() {
            let own;
            let child_mask = if e.clip {
                own = self.mask_for(mask, r, e.radius);
                own.as_ref().or(mask)
            } else {
                mask
            };
            for &c in &n.children {
                self.paint(c, pm, child_mask);
            }
        }
        if let Some((sw, col)) = e.stroke {
            let inset = Rect::new(r.x + sw / 2.0, r.y + sw / 2.0, (r.w - sw).max(0.0), (r.h - sw).max(0.0));
            let radii = e.radius.map(|v| (v - sw / 2.0).max(0.0));
            if let Some(path) = rrect_path(inset, radii) {
                let stroke = Stroke { width: sw, ..Default::default() };
                pm.stroke_path(&path, &solid(col), &stroke, self.ts, mask);
            }
        }
    }

    fn shadow(&self, pm: &mut Pixmap, r: Rect, radii: [f32; 4], s: &crate::value::Shadow, mask: Option<&Mask>) {
        let sr = Rect::new(r.x + s.x - s.spread, r.y + s.y - s.spread, r.w + 2.0 * s.spread, r.h + 2.0 * s.spread);
        let radii = radii.map(|v| if v > 0.0 { v + s.spread } else { v });
        if s.blur <= 0.0 {
            if let Some(path) = rrect_path(sr, radii) {
                pm.fill_path(&path, &solid(s.color), FillRule::Winding, self.ts, mask);
            }
            return;
        }
        let sigma = s.blur / 2.0 * self.opts.scale;
        let margin = (sigma * 3.0).ceil() + 2.0;
        let sc = self.opts.scale;
        let x0 = (sr.x * sc - margin).floor();
        let y0 = (sr.y * sc - margin).floor();
        let w = (sr.w * sc + 2.0 * margin).ceil().max(1.0) as u32;
        let h = (sr.h * sc + 2.0 * margin).ceil().max(1.0) as u32;
        let Some(mut tmp) = Pixmap::new(w, h) else { return };
        if let Some(path) = rrect_path(sr, radii) {
            let ts = Transform::from_translate(-x0, -y0).pre_concat(self.ts);
            tmp.fill_path(&path, &solid(s.color), FillRule::Winding, ts, None);
        }
        blur(&mut tmp, sigma);
        pm.draw_pixmap(x0 as i32, y0 as i32, tmp.as_ref(), &PixmapPaint::default(), Transform::identity(), mask);
    }

    fn image(&self, pm: &mut Pixmap, i: usize, mask: Option<&Mask>) {
        let n = &self.scene.nodes[i];
        let r = n.rect;
        let Some(path) = rrect_path(r, n.el.radius) else { return };
        if let Some(src) = n.el.src.as_deref().filter(|s| s.starts_with("art:")) {
            let k = self.ts.sx.abs().max(0.01);
            let pw = ((r.w * k).ceil().max(1.0) as u32).min(4096);
            let ph = ((r.h * k).ceil().max(1.0) as u32).min(4096);
            if let Ok(art) = crate::art::render_src(src, pw, ph, k) {
                let pat_ts = Transform::from_row(r.w / pw as f32, 0.0, 0.0, r.h / ph as f32, r.x, r.y);
                let mut paint = Paint { anti_alias: true, ..Default::default() };
                paint.shader = Pattern::new(art.as_ref(), SpreadMode::Pad, FilterQuality::Bilinear, 1.0, pat_ts);
                pm.fill_path(&path, &paint, FillRule::Winding, self.ts, mask);
                return;
            }
        }
        match &n.image {
            Some(img) => {
                let (iw, ih) = (img.w as f32, img.h as f32);
                let (sx, sy) = match n.el.fit {
                    Fit::Fill => (r.w / iw, r.h / ih),
                    Fit::Cover => {
                        let s = (r.w / iw).max(r.h / ih);
                        (s, s)
                    }
                    Fit::Contain => {
                        let s = (r.w / iw).min(r.h / ih);
                        (s, s)
                    }
                };
                let dw = iw * sx;
                let dh = ih * sy;
                let dx = r.x + (r.w - dw) / 2.0;
                let dy = r.y + (r.h - dh) / 2.0;
                let pat_ts = Transform::from_row(sx, 0.0, 0.0, sy, dx, dy);
                let mut paint = Paint { anti_alias: true, ..Default::default() };
                paint.shader = Pattern::new(img.pixmap.as_ref(), SpreadMode::Pad, FilterQuality::Bicubic, 1.0, pat_ts);
                if n.el.fit == Fit::Contain {
                    let dr = Rect::new(dx, dy, dw, dh);
                    let clip = r.intersect(&dr).unwrap_or(dr);
                    if let Some(p2) = rrect_path(clip, n.el.radius) {
                        pm.fill_path(&p2, &paint, FillRule::Winding, self.ts, mask);
                    }
                } else {
                    pm.fill_path(&path, &paint, FillRule::Winding, self.ts, mask);
                }
            }
            None => {
                pm.fill_path(&path, &solid(Color::rgba8(0xE5, 0xE7, 0xEB, 255)), FillRule::Winding, self.ts, mask);
                let mut pb = PathBuilder::new();
                pb.move_to(r.x, r.y);
                pb.line_to(r.right(), r.bottom());
                pb.move_to(r.right(), r.y);
                pb.line_to(r.x, r.bottom());
                if let Some(p) = pb.finish() {
                    let stroke = Stroke { width: 1.0, ..Default::default() };
                    let own = self.mask_for(mask, r, n.el.radius);
                    pm.stroke_path(&p, &solid(Color::rgba8(0x9C, 0xA3, 0xAF, 255)), &stroke, self.ts, own.as_ref().or(mask));
                }
            }
        }
    }

    fn icon(&self, pm: &mut Pixmap, i: usize, mask: Option<&Mask>) {
        let n = &self.scene.nodes[i];
        let r = n.rect;
        let name = n.el.icon.clone().unwrap_or_default();
        let Some(icon) = crate::icons::resolve(&name) else {
            if let Some(path) = rrect_path(r, [2.0; 4]) {
                let stroke = Stroke { width: 1.5, dash: tiny_skia::StrokeDash::new(vec![3.0, 2.0], 0.0), ..Default::default() };
                pm.stroke_path(&path, &solid(n.el.color), &stroke, self.ts, mask);
            }
            return;
        };
        crate::icons::draw(pm, icon, r.x, r.y, r.w, r.h, n.el.color, n.el.icon_stroke, self.ts, mask);
    }

    fn text(&self, pm: &mut Pixmap, i: usize, mask: Option<&Mask>) {
        let n = &self.scene.nodes[i];
        let Some(tl) = &n.text else { return };
        draw_text_layout(pm, self.engine, tl, n.rect, n.el.text_align, n.el.color, n.el.underline, n.el.strike, self.ts, mask);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_text_layout(
    pm: &mut Pixmap,
    engine: &TextEngine,
    tl: &crate::text::TextLayout,
    r: Rect,
    align: crate::model::TextAlign,
    color: Color,
    underline: bool,
    strike: bool,
    ts: Transform,
    mask: Option<&Mask>,
) {
    let paint = solid(color);
    let k = tl.font_size / engine.upem;
    for (li, line) in tl.lines.iter().enumerate() {
        let x0 = line_x(r, line.width, align);
        let base = r.y + li as f32 * tl.line_height + tl.baseline;
        for g in &line.glyphs {
            if let Some(path) = engine.glyph_path(g.gid, tl.wght, tl.opsz) {
                let gts = ts.pre_concat(Transform::from_row(k, 0.0, 0.0, -k, x0 + g.x, base - g.dy));
                pm.fill_path(&path, &paint, FillRule::Winding, gts, mask);
            }
        }
        if (underline || strike) && line.width > 0.0 {
            let (upos, th) = engine.underline(tl.font_size);
            let mut lines = Vec::new();
            if underline {
                lines.push(base + upos);
            }
            if strike {
                lines.push(base - engine.x_height(tl.font_size) / 2.0);
            }
            for y in lines {
                if let Some(rr) = tiny_skia::Rect::from_xywh(x0, y - th / 2.0, line.width, th) {
                    pm.fill_rect(rr, &paint, ts, mask);
                }
            }
        }
    }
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
    let p = Painter { scene, engine, opts, ts: Transform::from_scale(opts.scale, opts.scale), pw, ph };
    p.paint(0, &mut pm, None);
    pm
}

pub fn draw_label(pm: &mut Pixmap, engine: &TextEngine, text: &str, x: f32, y: f32, bg: Color, scale: f32) -> Rect {
    let spec = crate::text::TextSpec { text: text.to_string(), size: 11.0, weight: 600.0, tracking: 0.0, line_height: 16.0, upper: false };
    let tl = engine.layout(&spec, None, None);
    let r = Rect::new(x, y, tl.width + 10.0, 16.0);
    let ts = Transform::from_scale(scale, scale);
    if let Some(path) = rrect_path(r, [3.0; 4]) {
        pm.fill_path(&path, &solid(bg), FillRule::Winding, ts, None);
    }
    draw_text_layout(pm, engine, &tl, Rect::new(x + 5.0, y, tl.width, 16.0), crate::model::TextAlign::Left, Color::WHITE, false, false, ts, None);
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
            stroke.dash = tiny_skia::StrokeDash::new(vec![4.0, 3.0], 0.0);
        }
        pm.stroke_path(&path, &solid(color), &stroke, ts, None);
    }
}

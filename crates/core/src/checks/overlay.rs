use super::*;
use crate::render::{draw_text_layout, rrect_path};
use crate::text::{TextLayout, TextSpec};
use crate::value::Color;
use tiny_skia::{FillRule, LineCap, Paint, PathBuilder, Pixmap, Stroke, StrokeDash, Transform};

const TAG_H: f32 = 16.0;

pub fn content_rects(s: &Scene) -> Vec<Rect> {
    (0..s.nodes.len())
        .filter(|&i| s.visible(i) && matches!(s.nodes[i].el.kind, Kind::Text | Kind::Icon) && has_content(s, i))
        .flat_map(|i| visible_band(s, i))
        .collect()
}

struct Pen<'a> {
    pm: &'a mut Pixmap,
    ts: Transform,
    engine: &'a TextEngine,
}

fn paint(c: Color) -> Paint<'static> {
    let mut p = Paint { anti_alias: true, ..Default::default() };
    p.set_color(tiny_skia::Color::from_rgba(c.r.clamp(0.0, 1.0), c.g.clamp(0.0, 1.0), c.b.clamp(0.0, 1.0), c.a.clamp(0.0, 1.0)).unwrap_or(tiny_skia::Color::BLACK));
    p
}

impl<'a> Pen<'a> {
    fn line(&mut self, a: (f32, f32), b: (f32, f32), c: Color, w: f32, dash: Option<(f32, f32)>) {
        let mut pb = PathBuilder::new();
        pb.move_to(a.0, a.1);
        pb.line_to(b.0, b.1);
        if let Some(path) = pb.finish() {
            let mut st = Stroke { width: w, line_cap: LineCap::Butt, ..Default::default() };
            if let Some((on, off)) = dash {
                st.dash = StrokeDash::new(vec![on, off], 0.0);
            }
            self.pm.stroke_path(&path, &paint(c), &st, self.ts, None);
        }
    }

    fn rrect(&mut self, r: Rect, radius: f32, fill: Option<Color>, stroke: Option<(Color, f32, Option<(f32, f32)>)>) {
        let Some(path) = rrect_path(r, [radius; 4]) else { return };
        if let Some(f) = fill {
            self.pm.fill_path(&path, &paint(f), FillRule::Winding, self.ts, None);
        }
        if let Some((c, w, dash)) = stroke {
            let mut st = Stroke { width: w, ..Default::default() };
            if let Some((on, off)) = dash {
                st.dash = StrokeDash::new(vec![on, off], 0.0);
            }
            self.pm.stroke_path(&path, &paint(c), &st, self.ts, None);
        }
    }

    fn layout(&self, text: &str, size: f32, weight: f32) -> TextLayout {
        let spec = TextSpec { text: text.to_string(), size, weight, tracking: 0.0, line_height: TAG_H, upper: false };
        self.engine.layout(&spec, None, None)
    }

    fn pill(&mut self, x: f32, y: f32, tl: &TextLayout, bg: Color, fg: Color, padx: f32) -> Rect {
        let r = Rect::new(x, y, tl.width + 2.0 * padx, TAG_H);
        self.rrect(r, 4.0, Some(bg), None);
        draw_text_layout(self.pm, self.engine, tl, Rect::new(x + padx, y, tl.width + 1.0, TAG_H), crate::model::TextAlign::Left, fg, false, false, self.ts, None);
        r
    }
}

fn overlap(a: &Rect, b: &Rect) -> f32 {
    a.intersect(b).map(|i| i.area()).unwrap_or(0.0)
}

fn nearest_on(r: Rect, p: (f32, f32)) -> (f32, f32) {
    (p.0.clamp(r.x, r.right()), p.1.clamp(r.y, r.bottom()))
}

fn measure_label_boxes(from: (f32, f32), to: (f32, f32), w: f32) -> Vec<Rect> {
    let vertical = (to.0 - from.0).abs() < (to.1 - from.1).abs();
    let len = ((to.0 - from.0).powi(2) + (to.1 - from.1).powi(2)).sqrt();
    let mid = ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
    let centre = Rect::new(mid.0 - w / 2.0, mid.1 - TAG_H / 2.0, w, TAG_H);
    let mut out = Vec::new();
    if vertical {
        if len >= TAG_H + 6.0 {
            out.push(centre);
        }
        out.push(Rect::new(mid.0 + 5.0, mid.1 - TAG_H / 2.0, w, TAG_H));
        out.push(Rect::new(mid.0 - w - 5.0, mid.1 - TAG_H / 2.0, w, TAG_H));
        out.push(Rect::new(mid.0 - w / 2.0, from.1.min(to.1) - TAG_H - 4.0, w, TAG_H));
        out.push(Rect::new(mid.0 - w / 2.0, from.1.max(to.1) + 4.0, w, TAG_H));
    } else {
        if len >= w + 6.0 {
            out.push(centre);
        }
        out.push(Rect::new(mid.0 - w / 2.0, mid.1 - TAG_H - 5.0, w, TAG_H));
        out.push(Rect::new(mid.0 - w / 2.0, mid.1 + 5.0, w, TAG_H));
        out.push(Rect::new(from.0.max(to.0) + 4.0, mid.1 - TAG_H / 2.0, w, TAG_H));
        out.push(Rect::new(from.0.min(to.0) - w - 4.0, mid.1 - TAG_H / 2.0, w, TAG_H));
    }
    out
}

pub fn draw_overlay(pm: &mut Pixmap, report: &Report, engine: &TextEngine, scale: f32, avoid: &[Rect]) {
    let red = Color::rgba8(0xE5, 0x48, 0x4D, 255);
    let red_tag = Color::rgba8(0xC8, 0x1E, 0x2F, 255);
    let amber = Color::rgba8(0xF0, 0x9A, 0x12, 255);
    let amber_tag = Color::rgba8(0xA8, 0x55, 0x08, 255);
    let ink = Color::rgba8(0x16, 0x1B, 0x26, 255);
    let slate = Color::rgba8(0x5B, 0x66, 0x7A, 255);
    let w = pm.width() as f32 / scale;
    let h = pm.height() as f32 / scale;
    let mut pen = Pen { pm, ts: Transform::from_scale(scale, scale), engine };
    let (e, wn) = (report.errors(), report.warnings());
    let summary = if e + wn == 0 {
        "0 defects found".to_string()
    } else {
        let mut parts = Vec::new();
        if e > 0 {
            parts.push(format!("{} error{}", e, if e == 1 { "" } else { "s" }));
        }
        if wn > 0 {
            parts.push(format!("{} warning{}", wn, if wn == 1 { "" } else { "s" }));
        }
        parts.join(" · ")
    };
    let summary_tl = pen.layout(&summary, 11.0, 600.0);
    let dot = if e + wn == 0 { 0.0 } else { 12.0 };
    let bw = summary_tl.width + 16.0 + dot;
    let chip = Rect::new(w - bw - 8.0, h - TAG_H - 14.0, bw, TAG_H + 4.0);
    let shown: Vec<&Defect> = report.defects.iter().filter(|d| d.rect.w > 0.0 || d.rect.h > 0.0).collect();
    let colours = |d: &Defect| if d.severity == Severity::Error { (red, red_tag) } else { (amber, amber_tag) };
    let screen_wide = |d: &Defect| d.rect.w >= w - 1.0 && d.rect.h >= h - 1.0;

    for d in shown.iter().rev() {
        let (line, _) = colours(d);
        for m in d.marks.iter().filter(|m| matches!(m, Mark::Ref(_))).take(6) {
            if let Mark::Ref(r) = m {
                pen.rrect(Rect::new(r.x - 1.0, r.y - 1.0, r.w + 2.0, r.h + 2.0), 3.0, None, Some((slate.with_alpha(0.5), 1.0, Some((2.0, 2.0)))));
            }
        }
        if screen_wide(d) {
            continue;
        }
        let r = Rect::new(d.rect.x - 1.5, d.rect.y - 1.5, d.rect.w.max(1.0) + 3.0, d.rect.h.max(1.0) + 3.0);
        let fill = if d.severity == Severity::Error && d.rect.area() < w * h * 0.2 { Some(line.with_alpha(0.07)) } else { None };
        pen.rrect(r, 3.0, fill, Some((line, 1.5, None)));
    }

    let mut placed: Vec<Rect> = vec![chip];
    for d in shown.iter() {
        let (line, tag) = colours(d);
        for m in &d.marks {
            match m {
                Mark::Guide { from, to } => pen.line(*from, *to, line.with_alpha(0.9), 1.0, Some((4.0, 3.0))),
                Mark::Measure { from, to, label } => {
                    let vertical = (to.0 - from.0).abs() < (to.1 - from.1).abs();
                    pen.line(*from, *to, tag, 1.0, None);
                    let t = 3.5;
                    for p in [from, to] {
                        if vertical {
                            pen.line((p.0 - t, p.1), (p.0 + t, p.1), tag, 1.0, None);
                        } else {
                            pen.line((p.0, p.1 - t), (p.0, p.1 + t), tag, 1.0, None);
                        }
                    }
                    let tl = pen.layout(label, 10.0, 600.0);
                    let mut best: Option<(f32, Rect)> = None;
                    for (k, b) in measure_label_boxes(*from, *to, tl.width + 8.0).into_iter().enumerate() {
                        let x = b.x.clamp(1.0, (w - b.w - 1.0).max(1.0));
                        let y = b.y.clamp(1.0, (h - TAG_H - 1.0).max(1.0));
                        let cand = Rect::new(x, y, b.w, b.h);
                        let mut score = k as f32 * 3.0;
                        for o in avoid {
                            score += overlap(o, &cand) * 8.0;
                        }
                        for p in &placed {
                            score += overlap(p, &cand) * 50.0;
                        }
                        if best.map(|b| score < b.0).unwrap_or(true) {
                            best = Some((score, cand));
                        }
                    }
                    if let Some((_, b)) = best {
                        let rr = pen.pill(b.x, b.y, &tl, tag, Color::WHITE, 4.0);
                        placed.push(rr);
                    }
                }
                Mark::Ref(_) => {}
            }
        }
    }

    let outlines: Vec<Rect> = shown.iter().filter(|d| !screen_wide(d)).map(|d| d.rect).collect();
    for d in shown.iter() {
        let (_, tag) = colours(d);
        let text = if d.tag.is_empty() { d.id.clone() } else { format!("{}  {}", d.id, d.tag) };
        let tl = pen.layout(&text, 10.5, 600.0);
        let lw = tl.width + 12.0;
        let r = if screen_wide(d) { Rect::new(8.0, 8.0, w - 16.0, h - 16.0) } else { d.rect };
        let g = 3.0;
        let cands = [
            (r.x - 1.5, r.y - TAG_H - g),
            (r.x - 1.5, r.bottom() + g),
            (r.right() - lw + 1.5, r.y - TAG_H - g),
            (r.right() - lw + 1.5, r.bottom() + g),
            (r.right() + g + 2.0, r.y),
            (r.x - lw - g - 2.0, r.y),
            (r.right() + g + 2.0, r.bottom() - TAG_H),
            (r.x - lw - g - 2.0, r.bottom() - TAG_H),
            (r.x + 3.0, r.y + 3.0),
        ];
        let mut best: Option<(f32, f32, f32)> = None;
        for (k, (cx, cy)) in cands.iter().enumerate() {
            let x = cx.clamp(2.0, (w - lw - 2.0).max(2.0));
            let y = cy.clamp(2.0, (h - TAG_H - 2.0).max(2.0));
            let cand = Rect::new(x, y, lw, TAG_H);
            let moved = (x - cx).abs() + (y - cy).abs();
            let mut score = k as f32 * 4.0 + moved * 2.0;
            for p in &placed {
                score += overlap(p, &cand) * 50.0 + if overlap(p, &cand) > 0.0 { 2000.0 } else { 0.0 };
            }
            for o in avoid {
                score += overlap(o, &cand) * 8.0;
            }
            for o in &outlines {
                score += overlap(o, &cand) * 0.5;
            }
            if best.map(|b| score < b.0).unwrap_or(true) {
                best = Some((score, x, y));
            }
        }
        let (_, mut x, mut y) = best.unwrap_or((0.0, r.x, r.y));
        for _ in 0..60 {
            let cand = Rect::new(x, y, lw, TAG_H);
            if placed.iter().any(|p| overlap(p, &cand) > 0.0) {
                y += TAG_H + 2.0;
                if y + TAG_H > h - 2.0 {
                    y = 2.0;
                    x = (x + 48.0).min(w - lw - 2.0).max(2.0);
                }
            } else {
                break;
            }
        }
        let cand = Rect::new(x, y, lw, TAG_H);
        if !screen_wide(d) {
            let c = (cand.x + cand.w / 2.0, cand.y + cand.h / 2.0);
            let anchor = nearest_on(r, c);
            let from = nearest_on(cand, anchor);
            let dist = ((from.0 - anchor.0).powi(2) + (from.1 - anchor.1).powi(2)).sqrt();
            if dist > g + 3.0 {
                pen.line(from, anchor, tag.with_alpha(0.8), 1.0, None);
            }
        }
        let rr = pen.pill(x, y, &tl, tag, Color::WHITE, 6.0);
        placed.push(rr);
    }

    pen.rrect(chip, 6.0, Some(ink.with_alpha(0.92)), None);
    if dot > 0.0 {
        let c = if e > 0 { red } else { amber };
        pen.rrect(Rect::new(chip.x + 8.0, chip.y + chip.h / 2.0 - 3.5, 7.0, 7.0), 3.5, Some(c), None);
    }
    draw_text_layout(pen.pm, engine, &summary_tl, Rect::new(chip.x + 8.0 + dot, chip.y + 2.0, summary_tl.width + 1.0, TAG_H), crate::model::TextAlign::Left, Color::WHITE, false, false, pen.ts, None);
}

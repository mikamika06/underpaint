use super::*;
use crate::render::{draw_label, outline_rect};
use crate::value::Color;
use tiny_skia::Pixmap;

pub fn content_rects(s: &Scene) -> Vec<Rect> {
    (0..s.nodes.len())
        .filter(|&i| s.visible(i) && matches!(s.nodes[i].el.kind, Kind::Text | Kind::Icon) && has_content(s, i))
        .flat_map(|i| visible_band(s, i))
        .collect()
}

pub fn draw_overlay(pm: &mut Pixmap, report: &Report, engine: &TextEngine, scale: f32, avoid: &[Rect]) {
    let red = Color::rgba8(0xE1, 0x1D, 0x48, 255);
    let amber = Color::rgba8(0xD9, 0x77, 0x06, 255);
    let green = Color::rgba8(0x05, 0x96, 0x69, 255);
    let w = pm.width() as f32 / scale;
    let h = pm.height() as f32 / scale;
    let mut placed: Vec<Rect> = Vec::new();
    for d in report.defects.iter().rev() {
        if d.rect.w <= 0.0 && d.rect.h <= 0.0 {
            continue;
        }
        let col = if d.severity == Severity::Error { red } else { amber };
        let tint = if d.rect.area() > w * h * 0.25 { 0.0 } else { 0.12 };
        outline_rect(pm, d.rect, col, tint, 2.0, scale, d.severity == Severity::Warning);
    }
    let all_rects: Vec<Rect> = report.defects.iter().map(|d| d.rect).collect();
    for d in report.defects.iter() {
        if d.rect.w <= 0.0 && d.rect.h <= 0.0 {
            continue;
        }
        let col = if d.severity == Severity::Error { red } else { amber };
        let label = format!("{} {}", d.id, d.tag);
        let spec = crate::text::TextSpec { text: label.clone(), size: 11.0, weight: 600.0, tracking: 0.0, line_height: 16.0, upper: false };
        let lw = engine.layout(&spec, None, None).width + 10.0;
        let r = d.rect;
        let cands = [
            (r.x, r.y - 18.0),
            (r.x, r.bottom() + 2.0),
            (r.right() - lw, r.y - 18.0),
            (r.right() - lw, r.bottom() + 2.0),
            (r.right() + 4.0, r.y),
            (r.x - lw - 4.0, r.y),
            (r.x + 2.0, r.y + 2.0),
        ];
        let mut best: Option<(f32, f32, f32)> = None;
        for (k, (cx, cy)) in cands.iter().enumerate() {
            let x = cx.max(2.0).min(w - lw - 2.0).max(0.0);
            let y = cy.max(2.0).min(h - 18.0).max(0.0);
            let cand = Rect::new(x, y, lw, 16.0);
            let mut score = k as f32 * 0.5;
            for p in &placed {
                if let Some(i) = p.intersect(&cand) {
                    score += 1000.0 + i.area() * 10.0;
                }
            }
            for o in &all_rects {
                if let Some(i) = o.intersect(&cand) {
                    score += i.area();
                }
            }
            for o in avoid {
                if let Some(i) = o.intersect(&cand) {
                    score += i.area() * 0.6;
                }
            }
            if best.map(|b| score < b.0).unwrap_or(true) {
                best = Some((score, x, y));
            }
        }
        let (_, mut x, mut y) = best.unwrap_or((0.0, r.x, r.y));
        for _ in 0..40 {
            let cand = Rect::new(x, y, lw, 16.0);
            if placed.iter().any(|p| p.intersect(&cand).is_some()) {
                y += 17.0;
                if y + 16.0 > h {
                    y = 2.0;
                    x = (x + 40.0).min(w - lw - 2.0).max(0.0);
                }
            } else {
                break;
            }
        }
        let rr = draw_label(pm, engine, &label, x, y, col, scale);
        placed.push(rr);
    }
    let summary = if report.errors() + report.warnings() == 0 {
        ("All checks pass".to_string(), green)
    } else {
        (
            format!("{} error{}, {} warning{}", report.errors(), if report.errors() == 1 { "" } else { "s" }, report.warnings(), if report.warnings() == 1 { "" } else { "s" }),
            if report.errors() > 0 { red } else { amber },
        )
    };
    let spec = crate::text::TextSpec { text: summary.0.clone(), size: 11.0, weight: 600.0, tracking: 0.0, line_height: 16.0, upper: false };
    let lw = engine.layout(&spec, None, None).width + 10.0;
    if report.errors() + report.warnings() == 0 {
        outline_rect(pm, Rect::new(1.0, 1.0, w - 2.0, h - 2.0), green, 0.0, 2.0, scale, false);
    }
    draw_label(pm, engine, &summary.0, w - lw - 6.0, h - 22.0, summary.1, scale);
}

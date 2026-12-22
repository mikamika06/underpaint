use super::*;
use crate::render::{render, RenderOpts};
use crate::value::Color;
use tiny_skia::Pixmap;

fn pixel(bg: &Pixmap, x: u32, y: u32) -> Color {
    match bg.pixel(x, y) {
        Some(p) => {
            let c = p.demultiply();
            Color::rgba8(c.red(), c.green(), c.blue(), c.alpha()).over(Color::WHITE)
        }
        None => Color::WHITE,
    }
}

fn suggest_color(fg: Color, bg: Color, needed: f32) -> Option<Color> {
    let toward = if bg.luminance() > 0.18 { Color::BLACK } else { Color::WHITE };
    for step in 1..=50 {
        let t = step as f32 / 50.0;
        let c = Color { r: fg.r + (toward.r - fg.r) * t, g: fg.g + (toward.g - fg.g) * t, b: fg.b + (toward.b - fg.b) * t, a: 1.0 };
        let q = Color::rgba8((c.r * 255.0).round() as u8, (c.g * 255.0).round() as u8, (c.b * 255.0).round() as u8, 255);
        if q.contrast(bg) >= needed + 0.05 {
            return Some(q);
        }
    }
    None
}

fn sample_contrast(bg: &Pixmap, rects: &[Rect], fg: Color, clip: Option<Rect>, skip: &[Rect]) -> Option<(f32, Color)> {
    let mut ratios: Vec<(f32, Color)> = Vec::new();
    let (w, h) = (bg.width() as f32, bg.height() as f32);
    for r in rects {
        let r = match clip {
            Some(c) => match r.intersect(&c) {
                Some(x) => x,
                None => continue,
            },
            None => *r,
        };
        let nx = ((r.w / 2.0).ceil() as usize).clamp(1, 120);
        let ny = ((r.h / 2.0).ceil() as usize).clamp(1, 24);
        for iy in 0..ny {
            for ix in 0..nx {
                let x = r.x + (ix as f32 + 0.5) * r.w / nx as f32;
                let y = r.y + (iy as f32 + 0.5) * r.h / ny as f32;
                if x < 0.0 || y < 0.0 || x >= w || y >= h {
                    continue;
                }
                if skip.iter().any(|k| x >= k.x && x < k.right() && y >= k.y && y < k.bottom()) {
                    continue;
                }
                let b = pixel(bg, x as u32, y as u32);
                let f = fg.over(b);
                ratios.push((f.contrast(b), b));
            }
        }
    }
    if ratios.is_empty() {
        return None;
    }
    ratios.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let idx = ((ratios.len() as f32) * 0.1).floor() as usize;
    Some(ratios[idx.min(ratios.len() - 1)])
}

fn covered_later(s: &Scene, i: usize, ink: Rect) -> bool {
    if ink.area() <= 0.0 {
        return false;
    }
    for j in (i + 1)..s.nodes.len() {
        if s.is_ancestor(i, j) || !s.visible(j) {
            continue;
        }
        let n = &s.nodes[j];
        let opaque = paint_used(&n.el.fill) || (n.el.kind == Kind::Image && n.image.is_some());
        if !opaque {
            continue;
        }
        let r = match n.clip {
            Some(cl) => match n.rect.intersect(&cl) {
                Some(x) => x,
                None => continue,
            },
            None => n.rect,
        };
        if let Some(x) = r.intersect(&ink) {
            if x.area() >= ink.area() * 0.9 {
                return true;
            }
        }
    }
    false
}

pub(crate) fn check_contrast(c: &mut Ctx, bg: &Pixmap) -> usize {
    let s = c.s;
    let mut checked = 0;
    for i in 0..s.nodes.len() {
        let n = &s.nodes[i];
        if !s.visible(i) || !matches!(n.el.kind, Kind::Text | Kind::Icon) {
            continue;
        }
        if n.el.kind == Kind::Text && n.el.text.as_deref().map(|t| t.trim().is_empty()).unwrap_or(true) {
            continue;
        }
        let fg = n.el.color.with_alpha(n.opacity);
        if covered_later(s, i, if n.el.kind == Kind::Text { ink(s, i) } else { n.rect }) {
            continue;
        }
        let rects = if n.el.kind == Kind::Text { text_band(s, i) } else { vec![n.rect] };
        let mut clip = match n.clip {
            Some(cl) => cl.intersect(&Rect::new(0.0, 0.0, s.w, s.h)),
            None => Some(Rect::new(0.0, 0.0, s.w, s.h)),
        };
        if let (Some(p), Some(cl)) = (n.parent, clip) {
            clip = cl.intersect(&s.nodes[p].rect);
        }
        let skip: Vec<Rect> = c
            .out
            .iter()
            .filter(|d| d.check == "overlap")
            .flat_map(|d| [Some(d.path.as_str()), d.other.as_deref()])
            .flatten()
            .filter_map(|p| s.find(p))
            .filter(|&o| o > i && !s.is_ancestor(i, o) && !s.is_ancestor(o, i))
            .map(|o| s.nodes[o].rect)
            .collect();
        let Some((ratio, bgc)) = sample_contrast(bg, &rects, fg, clip, &skip) else { continue };
        if n.el.kind == Kind::Text {
            checked += 1;
        }
        let large = n.el.font_size >= 24.0 || (n.el.font_size >= 18.66 && n.el.weight >= 700.0);
        let (needed, sev, what) = if n.el.kind == Kind::Icon {
            (3.0, Severity::Warning, "icon")
        } else if large {
            (3.0, Severity::Error, "large text")
        } else {
            (4.5, Severity::Error, "text")
        };
        if ratio + 0.005 < needed {
            let shown = (ratio * 10.0).floor() / 10.0;
            let msg = format!(
                "{} has contrast {:.1}:1 where {}:1 is needed ({} {} on {})",
                describe(s, i),
                shown,
                if needed == 4.5 { "4.5".to_string() } else { "3".to_string() },
                what,
                n.el.color.hex(),
                bgc.hex()
            );
            let fix = match suggest_color(n.el.color.with_alpha(1.0), bgc, needed) {
                Some(sc) => format!("color={} gives {:.1}:1", sc.hex(), sc.contrast(bgc)),
                None => "change the text or background colour".into(),
            };
            let r = if n.el.kind == Kind::Text { ink(s, i) } else { n.rect };
            if let Some(d) = c.push(i, "contrast", sev, r, msg, fix, None) {
                d.ratio = Some(ratio);
                d.needed = Some(needed);
                d.tag = format!("contrast {:.1}:1 < {}:1", shown, if needed == 4.5 { "4.5" } else { "3" });
            }
        }
    }
    checked
}

pub fn background_pixmap(scene: &Scene, engine: &TextEngine) -> Pixmap {
    render(scene, engine, RenderOpts { scale: 1.0, hide_text: true, hide_icons: true })
}

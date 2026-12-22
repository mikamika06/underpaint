use crate::checks::Report;
use crate::layout::{Rect, Scene};
use crate::value::fmt_px;
use serde_json::{json, Value};
use std::collections::HashMap;
use tiny_skia::{Pixmap, PixmapPaint, Transform};

#[derive(Debug, Clone)]
pub struct Change {
    pub path: String,
    pub kind: &'static str,
    pub detail: String,
    pub before: Option<Rect>,
    pub after: Option<Rect>,
}

#[derive(Debug, Clone)]
pub struct DiffResult {
    pub changes: Vec<Change>,
    pub fixed: Vec<String>,
    pub introduced: Vec<String>,
    pub changed_pixels: usize,
    pub total_pixels: usize,
    pub bbox: Option<Rect>,
}

fn style_sig(n: &crate::layout::SNode) -> String {
    let e = &n.el;
    format!(
        "{:?}|{}|{:?}|{}|{}|{:?}|{:?}|{}|{:?}|{}",
        e.fill,
        e.color.hex(),
        e.stroke.map(|(w, c)| (w, c.hex())),
        e.font_size,
        e.weight,
        e.radius,
        e.shadows.len(),
        e.opacity,
        e.icon,
        e.visible
    )
}

pub fn diff_scenes(a: &Scene, b: &Scene, ra: &Report, rb: &Report) -> DiffResult {
    let mut changes = Vec::new();
    let ma: HashMap<&str, usize> = a.nodes.iter().enumerate().map(|(i, n)| (n.path.as_str(), i)).collect();
    let mb: HashMap<&str, usize> = b.nodes.iter().enumerate().map(|(i, n)| (n.path.as_str(), i)).collect();
    for (i, n) in a.nodes.iter().enumerate() {
        let _ = i;
        match mb.get(n.path.as_str()) {
            None => changes.push(Change { path: n.path.clone(), kind: "removed", detail: format!("{} removed", n.label()), before: Some(n.rect), after: None }),
            Some(&j) => {
                let m = &b.nodes[j];
                let (r0, r1) = (n.rect, m.rect);
                let moved = (r0.x - r1.x).abs() > 0.5 || (r0.y - r1.y).abs() > 0.5;
                let resized = (r0.w - r1.w).abs() > 0.5 || (r0.h - r1.h).abs() > 0.5;
                if moved || resized {
                    let mut parts = Vec::new();
                    if moved {
                        parts.push(format!("moved by ({}, {})", fmt_px(r1.x - r0.x), fmt_px(r1.y - r0.y)));
                    }
                    if resized {
                        parts.push(format!("{}x{} -> {}x{}", fmt_px(r0.w), fmt_px(r0.h), fmt_px(r1.w), fmt_px(r1.h)));
                    }
                    changes.push(Change {
                        path: n.path.clone(),
                        kind: if resized { "resized" } else { "moved" },
                        detail: parts.join(", "),
                        before: Some(r0),
                        after: Some(r1),
                    });
                }
                if n.el.text != m.el.text {
                    changes.push(Change {
                        path: n.path.clone(),
                        kind: "text",
                        detail: format!("{:?} -> {:?}", n.el.text.clone().unwrap_or_default(), m.el.text.clone().unwrap_or_default()),
                        before: Some(r0),
                        after: Some(r1),
                    });
                }
                if style_sig(n) != style_sig(m) {
                    changes.push(Change { path: n.path.clone(), kind: "style", detail: "fill, colour, stroke, type or radius changed".into(), before: Some(r0), after: Some(r1) });
                }
            }
        }
    }
    for n in &b.nodes {
        if !ma.contains_key(n.path.as_str()) {
            changes.push(Change { path: n.path.clone(), kind: "added", detail: format!("{} added", n.label()), before: None, after: Some(n.rect) });
        }
    }
    let key = |d: &crate::checks::Defect| format!("{} {}", d.check, d.path);
    let ka: Vec<String> = ra.defects.iter().map(key).collect();
    let kb: Vec<String> = rb.defects.iter().map(key).collect();
    let fixed = ra.defects.iter().filter(|d| !kb.contains(&key(d))).map(|d| format!("{} {}: {}", d.id, d.check, d.message)).collect();
    let introduced = rb.defects.iter().filter(|d| !ka.contains(&key(d))).map(|d| format!("{} {}: {}", d.id, d.check, d.message)).collect();
    DiffResult { changes, fixed, introduced, changed_pixels: 0, total_pixels: 0, bbox: None }
}

pub fn pixel_diff(pa: &Pixmap, pb: &Pixmap, res: &mut DiffResult, scale: f32) -> Pixmap {
    let w = pa.width().max(pb.width());
    let h = pa.height().max(pb.height());
    let gap = (16.0 * scale) as u32;
    let mut out = Pixmap::new(w * 3 + gap * 2, h).unwrap();
    out.fill(tiny_skia::Color::from_rgba8(0xD4, 0xD4, 0xD8, 255));
    out.draw_pixmap(0, 0, pa.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    out.draw_pixmap((w + gap) as i32, 0, pb.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    let mut d = Pixmap::new(w, h).unwrap();
    let mut changed = 0usize;
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0u32, 0u32);
    {
        let dd = d.data_mut();
        for y in 0..h {
            for x in 0..w {
                let a = pa.pixel(x, y).map(|p| [p.red(), p.green(), p.blue(), p.alpha()]).unwrap_or([0, 0, 0, 0]);
                let b = pb.pixel(x, y).map(|p| [p.red(), p.green(), p.blue(), p.alpha()]).unwrap_or([0, 0, 0, 0]);
                let delta = (0..4).map(|k| (a[k] as i32 - b[k] as i32).abs()).max().unwrap_or(0);
                let o = ((y * w + x) * 4) as usize;
                if delta > 24 {
                    changed += 1;
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x);
                    y1 = y1.max(y);
                    dd[o..o + 4].copy_from_slice(&[0xE1, 0x1D, 0x48, 255]);
                } else {
                    let g = ((b[0] as u32 + b[1] as u32 + b[2] as u32) / 3) as u8;
                    let g = 200u8.saturating_add(g / 5);
                    dd[o..o + 4].copy_from_slice(&[g, g, g, 255]);
                }
            }
        }
    }
    out.draw_pixmap((2 * (w + gap)) as i32, 0, d.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    res.changed_pixels = changed;
    res.total_pixels = (w * h) as usize;
    if changed > 0 {
        res.bbox = Some(Rect::new(x0 as f32 / scale, y0 as f32 / scale, (x1 - x0 + 1) as f32 / scale, (y1 - y0 + 1) as f32 / scale));
    }
    out
}

impl DiffResult {
    pub fn to_json(&self) -> Value {
        let rect = |r: &Option<Rect>| r.map(|r| json!([r.x, r.y, r.w, r.h]));
        json!({
            "changes": self.changes.iter().map(|c| json!({"path": c.path, "kind": c.kind, "detail": c.detail, "before": rect(&c.before), "after": rect(&c.after)})).collect::<Vec<_>>(),
            "defects_fixed": self.fixed,
            "defects_new": self.introduced,
            "changed_pixels": self.changed_pixels,
            "changed_percent": if self.total_pixels > 0 { (self.changed_pixels as f64 * 10000.0 / self.total_pixels as f64).round() / 100.0 } else { 0.0 },
            "changed_bbox": rect(&self.bbox),
        })
    }

    pub fn to_text(&self) -> String {
        let mut o = String::new();
        let pct = if self.total_pixels > 0 { self.changed_pixels as f64 * 100.0 / self.total_pixels as f64 } else { 0.0 };
        o.push_str(&format!("{} node change{}, {:.2}% of pixels changed\n", self.changes.len(), if self.changes.len() == 1 { "" } else { "s" }, pct));
        for c in &self.changes {
            o.push_str(&format!("  {:<8} {}  {}\n", c.kind, c.path, c.detail));
        }
        if !self.fixed.is_empty() {
            o.push_str(&format!("fixed ({}):\n", self.fixed.len()));
            for f in &self.fixed {
                o.push_str(&format!("  - {}\n", f));
            }
        }
        if !self.introduced.is_empty() {
            o.push_str(&format!("new ({}):\n", self.introduced.len()));
            for f in &self.introduced {
                o.push_str(&format!("  + {}\n", f));
            }
        }
        o
    }
}

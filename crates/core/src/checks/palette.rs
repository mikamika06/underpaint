use super::*;
use crate::value::{Color, Paint};
use std::collections::HashMap;

fn lab(c: Color) -> (f32, f32, f32) {
    fn lin(v: f32) -> f32 {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    }
    let (r, g, b) = (lin(c.r), lin(c.g), lin(c.b));
    let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883;
    let f = |t: f32| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    (116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz))
}

pub(crate) fn delta_e(a: Color, b: Color) -> f32 {
    let (l1, a1, b1) = lab(a);
    let (l2, a2, b2) = lab(b);
    let c1 = (a1 * a1 + b1 * b1).sqrt();
    let c2 = (a2 * a2 + b2 * b2).sqrt();
    let cm = (c1 + c2) / 2.0;
    let g = 0.5 * (1.0 - (cm.powi(7) / (cm.powi(7) + 25f32.powi(7))).sqrt());
    let (a1p, a2p) = (a1 * (1.0 + g), a2 * (1.0 + g));
    let (c1p, c2p) = ((a1p * a1p + b1 * b1).sqrt(), (a2p * a2p + b2 * b2).sqrt());
    let hue = |bb: f32, aa: f32| {
        let h = bb.atan2(aa).to_degrees();
        if h < 0.0 {
            h + 360.0
        } else {
            h
        }
    };
    let (h1p, h2p) = (hue(b1, a1p), hue(b2, a2p));
    let dl = l2 - l1;
    let dc = c2p - c1p;
    let mut dh = h2p - h1p;
    if c1p * c2p == 0.0 {
        dh = 0.0;
    } else if dh > 180.0 {
        dh -= 360.0;
    } else if dh < -180.0 {
        dh += 360.0;
    }
    let dhh = 2.0 * (c1p * c2p).sqrt() * (dh.to_radians() / 2.0).sin();
    let lm = (l1 + l2) / 2.0;
    let cmp = (c1p + c2p) / 2.0;
    let mut hm = h1p + h2p;
    if c1p * c2p != 0.0 {
        if (h1p - h2p).abs() > 180.0 {
            hm = if hm < 360.0 { (hm + 360.0) / 2.0 } else { (hm - 360.0) / 2.0 };
        } else {
            hm /= 2.0;
        }
    }
    let t = 1.0 - 0.17 * (hm - 30.0).to_radians().cos() + 0.24 * (2.0 * hm).to_radians().cos() + 0.32 * (3.0 * hm + 6.0).to_radians().cos() - 0.20 * (4.0 * hm - 63.0).to_radians().cos();
    let dtheta = 30.0 * (-((hm - 275.0) / 25.0).powi(2)).exp();
    let rc = 2.0 * (cmp.powi(7) / (cmp.powi(7) + 25f32.powi(7))).sqrt();
    let sl = 1.0 + 0.015 * (lm - 50.0).powi(2) / (20.0 + (lm - 50.0).powi(2)).sqrt();
    let sc = 1.0 + 0.045 * cmp;
    let sh = 1.0 + 0.015 * cmp * t;
    let rt = -(2.0 * dtheta).to_radians().sin() * rc;
    ((dl / sl).powi(2) + (dc / sc).powi(2) + (dhh / sh).powi(2) + rt * (dc / sc) * (dhh / sh)).sqrt()
}

fn chroma(c: Color) -> f32 {
    let (_, a, b) = lab(c);
    (a * a + b * b).sqrt()
}

struct Use {
    node: usize,
    prop: &'static str,
    color: Color,
}

fn uses(s: &Scene) -> Vec<Use> {
    let mut out = Vec::new();
    for i in 0..s.nodes.len() {
        if !s.visible(i) {
            continue;
        }
        let e = &s.nodes[i].el;
        if !matches!(e.src_kind.as_str(), "divider" | "line" | "hr") {
            if let Some(Paint::Solid(c)) = &e.fill {
                if c.a >= 0.99 {
                    out.push(Use { node: i, prop: "fill", color: *c });
                }
            }
        }
        if let Some((_, c)) = e.stroke {
            if c.a >= 0.99 {
                out.push(Use { node: i, prop: "stroke", color: c });
            }
        }
        if e.color_set && e.color.a >= 0.99 {
            out.push(Use { node: i, prop: "color", color: e.color });
        }
    }
    out
}

pub(crate) fn check_palette(c: &mut Ctx) {
    let s = c.s;
    let all = uses(s);
    let mut lines: HashMap<String, HashSet<usize>> = HashMap::new();
    for u in &all {
        lines.entry(u.color.hex()).or_default().insert(s.nodes[u.node].el.line);
    }
    let tokens: Vec<(String, Color)> = c.cx.colors.iter().filter(|(_, col)| col.a >= 0.99).cloned().collect();
    let token_hex: HashSet<String> = tokens.iter().map(|t| t.1.hex()).collect();
    let frequent: Vec<(String, Color, usize)> = {
        let mut v: Vec<(String, Color, usize)> = Vec::new();
        for u in &all {
            let h = u.color.hex();
            let n = lines.get(&h).map(|x| x.len()).unwrap_or(0);
            if n >= 3 && !v.iter().any(|x| x.0 == h) {
                v.push((h, u.color, n));
            }
        }
        v
    };
    let mut done: HashSet<String> = HashSet::new();
    for u in &all {
        let h = u.color.hex();
        if token_hex.contains(&h) || lines.get(&h).map(|x| x.len()).unwrap_or(0) != 1 || done.contains(&h) {
            continue;
        }
        let chromatic = chroma(u.color) >= 10.0;
        let found = if !tokens.is_empty() {
            let limit = if chromatic { 5.0 } else { 1.5 };
            tokens
                .iter()
                .map(|(n, col)| (format!("${}", n), *col, delta_e(u.color, *col)))
                .filter(|x| x.2 > 0.05 && x.2 <= limit && (chroma(x.1) >= 10.0) == chromatic)
                .min_by(|a, b| a.2.partial_cmp(&b.2).unwrap())
                .map(|x| (x.0.clone(), x.1, x.2, true))
        } else {
            let limit = if chromatic { 3.0 } else { 1.5 };
            frequent
                .iter()
                .map(|(n, col, _)| (n.clone(), *col, delta_e(u.color, *col)))
                .filter(|x| x.2 > 0.05 && x.2 <= limit && (chroma(x.1) >= 10.0) == chromatic)
                .min_by(|a, b| a.2.partial_cmp(&b.2).unwrap())
                .map(|x| (x.0.clone(), x.1, x.2, false))
        };
        let Some((name, col, de, is_token)) = found else { continue };
        done.insert(h.clone());
        let i = u.node;
        let msg = if is_token {
            format!("{} {} on {} is a one-off colour {:.1} ΔE from token {} {}; it reads as a slip, not a new colour", u.prop, h, describe(s, i), de, name, col.hex())
        } else {
            let n = frequent.iter().find(|x| x.0 == name).map(|x| x.2).unwrap_or(0);
            format!("{} {} on {} is used once and is {:.1} ΔE from {}, which the screen uses {} times", u.prop, h, describe(s, i), de, name, n)
        };
        let fix = format!("set {}={} on {}", u.prop, name, leaf_name(&s.nodes[i].path));
        let r = if s.nodes[i].el.kind == Kind::Text { content_box(s, i).unwrap_or(s.nodes[i].rect) } else { s.nodes[i].rect };
        if let Some(d) = c.push(i, "palette", Severity::Warning, r, msg, fix, None) {
            d.ratio = Some(de);
            d.tag = format!("{} ≈ {}", h, name);
        }
    }
}

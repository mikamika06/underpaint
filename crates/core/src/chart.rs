use crate::paint::StrokeAlign;
use crate::shapes::{ellipse_path, rrect, ShapePath, ShapeStroke};
use crate::layout::Rect;
use crate::value::{parse_bool, parse_color, parse_num, Color, Paint};
use tiny_skia::{LineCap, LineJoin, PathBuilder};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartKind {
    Line,
    Area,
    Bar,
    Donut,
    Spark,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    pub kind: ChartKind,
    pub data: Vec<f32>,
    pub min: Option<f32>,
    pub max: Option<f32>,
    pub color: Color,
    pub colors: Vec<Color>,
    pub fill: Option<Paint>,
    pub sw: f32,
    pub smooth: bool,
    pub radius: f32,
    pub barwidth: f32,
    pub highlight: Option<usize>,
    pub thickness: Option<f32>,
    pub gap: f32,
    pub dots: bool,
    pub grid: u32,
    pub gridcolor: Color,
}

pub const DEFAULT_COLOR: Color = Color { r: 0x5B as f32 / 255.0, g: 0x5B as f32 / 255.0, b: 0xD6 as f32 / 255.0, a: 1.0 };

pub const KEYS: &[&str] = &["kind", "type", "data", "values", "min", "max", "colors", "smooth", "barwidth", "highlight", "thickness", "dots", "gridcolor"];

pub fn parse(props: &[(String, String)], fills: &[Paint]) -> Result<Chart, String> {
    let get = |k: &str| props.iter().rev().find(|(a, _)| a == k).map(|(_, v)| v.as_str());
    let kind = match get("kind").or(get("type")).unwrap_or("line").to_ascii_lowercase().as_str() {
        "line" => ChartKind::Line,
        "area" => ChartKind::Area,
        "bar" | "bars" | "column" => ChartKind::Bar,
        "donut" | "pie" | "ring" => ChartKind::Donut,
        "spark" | "sparkline" => ChartKind::Spark,
        other => return Err(format!("chart kind must be line, area, bar, donut or spark, found `{}`", other)),
    };
    let raw = get("data").or(get("values")).ok_or("a chart needs data=\"12,18,14,22\"")?;
    let data: Vec<f32> = raw.split(|c: char| c == ',' || c.is_whitespace()).filter(|s| !s.is_empty()).map(parse_num).collect::<Result<_, _>>()?;
    if data.is_empty() {
        return Err("chart data is empty".into());
    }
    let color = get("color").map(parse_color).transpose()?.unwrap_or(DEFAULT_COLOR);
    let colors = match get("colors") {
        Some(v) => v.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()).map(parse_color).collect::<Result<Vec<_>, _>>()?,
        None => Vec::new(),
    };
    let num = |k: &str| get(k).map(parse_num).transpose();
    let sw = num("sw")?.unwrap_or(if kind == ChartKind::Spark { 1.5 } else { 2.0 }).max(0.0);
    let grid = num("grid")?.unwrap_or(0.0).max(0.0).round() as u32;
    Ok(Chart {
        kind,
        data,
        min: num("min")?,
        max: num("max")?,
        color,
        colors,
        fill: fills.first().cloned(),
        sw,
        smooth: get("smooth").map(parse_bool).transpose()?.unwrap_or(true),
        radius: num("radius")?.unwrap_or(4.0).max(0.0),
        barwidth: num("barwidth")?.unwrap_or(0.6).clamp(0.05, 1.0),
        highlight: num("highlight")?.filter(|v| *v >= 0.0).map(|v| v.round() as usize),
        thickness: num("thickness")?,
        gap: num("gap")?.unwrap_or(2.0).max(0.0),
        dots: get("dots").map(parse_bool).transpose()?.unwrap_or(false),
        grid: grid.min(24),
        gridcolor: get("gridcolor").map(parse_color).transpose()?.unwrap_or(Color::rgba8(0x71, 0x71, 0x7A, 56)),
    })
}

fn solid(c: Color) -> Paint {
    Paint::Solid(c)
}

fn stroke(c: Color, w: f32, cap: LineCap) -> ShapeStroke {
    ShapeStroke { color: c, width: w, align: StrokeAlign::Center, dash: Vec::new(), cap, join: LineJoin::Round }
}

fn range(c: &Chart) -> (f32, f32) {
    let dmin = c.data.iter().copied().fold(f32::INFINITY, f32::min);
    let dmax = c.data.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let (mut lo, mut hi) = if c.kind == ChartKind::Bar { (dmin.min(0.0), dmax.max(0.0)) } else { (dmin, dmax) };
    if let Some(m) = c.min {
        lo = m;
    }
    if let Some(m) = c.max {
        hi = m;
    }
    if (hi - lo).abs() < 1e-9 {
        lo -= 1.0;
        hi += 1.0;
    }
    (lo, hi)
}

fn monotone(pts: &[(f32, f32)]) -> Vec<f32> {
    let n = pts.len();
    let mut t = vec![0.0f32; n];
    if n < 2 {
        return t;
    }
    let slope = |i: usize| (pts[i + 1].1 - pts[i].1) / (pts[i + 1].0 - pts[i].0).max(1e-6);
    for i in 1..n - 1 {
        let h0 = pts[i].0 - pts[i - 1].0;
        let h1 = pts[i + 1].0 - pts[i].0;
        let s0 = slope(i - 1);
        let s1 = slope(i);
        let p = (s0 * h1 + s1 * h0) / (h0 + h1).max(1e-6);
        let v = (s0.signum() + s1.signum()) * s0.abs().min(s1.abs()).min(0.5 * p.abs());
        t[i] = if v.is_finite() { v } else { 0.0 };
    }
    let end = |h: f32, s: f32, t1: f32| if h > 0.0 { (3.0 * s - t1) / 2.0 } else { t1 };
    t[0] = end(pts[1].0 - pts[0].0, slope(0), t[1]);
    t[n - 1] = end(pts[n - 1].0 - pts[n - 2].0, slope(n - 2), t[n - 2]);
    if n == 2 {
        t[0] = slope(0);
        t[1] = slope(0);
    }
    t
}

fn trace(pb: &mut PathBuilder, pts: &[(f32, f32)], smooth: bool, start: bool) {
    if pts.is_empty() {
        return;
    }
    if start {
        pb.move_to(pts[0].0, pts[0].1);
    } else {
        pb.line_to(pts[0].0, pts[0].1);
    }
    if smooth && pts.len() > 2 {
        let t = monotone(pts);
        for i in 0..pts.len() - 1 {
            let (x0, y0) = pts[i];
            let (x1, y1) = pts[i + 1];
            let dx = (x1 - x0) / 3.0;
            pb.cubic_to(x0 + dx, y0 + dx * t[i], x1 - dx, y1 - dx * t[i + 1], x1, y1);
        }
    } else {
        for &(x, y) in &pts[1..] {
            pb.line_to(x, y);
        }
    }
}

fn grid_paths(c: &Chart, w: f32, top: f32, bottom: f32, out: &mut Vec<ShapePath>) {
    if c.grid == 0 || w <= 0.0 {
        return;
    }
    let mut pb = PathBuilder::new();
    for i in 0..c.grid {
        let f = if c.grid == 1 { 1.0 } else { i as f32 / (c.grid - 1) as f32 };
        let y = ((top + (bottom - top) * f).floor() + 0.5).min(bottom.floor() - 0.5).max(0.5);
        pb.move_to(0.0, y);
        pb.line_to(w, y);
    }
    if let Some(p) = pb.finish() {
        out.push(ShapePath { path: p, fills: Vec::new(), stroke: Some(stroke(c.gridcolor, 1.0, LineCap::Butt)), opacity: 1.0, closed: false });
    }
}

fn dot(x: f32, y: f32, r: f32, fill: Color) -> Option<ShapePath> {
    Some(ShapePath { path: ellipse_path(x - r, y - r, 2.0 * r, 2.0 * r)?, fills: vec![solid(fill)], stroke: None, opacity: 1.0, closed: true })
}

fn line_like(c: &Chart, w: f32, h: f32) -> Vec<ShapePath> {
    let mut out = Vec::new();
    let spark = c.kind == ChartKind::Spark;
    let dot_r = (c.sw * 1.5 + 1.0).max(3.0);
    let marks = c.dots || c.highlight.is_some();
    let halo = if c.highlight.is_some() { dot_r * 2.2 } else { 0.0 };
    let pad_y = c.sw / 2.0 + if marks { dot_r.max(halo) } else { 0.0 } + if spark { 0.0 } else { 1.0 };
    let pad_x = if marks { dot_r.max(halo) } else { 0.0 };
    let (lo, hi) = range(c);
    let top = pad_y;
    let bottom = (h - pad_y).max(top);
    grid_paths(c, w, top, bottom, &mut out);
    let n = c.data.len();
    let x0 = pad_x;
    let x1 = (w - pad_x).max(x0);
    let pts: Vec<(f32, f32)> = c
        .data
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = if n == 1 { (x0 + x1) / 2.0 } else { x0 + (x1 - x0) * i as f32 / (n - 1) as f32 };
            let t = ((v - lo) / (hi - lo)).clamp(-0.5, 1.5);
            (x, bottom - (bottom - top) * t)
        })
        .collect();
    if c.kind == ChartKind::Area || (c.fill.is_some() && c.kind == ChartKind::Line) {
        let fill = c.fill.clone().unwrap_or_else(|| Paint::Linear { angle: 180.0, stops: vec![(0.0, c.color.with_alpha(0.22)), (1.0, c.color.with_alpha(0.0))] });
        let mut pb = PathBuilder::new();
        pb.move_to(pts[0].0, h);
        trace(&mut pb, &pts, c.smooth, false);
        pb.line_to(pts[n - 1].0, h);
        pb.close();
        if let Some(p) = pb.finish() {
            out.push(ShapePath { path: p, fills: vec![fill], stroke: None, opacity: 1.0, closed: true });
        }
    }
    if n >= 2 && c.sw > 0.0 {
        let mut pb = PathBuilder::new();
        trace(&mut pb, &pts, c.smooth, true);
        if let Some(p) = pb.finish() {
            out.push(ShapePath { path: p, fills: Vec::new(), stroke: Some(stroke(c.color, c.sw, LineCap::Round)), opacity: 1.0, closed: false });
        }
    }
    if c.dots {
        for (i, &(x, y)) in pts.iter().enumerate() {
            if Some(i) == c.highlight {
                continue;
            }
            out.extend(dot(x, y, (c.sw + 1.0).max(2.5), c.color));
        }
    }
    if let Some(hi_i) = c.highlight {
        if let Some(&(x, y)) = pts.get(hi_i) {
            out.extend(dot(x, y, halo, c.color.with_alpha(0.18)));
            out.extend(dot(x, y, dot_r, c.color));
        }
    }
    out
}

fn bars(c: &Chart, w: f32, h: f32) -> Vec<ShapePath> {
    let mut out = Vec::new();
    let (lo, hi) = range(c);
    grid_paths(c, w, 0.0, h, &mut out);
    let n = c.data.len().max(1);
    let slot = w / n as f32;
    let bw = (slot * c.barwidth).max(1.0);
    let y_of = |v: f32| h - h * ((v - lo) / (hi - lo));
    let base = y_of(0.0f32.clamp(lo, hi));
    for (i, v) in c.data.iter().enumerate() {
        let x = i as f32 * slot + (slot - bw) / 2.0;
        let y = y_of(*v);
        let (top, bot) = if y <= base { (y, base) } else { (base, y) };
        let bh = bot - top;
        if bh <= 0.0 {
            continue;
        }
        let r = c.radius.min(bw / 2.0).min(bh);
        let radii = if *v >= 0.0 { [(r, r), (r, r), (0.0, 0.0), (0.0, 0.0)] } else { [(0.0, 0.0), (0.0, 0.0), (r, r), (r, r)] };
        let base_col = if c.colors.is_empty() { c.color } else { c.colors[i % c.colors.len()] };
        let col = match c.highlight {
            Some(hl) if hl != i => base_col.with_alpha(0.35),
            _ => base_col,
        };
        if let Some(p) = rrect(Rect::new(x, top, bw, bh), &radii) {
            out.push(ShapePath { path: p, fills: vec![solid(col)], stroke: None, opacity: 1.0, closed: true });
        }
    }
    out
}

fn arc_to(pb: &mut PathBuilder, cx: f32, cy: f32, r: f32, a0: f32, a1: f32) {
    let total = a1 - a0;
    let n = (total.abs() / std::f32::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let step = total / n as f32;
    for i in 0..n {
        let s = a0 + step * i as f32;
        let e = s + step;
        let k = 4.0 / 3.0 * ((e - s) / 4.0).tan();
        let (sx, sy) = (cx + r * s.cos(), cy + r * s.sin());
        let (ex, ey) = (cx + r * e.cos(), cy + r * e.sin());
        pb.cubic_to(sx - k * r * s.sin(), sy + k * r * s.cos(), ex + k * r * e.sin(), ey - k * r * e.cos(), ex, ey);
    }
}

fn donut(c: &Chart, w: f32, h: f32) -> Vec<ShapePath> {
    let mut out = Vec::new();
    let rr = w.min(h) / 2.0;
    if rr <= 0.0 {
        return out;
    }
    let (cx, cy) = (w / 2.0, h / 2.0);
    let th = c.thickness.unwrap_or((rr * 0.24).max(4.0)).clamp(1.0, rr);
    let ri = rr - th;
    let sum: f32 = c.data.iter().map(|v| v.max(0.0)).sum();
    let ring_path = |a0: f32, a1: f32| {
        let mut pb = PathBuilder::new();
        pb.move_to(cx + rr * a0.cos(), cy + rr * a0.sin());
        arc_to(&mut pb, cx, cy, rr, a0, a1);
        if ri > 0.0 {
            pb.line_to(cx + ri * a1.cos(), cy + ri * a1.sin());
            arc_to(&mut pb, cx, cy, ri, a1, a0);
        } else {
            pb.line_to(cx, cy);
        }
        pb.close();
        pb.finish()
    };
    let tau = std::f32::consts::TAU;
    if sum <= 0.0 {
        if let Some(p) = ring_path(-tau / 4.0, tau * 0.75 - 1e-4) {
            out.push(ShapePath { path: p, fills: vec![solid(c.gridcolor)], stroke: None, opacity: 1.0, closed: true });
        }
        return out;
    }
    let segs: Vec<f32> = c.data.iter().map(|v| v.max(0.0)).collect();
    let count = segs.iter().filter(|v| **v > 0.0).count();
    let gap = if count > 1 { c.gap.to_radians() } else { 0.0 };
    let ramp = [1.0, 0.72, 0.5, 0.32, 0.2, 0.12];
    let mut a = -tau / 4.0;
    for (i, v) in segs.iter().enumerate() {
        let span = tau * v / sum;
        if span <= 0.0 {
            continue;
        }
        let a0 = a + gap / 2.0;
        let a1 = a + span - gap / 2.0;
        a += span;
        if a1 <= a0 {
            continue;
        }
        let base = if c.colors.is_empty() { c.color.with_alpha(ramp[i % ramp.len()]) } else { c.colors[i % c.colors.len()] };
        let col = match c.highlight {
            Some(hl) if hl != i => base.with_alpha(0.35),
            _ => base,
        };
        let a1 = if count == 1 { a0 + tau - 1e-4 } else { a1 };
        if let Some(p) = ring_path(a0, a1) {
            out.push(ShapePath { path: p, fills: vec![solid(col)], stroke: None, opacity: 1.0, closed: true });
        }
    }
    out
}

pub fn paths(c: &Chart, w: f32, h: f32) -> Vec<ShapePath> {
    if w <= 0.0 || h <= 0.0 {
        return Vec::new();
    }
    match c.kind {
        ChartKind::Line | ChartKind::Area | ChartKind::Spark => line_like(c, w, h),
        ChartKind::Bar => bars(c, w, h),
        ChartKind::Donut => donut(c, w, h),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn props(v: &[(&str, &str)]) -> Vec<(String, String)> {
        v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    #[test]
    fn charts_make_paths() {
        let c = parse(&props(&[("kind", "area"), ("data", "12,18,14,22,19,28,24,31")]), &[]).unwrap();
        let p = paths(&c, 300.0, 120.0);
        assert_eq!(p.len(), 2);
        let b = p[1].path.bounds();
        assert!(b.top() >= 0.0 && b.bottom() <= 120.0, "{:?}", b);
        let bars_c = parse(&props(&[("kind", "bar"), ("data", "4,7,5,9,6,3,8"), ("highlight", "3")]), &[]).unwrap();
        assert_eq!(paths(&bars_c, 280.0, 96.0).len(), 7);
        let d = parse(&props(&[("kind", "donut"), ("data", "42,28,18,12")]), &[]).unwrap();
        assert_eq!(paths(&d, 160.0, 160.0).len(), 4);
        assert!(parse(&props(&[("kind", "pie3d"), ("data", "1")]), &[]).is_err());
        assert!(parse(&props(&[("kind", "line")]), &[]).is_err());
    }

    #[test]
    fn monotone_does_not_overshoot() {
        let pts = vec![(0.0, 10.0), (10.0, 0.0), (20.0, 0.0), (30.0, 10.0)];
        let t = monotone(&pts);
        assert_eq!(t[1], 0.0);
        assert_eq!(t[2], 0.0);
    }
}

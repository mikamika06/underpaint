use crate::layout::Rect;
use crate::model::El;
use crate::paint::StrokeAlign;
use crate::value::{parse_num, Color, Paint};
use tiny_skia::{LineCap, LineJoin, Path, PathBuilder, Transform};

pub type Radii = [(f32, f32); 4];

const K: f32 = 0.552_284_8;

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Ellipse,
    Line,
    Polygon { sides: u32 },
    Star { points: u32, inner: f32 },
    Path { d: String, view: Option<(f32, f32)> },
}

impl Shape {
    pub fn closed(&self) -> bool {
        !matches!(self, Shape::Line)
    }
    pub fn name(&self) -> &'static str {
        match self {
            Shape::Ellipse => "ellipse",
            Shape::Line => "line",
            Shape::Polygon { .. } => "polygon",
            Shape::Star { .. } => "star",
            Shape::Path { .. } => "path",
        }
    }
}

pub fn shape_kind(kind: &str) -> bool {
    matches!(kind, "ellipse" | "circle" | "oval" | "line" | "polygon" | "star" | "path" | "vector")
}

pub fn parse_shape(kind: &str, props: &[(String, String)]) -> Result<Shape, String> {
    let get = |k: &str| props.iter().rev().find(|(a, _)| a == k).map(|(_, v)| v.as_str());
    Ok(match kind {
        "ellipse" | "circle" | "oval" => Shape::Ellipse,
        "line" => Shape::Line,
        "polygon" => {
            let sides = get("sides").map(parse_num).transpose()?.unwrap_or(3.0).round().max(3.0) as u32;
            Shape::Polygon { sides: sides.min(64) }
        }
        "star" => {
            let points = get("points").map(parse_num).transpose()?.unwrap_or(5.0).round().max(3.0) as u32;
            let inner = get("inner").map(parse_num).transpose()?.unwrap_or(0.382).clamp(0.01, 1.0);
            Shape::Star { points: points.min(64), inner }
        }
        _ => {
            let d = get("d").ok_or("a path needs d=\"M0 0 L24 12 L0 24 Z\"")?.to_string();
            if build_svg_path(&d).is_none() {
                return Err(format!("cannot read the path data `{}`", d));
            }
            let vw = get("vw").map(parse_num).transpose()?;
            let vh = get("vh").map(parse_num).transpose()?;
            let view = match (vw, vh) {
                (Some(w), Some(h)) => Some((w, h)),
                (Some(w), None) => Some((w, w)),
                (None, Some(h)) => Some((h, h)),
                _ => None,
            };
            Shape::Path { d, view }
        }
    })
}

pub fn build_svg_path(d: &str) -> Option<Path> {
    use svgtypes::SimplePathSegment as S;
    let mut pb = PathBuilder::new();
    let mut any = false;
    for seg in svgtypes::SimplifyingPathParser::from(d) {
        let seg = seg.ok()?;
        any = true;
        match seg {
            S::MoveTo { x, y } => pb.move_to(x as f32, y as f32),
            S::LineTo { x, y } => pb.line_to(x as f32, y as f32),
            S::CurveTo { x1, y1, x2, y2, x, y } => pb.cubic_to(x1 as f32, y1 as f32, x2 as f32, y2 as f32, x as f32, y as f32),
            S::Quadratic { x1, y1, x, y } => pb.quad_to(x1 as f32, y1 as f32, x as f32, y as f32),
            S::ClosePath => pb.close(),
        }
    }
    if !any {
        return None;
    }
    pb.finish()
}

pub fn path_natural_size(shape: &Shape) -> Option<(f32, f32)> {
    match shape {
        Shape::Path { view: Some(v), .. } => Some(*v),
        Shape::Path { d, .. } => {
            let p = build_svg_path(d)?;
            let b = p.bounds();
            Some((b.right().max(b.width()), b.bottom().max(b.height())))
        }
        _ => None,
    }
}

fn fit_points(pts: &[(f32, f32)], w: f32, h: f32) -> Vec<(f32, f32)> {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    for &(x, y) in pts {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    let sw = if x1 > x0 { w / (x1 - x0) } else { 1.0 };
    let sh = if y1 > y0 { h / (y1 - y0) } else { 1.0 };
    pts.iter().map(|&(x, y)| ((x - x0) * sw, (y - y0) * sh)).collect()
}

fn poly_path(pts: &[(f32, f32)]) -> Option<Path> {
    let mut pb = PathBuilder::new();
    for (i, &(x, y)) in pts.iter().enumerate() {
        if i == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    pb.close();
    pb.finish()
}

pub fn ellipse_path(x: f32, y: f32, w: f32, h: f32) -> Option<Path> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let (rx, ry) = (w / 2.0, h / 2.0);
    let (cx, cy) = (x + rx, y + ry);
    let mut pb = PathBuilder::new();
    pb.move_to(cx + rx, cy);
    pb.cubic_to(cx + rx, cy + ry * K, cx + rx * K, cy + ry, cx, cy + ry);
    pb.cubic_to(cx - rx * K, cy + ry, cx - rx, cy + ry * K, cx - rx, cy);
    pb.cubic_to(cx - rx, cy - ry * K, cx - rx * K, cy - ry, cx, cy - ry);
    pb.cubic_to(cx + rx * K, cy - ry, cx + rx, cy - ry * K, cx + rx, cy);
    pb.close();
    pb.finish()
}

pub fn local_path(shape: &Shape, w: f32, h: f32) -> Option<Path> {
    match shape {
        Shape::Ellipse => ellipse_path(0.0, 0.0, w, h),
        Shape::Line => {
            let mut pb = PathBuilder::new();
            pb.move_to(0.0, 0.0);
            pb.line_to(w.max(0.0), h.max(0.0));
            pb.finish()
        }
        Shape::Polygon { sides } => {
            let n = *sides as usize;
            let pts: Vec<(f32, f32)> = (0..n)
                .map(|i| {
                    let a = (-90.0 + 360.0 * i as f32 / n as f32).to_radians();
                    (a.cos(), a.sin())
                })
                .collect();
            poly_path(&fit_points(&pts, w, h))
        }
        Shape::Star { points, inner } => {
            let n = *points as usize * 2;
            let pts: Vec<(f32, f32)> = (0..n)
                .map(|i| {
                    let a = (-90.0 + 360.0 * i as f32 / n as f32).to_radians();
                    let r = if i % 2 == 0 { 1.0 } else { *inner };
                    (a.cos() * r, a.sin() * r)
                })
                .collect();
            let outer: Vec<(f32, f32)> = pts.iter().step_by(2).copied().collect();
            let (mut x0, mut y0, mut x1, mut y1) = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
            for &(x, y) in &outer {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
            let sx = w / (x1 - x0).max(1e-6);
            let sy = h / (y1 - y0).max(1e-6);
            let mapped: Vec<(f32, f32)> = pts.iter().map(|&(x, y)| ((x - x0) * sx, (y - y0) * sy)).collect();
            poly_path(&mapped)
        }
        Shape::Path { d, view } => {
            let p = build_svg_path(d)?;
            let ts = match view {
                Some((vw, vh)) => Transform::from_scale(w / vw.max(1e-6), h / vh.max(1e-6)),
                None => {
                    let b = p.bounds();
                    let sx = if b.width() > 0.0 { w / b.width() } else { 1.0 };
                    let sy = if b.height() > 0.0 { h / b.height() } else { 1.0 };
                    Transform::from_row(sx, 0.0, 0.0, sy, -b.left() * sx, -b.top() * sy)
                }
            };
            p.transform(ts)
        }
    }
}

pub fn css_radii(r: Rect, radii: [f32; 4]) -> Radii {
    let mut rr: Radii = radii.map(|v| (v.max(0.0), v.max(0.0)));
    let mut f = 1.0f32;
    let pairs = [(r.w, rr[0].0 + rr[1].0), (r.h, rr[1].1 + rr[2].1), (r.w, rr[2].0 + rr[3].0), (r.h, rr[3].1 + rr[0].1)];
    for (len, sum) in pairs {
        if sum > 0.0 && len >= 0.0 {
            f = f.min(len / sum);
        }
    }
    if f < 1.0 {
        for c in rr.iter_mut() {
            c.0 *= f;
            c.1 *= f;
        }
    }
    rr
}

pub fn rrect(r: Rect, rr: &Radii) -> Option<Path> {
    if r.w <= 0.0 || r.h <= 0.0 || !r.w.is_finite() || !r.h.is_finite() {
        return None;
    }
    let mut pb = PathBuilder::new();
    let (x, y, w, h) = (r.x, r.y, r.w, r.h);
    if rr.iter().all(|c| c.0 <= 0.0 || c.1 <= 0.0) {
        pb.push_rect(tiny_skia::Rect::from_xywh(x, y, w, h)?);
        return pb.finish();
    }
    let z = |c: (f32, f32)| if c.0 <= 0.0 || c.1 <= 0.0 { (0.0, 0.0) } else { c };
    let [tl, tr, br, bl] = [z(rr[0]), z(rr[1]), z(rr[2]), z(rr[3])];
    pb.move_to(x + tl.0, y);
    pb.line_to(x + w - tr.0, y);
    if tr.0 > 0.0 {
        pb.cubic_to(x + w - tr.0 + tr.0 * K, y, x + w, y + tr.1 - tr.1 * K, x + w, y + tr.1);
    }
    pb.line_to(x + w, y + h - br.1);
    if br.0 > 0.0 {
        pb.cubic_to(x + w, y + h - br.1 + br.1 * K, x + w - br.0 + br.0 * K, y + h, x + w - br.0, y + h);
    }
    pb.line_to(x + bl.0, y + h);
    if bl.0 > 0.0 {
        pb.cubic_to(x + bl.0 - bl.0 * K, y + h, x, y + h - bl.1 + bl.1 * K, x, y + h - bl.1);
    }
    pb.line_to(x, y + tl.1);
    if tl.0 > 0.0 {
        pb.cubic_to(x, y + tl.1 - tl.1 * K, x + tl.0 - tl.0 * K, y, x + tl.0, y);
    }
    pb.close();
    pb.finish()
}

pub fn rrect_path(r: Rect, radii: [f32; 4]) -> Option<Path> {
    rrect(r, &css_radii(r, radii))
}

pub fn spread_radius(r: f32, spread: f32) -> f32 {
    if r <= 0.0 {
        return 0.0;
    }
    if spread >= 0.0 {
        if r >= spread || spread == 0.0 {
            r + spread
        } else {
            let ratio = r / spread;
            r + spread * (1.0 + (ratio - 1.0).powi(3))
        }
    } else {
        (r + spread).max(0.0)
    }
}

pub fn outset(r: Rect, rr: &Radii, d: [f32; 4], follow: bool) -> (Rect, Radii) {
    let nr = Rect::new(r.x - d[3], r.y - d[0], r.w + d[1] + d[3], r.h + d[0] + d[2]);
    let adj = |c: (f32, f32), dx: f32, dy: f32| -> (f32, f32) {
        if c.0 <= 0.0 || c.1 <= 0.0 {
            return (0.0, 0.0);
        }
        if follow {
            ((c.0 + dx).max(0.0), (c.1 + dy).max(0.0))
        } else {
            (spread_radius(c.0, dx), spread_radius(c.1, dy))
        }
    };
    let out = [adj(rr[0], d[3], d[0]), adj(rr[1], d[1], d[0]), adj(rr[2], d[1], d[2]), adj(rr[3], d[3], d[2])];
    (nr, out)
}

pub fn push_path(pb: &mut PathBuilder, p: &Path) {
    use tiny_skia::PathSegment as P;
    for s in p.segments() {
        match s {
            P::MoveTo(a) => pb.move_to(a.x, a.y),
            P::LineTo(a) => pb.line_to(a.x, a.y),
            P::QuadTo(a, b) => pb.quad_to(a.x, a.y, b.x, b.y),
            P::CubicTo(a, b, c) => pb.cubic_to(a.x, a.y, b.x, b.y, c.x, c.y),
            P::Close => pb.close(),
        }
    }
}

pub fn ring(outer: Option<Path>, inner: Option<Path>) -> Option<Path> {
    let mut pb = PathBuilder::new();
    push_path(&mut pb, outer.as_ref()?);
    if let Some(i) = &inner {
        push_path(&mut pb, i);
    }
    pb.finish()
}

pub fn border_ring(r: Rect, radii: [f32; 4], align: StrokeAlign, width: f32, sides: [bool; 4]) -> Option<Path> {
    let rr = css_radii(r, radii);
    let wv = sides.map(|s| if s { width } else { 0.0 });
    let (outer_d, inner_d) = match align {
        StrokeAlign::Inside => ([0.0; 4], wv),
        StrokeAlign::Center => (wv.map(|v| v / 2.0), wv.map(|v| v / 2.0)),
        StrokeAlign::Outside => (wv, [0.0; 4]),
    };
    let (or, orr) = outset(r, &rr, outer_d, true);
    let (ir, irr) = outset(r, &rr, inner_d.map(|v| -v), true);
    let inner = if ir.w > 0.0 && ir.h > 0.0 { rrect(ir, &irr) } else { None };
    ring(rrect(or, &orr), inner)
}

pub fn stroke_center_path(r: Rect, radii: [f32; 4], align: StrokeAlign, width: f32) -> Option<Path> {
    let rr = css_radii(r, radii);
    let d = match align {
        StrokeAlign::Inside => -width / 2.0,
        StrokeAlign::Center => 0.0,
        StrokeAlign::Outside => width / 2.0,
    };
    let (nr, nrr) = outset(r, &rr, [d; 4], true);
    if nr.w <= 0.0 || nr.h <= 0.0 {
        return None;
    }
    rrect(nr, &nrr)
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShapeStroke {
    pub color: Color,
    pub width: f32,
    pub align: StrokeAlign,
    pub dash: Vec<f32>,
    pub cap: LineCap,
    pub join: LineJoin,
}

#[derive(Clone, Debug)]
pub struct ShapePath {
    pub path: Path,
    pub fills: Vec<Paint>,
    pub stroke: Option<ShapeStroke>,
    pub opacity: f32,
    pub closed: bool,
}

pub fn cap_name(c: LineCap) -> &'static str {
    match c {
        LineCap::Butt => "butt",
        LineCap::Round => "round",
        LineCap::Square => "square",
    }
}

pub fn join_name(j: LineJoin) -> &'static str {
    match j {
        LineJoin::Round => "round",
        LineJoin::Bevel => "bevel",
        _ => "miter",
    }
}

pub fn parse_cap(v: &str) -> Result<LineCap, String> {
    Ok(match v.trim().to_ascii_lowercase().as_str() {
        "butt" | "none" | "flat" => LineCap::Butt,
        "round" => LineCap::Round,
        "square" => LineCap::Square,
        _ => return Err("cap must be butt, round or square".into()),
    })
}

pub fn parse_join(v: &str) -> Result<LineJoin, String> {
    Ok(match v.trim().to_ascii_lowercase().as_str() {
        "miter" => LineJoin::Miter,
        "round" => LineJoin::Round,
        "bevel" => LineJoin::Bevel,
        _ => return Err("join must be miter, round or bevel".into()),
    })
}

impl ShapePath {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "d": crate::svg::path_d(&self.path),
            "fill": self.fills.first().map(crate::paint::paint_json),
            "fills": self.fills.iter().map(crate::paint::paint_json).collect::<Vec<_>>(),
            "stroke": self.stroke.as_ref().map(|s| serde_json::json!({
                "paint": {"t": "solid", "c": crate::paint::hex8(s.color)},
                "w": s.width, "align": s.align.as_str(), "dash": s.dash,
            })),
            "sw": self.stroke.as_ref().map(|s| s.width).unwrap_or(0.0),
            "cap": self.stroke.as_ref().map(|s| cap_name(s.cap)).unwrap_or("butt"),
            "join": self.stroke.as_ref().map(|s| join_name(s.join)).unwrap_or("miter"),
            "opacity": self.opacity,
        })
    }
}

pub fn node_paths(e: &El, w: f32, h: f32) -> Vec<ShapePath> {
    if let Some(c) = &e.chart {
        return crate::chart::paths(c, w, h);
    }
    if let Some(s) = &e.shape {
        let Some(path) = local_path(s, w, h) else { return Vec::new() };
        let fills = if s.closed() { e.paint_list() } else { Vec::new() };
        let stroke = e.stroke.map(|(sw, col)| ShapeStroke {
            color: col,
            width: sw,
            align: if s.closed() && !matches!(s, Shape::Path { .. }) || e.stroke_align_set { e.stroke_align } else { StrokeAlign::Center },
            dash: e.dash.clone(),
            cap: e.cap,
            join: e.join,
        });
        return vec![ShapePath { path, fills, stroke, opacity: 1.0, closed: s.closed() }];
    }
    if e.kind == crate::model::Kind::Icon {
        let name = e.icon.clone().unwrap_or_default();
        if let Some(icon) = crate::icons::resolve(&name) {
            let v = icon.view;
            let k = (w / v).min(h / v);
            let t = Transform::from_row(k, 0.0, 0.0, k, (w - v * k) / 2.0, (h - v * k) / 2.0);
            let mut out = Vec::new();
            for part in &icon.parts {
                let Some(p) = part.path.clone().transform(t) else { continue };
                if icon.outline {
                    out.push(ShapePath {
                        path: p,
                        fills: if part.fill { vec![Paint::Solid(e.color)] } else { Vec::new() },
                        stroke: part.stroke.then(|| ShapeStroke { color: e.color, width: e.icon_stroke * k, align: StrokeAlign::Center, dash: Vec::new(), cap: LineCap::Round, join: LineJoin::Round }),
                        opacity: 1.0,
                        closed: part.fill,
                    });
                } else {
                    out.push(ShapePath { path: p, fills: vec![Paint::Solid(e.color)], stroke: None, opacity: part.opacity, closed: true });
                }
            }
            return out;
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn css_radius_scaling() {
        let rr = css_radii(Rect::new(0.0, 0.0, 100.0, 40.0), [9999.0; 4]);
        assert!((rr[0].0 - 20.0).abs() < 1e-3 && (rr[0].1 - 20.0).abs() < 1e-3);
        let rr = css_radii(Rect::new(0.0, 0.0, 100.0, 40.0), [30.0, 30.0, 0.0, 0.0]);
        assert_eq!(rr[0], (30.0, 30.0));
        assert!((spread_radius(4.0, 8.0) - 11.0).abs() < 1e-3);
        assert_eq!(spread_radius(0.0, 8.0), 0.0);
        assert_eq!(spread_radius(12.0, 4.0), 16.0);
    }

    #[test]
    fn shapes_fill_their_box() {
        for s in [Shape::Ellipse, Shape::Polygon { sides: 3 }, Shape::Polygon { sides: 6 }, Shape::Star { points: 5, inner: 0.4 }] {
            let p = local_path(&s, 80.0, 60.0).unwrap();
            let b = p.bounds();
            assert!(b.left().abs() < 0.01 && b.top().abs() < 0.01, "{:?} {:?}", s, b);
            assert!((b.right() - 80.0).abs() < 0.01 && (b.bottom() - 60.0).abs() < 0.01, "{:?} {:?}", s, b);
        }
        let p = local_path(&Shape::Path { d: "M0 0 L24 12 L0 24 Z".into(), view: Some((24.0, 24.0)) }, 48.0, 48.0).unwrap();
        assert!((p.bounds().right() - 48.0).abs() < 0.01);
        let arc = build_svg_path("M10 10 a 5 5 0 1 0 10 0").unwrap();
        assert!(arc.bounds().height() > 4.0);
    }

    #[test]
    fn border_ring_sides() {
        let p = border_ring(Rect::new(0.0, 0.0, 100.0, 50.0), [8.0; 4], StrokeAlign::Inside, 2.0, [false, false, true, false]).unwrap();
        assert!(p.bounds().width() > 99.0);
    }
}

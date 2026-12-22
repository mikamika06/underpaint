use crate::image::ImageData;
use crate::layout::Rect;
use crate::model::Fit;
use crate::value::{parse_color, split_args, Color, Paint};
use tiny_skia::{FilterQuality, GradientStop, LinearGradient, Pattern, Point, RadialGradient, Shader, SpreadMode, Transform};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum StrokeAlign {
    #[default]
    Inside,
    Center,
    Outside,
}

impl StrokeAlign {
    pub fn parse(v: &str) -> Option<StrokeAlign> {
        Some(match v.trim().to_ascii_lowercase().as_str() {
            "inside" | "inner" => StrokeAlign::Inside,
            "center" | "centre" | "middle" => StrokeAlign::Center,
            "outside" | "outer" => StrokeAlign::Outside,
            _ => return None,
        })
    }
    pub fn as_str(self) -> &'static str {
        match self {
            StrokeAlign::Inside => "inside",
            StrokeAlign::Center => "center",
            StrokeAlign::Outside => "outside",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Blend {
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    SoftLight,
    HardLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
}

const BLENDS: &[(&str, Blend)] = &[
    ("normal", Blend::Normal),
    ("multiply", Blend::Multiply),
    ("screen", Blend::Screen),
    ("overlay", Blend::Overlay),
    ("darken", Blend::Darken),
    ("lighten", Blend::Lighten),
    ("color-dodge", Blend::ColorDodge),
    ("color-burn", Blend::ColorBurn),
    ("soft-light", Blend::SoftLight),
    ("hard-light", Blend::HardLight),
    ("difference", Blend::Difference),
    ("exclusion", Blend::Exclusion),
    ("hue", Blend::Hue),
    ("saturation", Blend::Saturation),
    ("color", Blend::Color),
    ("luminosity", Blend::Luminosity),
];

impl Blend {
    pub fn parse(v: &str) -> Result<Blend, String> {
        let t = v.trim().to_ascii_lowercase().replace('_', "-");
        let t = match t.as_str() {
            "colordodge" => "color-dodge".to_string(),
            "colorburn" => "color-burn".to_string(),
            "softlight" => "soft-light".to_string(),
            "hardlight" => "hard-light".to_string(),
            "pass-through" | "passthrough" => "normal".to_string(),
            _ => t,
        };
        BLENDS.iter().find(|(n, _)| *n == t).map(|(_, b)| *b).ok_or_else(|| format!("blend must be one of {}", BLENDS.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")))
    }
    pub fn css(self) -> &'static str {
        BLENDS.iter().find(|(_, b)| *b == self).map(|(n, _)| *n).unwrap_or("normal")
    }
    pub fn skia(self) -> tiny_skia::BlendMode {
        use tiny_skia::BlendMode as B;
        match self {
            Blend::Normal => B::SourceOver,
            Blend::Multiply => B::Multiply,
            Blend::Screen => B::Screen,
            Blend::Overlay => B::Overlay,
            Blend::Darken => B::Darken,
            Blend::Lighten => B::Lighten,
            Blend::ColorDodge => B::ColorDodge,
            Blend::ColorBurn => B::ColorBurn,
            Blend::SoftLight => B::SoftLight,
            Blend::HardLight => B::HardLight,
            Blend::Difference => B::Difference,
            Blend::Exclusion => B::Exclusion,
            Blend::Hue => B::Hue,
            Blend::Saturation => B::Saturation,
            Blend::Color => B::Color,
            Blend::Luminosity => B::Luminosity,
        }
    }
}

pub fn parse_sides(v: &str) -> Result<[bool; 4], String> {
    let mut s = [false; 4];
    for p in v.split(',').map(|x| x.trim().to_ascii_lowercase()) {
        match p.as_str() {
            "top" | "t" => s[0] = true,
            "right" | "r" => s[1] = true,
            "bottom" | "b" => s[2] = true,
            "left" | "l" => s[3] = true,
            "x" | "horizontal" => {
                s[1] = true;
                s[3] = true;
            }
            "y" | "vertical" => {
                s[0] = true;
                s[2] = true;
            }
            "all" => s = [true; 4],
            "" => {}
            other => return Err(format!("sides takes top, right, bottom, left (comma separated), found `{}`", other)),
        }
    }
    Ok(s)
}

pub fn split_top(s: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut cur = String::new();
    let mut quote = false;
    for c in s.chars() {
        match c {
            '"' => {
                quote = !quote;
                cur.push(c)
            }
            '(' if !quote => {
                depth += 1;
                cur.push(c)
            }
            ')' if !quote => {
                depth -= 1;
                cur.push(c)
            }
            c if c == sep && depth == 0 && !quote => {
                out.push(cur.trim().to_string());
                cur.clear();
            }
            _ => cur.push(c),
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

pub fn parse_fills(s: &str) -> Result<Vec<Paint>, String> {
    let mut out = Vec::new();
    for part in split_top(s, ';') {
        out.push(parse_one(&part)?);
    }
    Ok(out)
}

fn inner_of<'a>(t: &'a str, names: &[&str]) -> Option<&'a str> {
    let low = t.to_ascii_lowercase();
    for n in names {
        if low.starts_with(n) && low[n.len()..].trim_start().starts_with('(') {
            let open = t.find('(')?;
            let close = t.rfind(')')?;
            if close > open {
                return Some(&t[open + 1..close]);
            }
        }
    }
    None
}

fn parse_pos(p: &str) -> Option<f32> {
    let p = p.trim();
    if let Some(v) = p.strip_suffix('%') {
        return v.trim().parse::<f32>().ok().map(|v| v / 100.0);
    }
    p.parse::<f32>().ok().map(|v| if v.abs() <= 1.0 && p.contains('.') { v } else { v / 100.0 })
}

fn parse_stops(args: &[String]) -> Result<Vec<(f32, Color)>, String> {
    let mut raw: Vec<(Option<f32>, Color)> = Vec::new();
    for a in args {
        let a = a.trim();
        if a.is_empty() {
            continue;
        }
        let mut parts = a.split_whitespace();
        let c = parse_color(parts.next().unwrap_or(""))?;
        let rest: Vec<&str> = parts.collect();
        match rest.len() {
            0 => raw.push((None, c)),
            1 => raw.push((Some(parse_pos(rest[0]).ok_or_else(|| format!("bad stop position `{}`", rest[0]))?), c)),
            _ => {
                for r in rest {
                    raw.push((Some(parse_pos(r).ok_or_else(|| format!("bad stop position `{}`", r))?), c));
                }
            }
        }
    }
    if raw.len() < 2 {
        return Err("a gradient needs at least two colours".into());
    }
    let n = raw.len();
    if raw[0].0.is_none() {
        raw[0].0 = Some(0.0);
    }
    if raw[n - 1].0.is_none() {
        raw[n - 1].0 = Some(1.0);
    }
    let mut maxp = f32::NEG_INFINITY;
    for r in raw.iter_mut() {
        if let Some(p) = r.0 {
            let q = p.max(maxp);
            r.0 = Some(q);
            maxp = q;
        }
    }
    let mut i = 0;
    while i < n {
        if raw[i].0.is_some() {
            i += 1;
            continue;
        }
        let a = i - 1;
        let mut b = i;
        while raw[b].0.is_none() {
            b += 1;
        }
        let pa = raw[a].0.unwrap_or(0.0);
        let pb = raw[b].0.unwrap_or(1.0);
        for k in a + 1..b {
            raw[k].0 = Some(pa + (pb - pa) * (k - a) as f32 / (b - a) as f32);
        }
        i = b;
    }
    Ok(raw.into_iter().map(|(p, c)| (p.unwrap_or(0.0), c)).collect())
}

fn side_angle(s: &str) -> Option<f32> {
    let t = s.trim().to_ascii_lowercase();
    let rest = t.strip_prefix("to ")?;
    let mut v = (0.0f32, 0.0f32);
    for w in rest.split_whitespace() {
        match w {
            "top" => v.1 = -1.0,
            "bottom" => v.1 = 1.0,
            "left" => v.0 = -1.0,
            "right" => v.0 = 1.0,
            _ => return None,
        }
    }
    if v == (0.0, 0.0) {
        return None;
    }
    let a = v.0.atan2(-v.1).to_degrees();
    Some(if a < 0.0 { a + 360.0 } else { a })
}

fn parse_xy(s: &str) -> Option<(f32, f32)> {
    let mut it = s.split_whitespace();
    let kw = |w: &str| -> Option<(Option<f32>, Option<f32>)> {
        Some(match w {
            "left" => (Some(0.0), None),
            "right" => (Some(1.0), None),
            "top" => (None, Some(0.0)),
            "bottom" => (None, Some(1.0)),
            "center" => (None, None),
            _ => return None,
        })
    };
    let a = it.next()?;
    let b = it.next().unwrap_or("center");
    let pa = parse_pos(a).map(|v| (Some(v), None)).or_else(|| kw(a))?;
    let pb = parse_pos(b).map(|v| (None, Some(v))).or_else(|| kw(b))?;
    let x = pa.0.or(pb.0).unwrap_or(0.5);
    let y = pb.1.or(pa.1).unwrap_or(0.5);
    Some((x, y))
}

pub fn parse_one(s: &str) -> Result<Paint, String> {
    let t = s.trim();
    if let Some(inner) = inner_of(t, &["linear-gradient", "linear"]) {
        let args = split_args(inner);
        let mut angle = 180.0;
        let mut start = 0;
        if let Some(first) = args.first() {
            let f = first.trim();
            if let Ok(v) = f.trim_end_matches("deg").trim().parse::<f32>() {
                angle = v;
                start = 1;
            } else if let Some(a) = side_angle(f) {
                angle = a;
                start = 1;
            }
        }
        let stops = parse_stops(&args[start..]).map_err(|e| format!("{} in {}", e, t))?;
        return Ok(Paint::Linear { angle, stops });
    }
    if let Some(inner) = inner_of(t, &["radial-gradient", "radial"]) {
        let args = split_args(inner);
        let mut cx = 0.5;
        let mut cy = 0.5;
        let mut start = 0;
        if let Some(first) = args.first() {
            let f = first.trim().to_ascii_lowercase();
            let f = f.trim_start_matches("circle").trim_start_matches("farthest-corner").trim();
            if let Some(rest) = f.strip_prefix("at ") {
                let (x, y) = parse_xy(rest).ok_or_else(|| format!("radial centre must be `at X% Y%`, found `{}`", first))?;
                cx = x;
                cy = y;
                start = 1;
            } else if f.is_empty() {
                start = 1;
            }
        }
        let stops = parse_stops(&args[start..]).map_err(|e| format!("{} in {}", e, t))?;
        return Ok(Paint::Radial { cx, cy, stops });
    }
    if let Some(inner) = inner_of(t, &["image", "url"]) {
        let args = split_args(inner);
        let src = args.first().map(|a| a.trim().trim_matches('"').trim_matches('\'').to_string()).unwrap_or_default();
        if src.is_empty() {
            return Err("image() needs a source: image(photo.jpg, cover)".into());
        }
        let mut fit = Fit::Cover;
        let mut opacity = 1.0;
        for a in args.iter().skip(1) {
            match a.trim().to_ascii_lowercase().as_str() {
                "cover" | "crop" => fit = Fit::Cover,
                "contain" | "fit" => fit = Fit::Contain,
                "fill" | "stretch" => fit = Fit::Fill,
                other => {
                    opacity = parse_pos(other).ok_or_else(|| format!("image() takes cover, contain or fill, found `{}`", other))?.clamp(0.0, 1.0);
                }
            }
        }
        return Ok(Paint::Image { src, fit, opacity });
    }
    Ok(Paint::Solid(parse_color(t)?))
}

pub fn linear_points(angle: f32, r: Rect) -> (Point, Point) {
    let rad = angle.to_radians();
    let (dx, dy) = (rad.sin(), -rad.cos());
    let half = (r.w * dx.abs() + r.h * dy.abs()) / 2.0;
    let cx = r.x + r.w / 2.0;
    let cy = r.y + r.h / 2.0;
    (Point::from_xy(cx - dx * half, cy - dy * half), Point::from_xy(cx + dx * half, cy + dy * half))
}

pub fn radial_geometry(cx: f32, cy: f32, r: Rect) -> (Point, f32) {
    let px = r.x + cx * r.w;
    let py = r.y + cy * r.h;
    let mut rad = 0.0f32;
    for (x, y) in [(r.x, r.y), (r.right(), r.y), (r.x, r.bottom()), (r.right(), r.bottom())] {
        rad = rad.max(((x - px).powi(2) + (y - py).powi(2)).sqrt());
    }
    (Point::from_xy(px, py), rad)
}

pub fn premul_stops(stops: &[(f32, Color)]) -> Vec<(f32, Color)> {
    let mut out: Vec<(f32, Color)> = Vec::with_capacity(stops.len() * 2);
    for (i, &(p, c)) in stops.iter().enumerate() {
        if i > 0 {
            let (p0, c0) = stops[i - 1];
            if (c0.a - c.a).abs() > 0.004 && p > p0 {
                let n = 16;
                for k in 1..n {
                    let t = k as f32 / n as f32;
                    let a = c0.a * (1.0 - t) + c.a * t;
                    let mix = |x0: f32, x1: f32| if a > 0.0 { (x0 * c0.a * (1.0 - t) + x1 * c.a * t) / a } else { 0.0 };
                    let col = if a > 0.0 { Color { r: mix(c0.r, c.r), g: mix(c0.g, c.g), b: mix(c0.b, c.b), a } } else { Color { a: 0.0, ..c } };
                    out.push((p0 + (p - p0) * t, col));
                }
            }
        }
        if c.a <= 0.0 {
            let prev = if i > 0 { Some(stops[i - 1].1) } else { None };
            let next = stops.get(i + 1).map(|s| s.1);
            match (prev, next) {
                (Some(pc), Some(nc)) => {
                    out.push((p, Color { a: 0.0, ..pc }));
                    out.push((p, Color { a: 0.0, ..nc }));
                }
                (Some(x), None) | (None, Some(x)) => out.push((p, Color { a: 0.0, ..x })),
                (None, None) => out.push((p, c)),
            }
        } else {
            out.push((p, c));
        }
    }
    out
}

fn gstops(stops: &[(f32, Color)]) -> Vec<GradientStop> {
    premul_stops(stops).into_iter().map(|(p, c)| GradientStop::new(p.clamp(0.0, 1.0), c.skia())).collect()
}

pub fn image_transform(fit: Fit, r: Rect, iw: f32, ih: f32) -> (Transform, Rect) {
    let (sx, sy) = match fit {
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
    (Transform::from_row(sx, 0.0, 0.0, sy, dx, dy), Rect::new(dx, dy, dw, dh))
}

pub fn snap_image(fit: Fit, r: Rect, iw: f32, ih: f32, ts: Transform) -> (Transform, Rect) {
    let (its, dest) = image_transform(fit, r, iw, ih);
    if fit != Fit::Contain || ts.kx != 0.0 || ts.ky != 0.0 || ts.sx <= 0.0 || ts.sy <= 0.0 {
        return (its, dest);
    }
    let dw = (dest.w * ts.sx).round();
    let dh = (dest.h * ts.sy).round();
    let bx = r.x * ts.sx + ts.tx;
    let by = r.y * ts.sy + ts.ty;
    let x0 = (bx + (r.w * ts.sx - dw) / 2.0).round();
    let y0 = (by + (r.h * ts.sy - dh) / 2.0).round();
    let d = Rect::new((x0 - ts.tx) / ts.sx, (y0 - ts.ty) / ts.sy, dw / ts.sx, dh / ts.sy);
    (Transform::from_row(d.w / iw.max(1e-6), 0.0, 0.0, d.h / ih.max(1e-6), d.x, d.y), d)
}

pub fn shader<'a>(p: &Paint, r: Rect, img: Option<&'a ImageData>, scale: f32) -> Option<Shader<'a>> {
    match p {
        Paint::Solid(c) => Some(Shader::SolidColor(c.skia())),
        Paint::Linear { angle, stops } => {
            let (a, b) = linear_points(*angle, r);
            LinearGradient::new(a, b, gstops(stops), SpreadMode::Pad, Transform::identity()).or_else(|| Some(Shader::SolidColor(p.average().skia())))
        }
        Paint::Radial { cx, cy, stops } => {
            let (c, rad) = radial_geometry(*cx, *cy, r);
            if rad <= 0.0 {
                return Some(Shader::SolidColor(p.average().skia()));
            }
            RadialGradient::new(c, 0.0, c, rad, gstops(stops), SpreadMode::Pad, Transform::identity()).or_else(|| Some(Shader::SolidColor(p.average().skia())))
        }
        Paint::Image { fit, opacity, .. } => {
            let img = img?;
            let (ts, _) = image_transform(*fit, r, img.w as f32, img.h as f32);
            let k = ts.sx.abs().min(ts.sy.abs()) * scale;
            let q = if k < 0.5 { FilterQuality::Bicubic } else { FilterQuality::Bilinear };
            let q = if (k - 1.0).abs() < 1e-3 && ts.tx.fract() == 0.0 && ts.ty.fract() == 0.0 { FilterQuality::Nearest } else { q };
            Some(Pattern::new(img.pixmap.as_ref(), SpreadMode::Pad, q, *opacity, ts))
        }
    }
}

fn css_color(c: Color) -> String {
    c.css()
}

fn stops_css(stops: &[(f32, Color)]) -> String {
    stops.iter().map(|(p, c)| format!("{} {}%", css_color(*c), crate::fonts::fmt_num(p * 100.0))).collect::<Vec<_>>().join(", ")
}

pub fn css(p: &Paint) -> String {
    match p {
        Paint::Solid(c) => css_color(*c),
        Paint::Linear { angle, stops } => format!("linear-gradient({}deg, {})", crate::fonts::fmt_num(*angle), stops_css(stops)),
        Paint::Radial { cx, cy, stops } => format!("radial-gradient(circle farthest-corner at {}% {}%, {})", crate::fonts::fmt_num(cx * 100.0), crate::fonts::fmt_num(cy * 100.0), stops_css(stops)),
        Paint::Image { src, fit, .. } => format!(
            "url(\"{}\") center / {} no-repeat",
            src.replace('"', "%22"),
            match fit {
                Fit::Cover => "cover",
                Fit::Contain => "contain",
                Fit::Fill => "100% 100%",
            }
        ),
    }
}

pub fn fills_css(fills: &[Paint]) -> String {
    let n = fills.len();
    fills
        .iter()
        .enumerate()
        .map(|(i, p)| match p {
            Paint::Solid(c) if i + 1 < n => format!("linear-gradient({0}, {0})", css_color(*c)),
            _ => css(p),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn composite(fills: &[Paint]) -> Color {
    let mut c = Color::TRANSPARENT;
    for p in fills.iter().rev() {
        c = p.average().over(c);
    }
    c
}

pub fn hex8(c: Color) -> String {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02X}{:02X}{:02X}{:02X}", q(c.r), q(c.g), q(c.b), q(c.a))
}

pub fn paint_json(p: &Paint) -> serde_json::Value {
    let stops = |s: &[(f32, Color)]| s.iter().map(|(p, c)| serde_json::json!([p, hex8(*c)])).collect::<Vec<_>>();
    match p {
        Paint::Solid(c) => serde_json::json!({"t": "solid", "c": hex8(*c)}),
        Paint::Linear { angle, stops: s } => serde_json::json!({"t": "linear", "angle": angle, "stops": stops(s)}),
        Paint::Radial { cx, cy, stops: s } => serde_json::json!({"t": "radial", "cx": cx, "cy": cy, "stops": stops(s)}),
        Paint::Image { src, fit, opacity } => serde_json::json!({"t": "image", "src": src, "fit": match fit { Fit::Cover => "cover", Fit::Contain => "contain", Fit::Fill => "fill" }, "opacity": opacity}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_paint_lists() {
        let f = parse_fills("linear(160,#FFFFFF14,#FFFFFF00);#17171A").unwrap();
        assert_eq!(f.len(), 2);
        assert!(matches!(f[0], Paint::Linear { .. }));
        let r = parse_one("radial(at 30% 20%, #FF0000, #0000FF 80%)").unwrap();
        match r {
            Paint::Radial { cx, cy, stops } => {
                assert!((cx - 0.3).abs() < 1e-6 && (cy - 0.2).abs() < 1e-6);
                assert!((stops[1].0 - 0.8).abs() < 1e-6);
            }
            _ => panic!(),
        }
        let i = parse_one("image(photo.jpg, contain)").unwrap();
        assert!(matches!(i, Paint::Image { fit: Fit::Contain, .. }));
        match parse_one("linear(90,#000,#111,#222 80%,#333)").unwrap() {
            Paint::Linear { stops, .. } => {
                assert!((stops[1].0 - 0.4).abs() < 1e-6, "{:?}", stops);
                assert_eq!(stops[3].0, 1.0);
            }
            _ => panic!(),
        }
        match parse_one("linear(to right,#000,#fff)").unwrap() {
            Paint::Linear { angle, .. } => assert!((angle - 90.0).abs() < 1e-4),
            _ => panic!(),
        }
        assert_eq!(Blend::parse("color-dodge").unwrap(), Blend::ColorDodge);
        assert_eq!(parse_sides("top,bottom").unwrap(), [true, false, true, false]);
    }

    #[test]
    fn premul_stops_fade_without_grey() {
        let s = premul_stops(&[(0.0, Color::rgba8(255, 0, 0, 255)), (1.0, Color::TRANSPARENT)]);
        assert!(s.len() > 2);
        assert!(s.iter().all(|(_, c)| c.r > 0.99 && c.g < 0.01));
    }

    #[test]
    fn css_gradient_line() {
        let (a, b) = linear_points(90.0, Rect::new(0.0, 0.0, 200.0, 100.0));
        assert!((a.x - 0.0).abs() < 1e-3 && (b.x - 200.0).abs() < 1e-3);
        let (a, b) = linear_points(45.0, Rect::new(0.0, 0.0, 100.0, 100.0));
        let len = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
        assert!((len - 141.421).abs() < 0.01, "{}", len);
    }
}

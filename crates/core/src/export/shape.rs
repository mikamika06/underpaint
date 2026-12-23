use super::style::fmt;
use super::theme::Theme;
use crate::layout::Rect;
use crate::model::El;
use crate::paint::{self, StrokeAlign};
use crate::shapes::{self, ShapePath};
use crate::svg::path_d;
use crate::value::{Color, Paint};
use std::fmt::Write as _;

pub struct Svg {
    pub defs: Vec<String>,
    pub body: Vec<String>,
}

fn attr(jsx: bool, html: &'static str, react: &'static str) -> &'static str {
    if jsx {
        react
    } else {
        html
    }
}

fn ink(jsx: bool, key: &str, react: &str, c: Color, theme: &Theme) -> (String, f32) {
    match theme.vary(c) {
        Some((name, a)) if jsx => (format!("style={{{{ {}: \"var(--color-{})\" }}}}", react, name), a),
        Some((name, a)) => (format!("style=\"{}: var(--color-{})\"", key, name), a),
        None => (format!("{}=\"{}\"", if jsx { react } else { key }, Color { a: 1.0, ..c }.hex()), c.a),
    }
}

fn color_attrs(jsx: bool, kind: &str, c: Color, theme: &Theme) -> String {
    let (mut s, a) = ink(jsx, kind, kind, c, theme);
    if a < 0.999 {
        let key = if kind == "fill" { attr(jsx, "fill-opacity", "fillOpacity") } else { attr(jsx, "stroke-opacity", "strokeOpacity") };
        let _ = write!(s, " {}=\"{}\"", key, fmt(a));
    }
    s
}

fn stops(list: &[(f32, Color)], jsx: bool, theme: &Theme) -> String {
    let mut out = String::new();
    for (p, c) in list {
        let (color, a) = ink(jsx, "stop-color", "stopColor", *c, theme);
        let _ = write!(out, "<stop offset=\"{}\" {}", fmt(*p), color);
        if a < 0.999 {
            let _ = write!(out, " {}=\"{}\"", attr(jsx, "stop-opacity", "stopOpacity"), fmt(a));
        }
        out.push_str(" />");
    }
    out
}

fn paint_attr(p: &Paint, r: Rect, id: &str, jsx: bool, defs: &mut Vec<String>, theme: &Theme) -> Option<String> {
    let units = attr(jsx, "gradientUnits", "gradientUnits");
    match p {
        Paint::Solid(c) => Some(color_attrs(jsx, "fill", *c, theme)),
        Paint::Linear { angle, stops: st } => {
            let (a, b) = paint::linear_points(*angle, r);
            defs.push(format!(
                "<linearGradient id=\"{}\" {}=\"userSpaceOnUse\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\">{}</linearGradient>",
                id,
                units,
                fmt(a.x),
                fmt(a.y),
                fmt(b.x),
                fmt(b.y),
                stops(st, jsx, theme)
            ));
            Some(format!("fill=\"url(#{})\"", id))
        }
        Paint::Radial { cx, cy, stops: st } => {
            let (c, rad) = paint::radial_geometry(*cx, *cy, r);
            defs.push(format!(
                "<radialGradient id=\"{}\" {}=\"userSpaceOnUse\" cx=\"{}\" cy=\"{}\" r=\"{}\">{}</radialGradient>",
                id,
                units,
                fmt(c.x),
                fmt(c.y),
                fmt(rad.max(0.01)),
                stops(st, jsx, theme)
            ));
            Some(format!("fill=\"url(#{})\"", id))
        }
        Paint::Image { .. } => None,
    }
}

pub fn build(e: &El, w: f32, h: f32, prefix: &str, jsx: bool, theme: &Theme) -> Svg {
    let paths: Vec<ShapePath> = shapes::node_paths(e, w, h);
    let mut defs: Vec<String> = Vec::new();
    let mut body: Vec<String> = Vec::new();
    let local = Rect::new(0.0, 0.0, w, h);
    let mut k = 0;
    let mut id = |tag: &str| {
        k += 1;
        format!("{}-{}{}", prefix, tag, k)
    };
    for sp in &paths {
        let d = path_d(&sp.path);
        let pr = if e.chart.is_some() {
            let b = sp.path.bounds();
            Rect::new(b.left(), b.top(), b.width(), b.height())
        } else {
            local
        };
        let op = if sp.opacity < 0.999 { format!(" opacity=\"{}\"", fmt(sp.opacity)) } else { String::new() };
        for p in sp.fills.iter().rev() {
            let gid = id("g");
            if let Some(a) = paint_attr(p, pr, &gid, jsx, &mut defs, theme) {
                body.push(format!("<path d=\"{}\" {}{} />", d, a, op));
            }
        }
        let Some(st) = &sp.stroke else { continue };
        if st.width <= 0.0 || st.color.a <= 0.0 {
            continue;
        }
        let mut base = format!(
            "fill=\"none\" {} {}=\"{}\" {}=\"{}\"{}",
            color_attrs(jsx, "stroke", st.color, theme),
            attr(jsx, "stroke-linecap", "strokeLinecap"),
            shapes::cap_name(st.cap),
            attr(jsx, "stroke-linejoin", "strokeLinejoin"),
            shapes::join_name(st.join),
            op
        );
        if !st.dash.is_empty() {
            let _ = write!(base, " {}=\"{}\"", attr(jsx, "stroke-dasharray", "strokeDasharray"), st.dash.iter().map(|v| fmt(*v)).collect::<Vec<_>>().join(" "));
        }
        let sw = attr(jsx, "stroke-width", "strokeWidth");
        match (st.align, sp.closed) {
            (StrokeAlign::Inside, true) => {
                let cid = id("c");
                defs.push(format!("<clipPath id=\"{}\"><path d=\"{}\" /></clipPath>", cid, d));
                body.push(format!("<path d=\"{}\" {} {}=\"{}\" {}=\"url(#{})\" />", d, base, sw, fmt(st.width * 2.0), attr(jsx, "clip-path", "clipPath"), cid));
            }
            (StrokeAlign::Outside, true) => {
                let mid = id("m");
                defs.push(format!(
                    "<mask id=\"{}\" {}=\"userSpaceOnUse\" x=\"-10000\" y=\"-10000\" width=\"20000\" height=\"20000\"><rect x=\"-10000\" y=\"-10000\" width=\"20000\" height=\"20000\" fill=\"#FFFFFF\" /><path d=\"{}\" fill=\"#000000\" /></mask>",
                    mid,
                    attr(jsx, "maskUnits", "maskUnits"),
                    d
                ));
                body.push(format!("<path d=\"{}\" {} {}=\"{}\" mask=\"url(#{})\" />", d, base, sw, fmt(st.width * 2.0), mid));
            }
            _ => body.push(format!("<path d=\"{}\" {} {}=\"{}\" />", d, base, sw, fmt(st.width))),
        }
    }
    Svg { defs, body }
}

impl Svg {
    pub fn inner(&self, pad: &str) -> String {
        let mut out = String::new();
        if !self.defs.is_empty() {
            let _ = writeln!(out, "{}<defs>", pad);
            for d in &self.defs {
                let _ = writeln!(out, "{}  {}", pad, d);
            }
            let _ = writeln!(out, "{}</defs>", pad);
        }
        for b in &self.body {
            let _ = writeln!(out, "{}{}", pad, b);
        }
        out
    }
}

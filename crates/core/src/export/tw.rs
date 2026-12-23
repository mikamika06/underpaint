use super::html::num;
use super::style::{Decl, Len, Side};
use super::theme::Theme;
use crate::value::{Color, Paint, Shadow};

const DEFAULT_RADII: &[(&str, f32)] = &[("xs", 2.0), ("sm", 4.0), ("md", 6.0), ("lg", 8.0), ("xl", 12.0), ("2xl", 16.0), ("3xl", 24.0), ("4xl", 32.0)];

const WEIGHTS: &[(f32, &str)] = &[
    (100.0, "thin"),
    (200.0, "extralight"),
    (300.0, "light"),
    (400.0, "normal"),
    (500.0, "medium"),
    (600.0, "semibold"),
    (700.0, "bold"),
    (800.0, "extrabold"),
    (900.0, "black"),
];

fn arb(v: &str) -> String {
    format!("[{}]", v.replace(' ', "_"))
}

fn pxs(v: f32) -> String {
    format!("{}px", num(v))
}

pub fn spacing(v: f32) -> String {
    if v == 0.0 {
        return "0".into();
    }
    if v == 1.0 {
        return "px".into();
    }
    let q = v / 4.0;
    if ((q * 2.0) - (q * 2.0).round()).abs() < 1e-4 {
        num(q)
    } else {
        arb(&pxs(v))
    }
}

pub fn dimension(v: f32) -> String {
    if v == 0.0 {
        return "0".into();
    }
    if v == 1.0 {
        return "px".into();
    }
    let q = v / 4.0;
    if (q - q.round()).abs() < 1e-4 && v <= 96.0 {
        num(q)
    } else {
        arb(&pxs(v))
    }
}

fn len(l: Len) -> String {
    match l {
        Len::Px(v) => dimension(v),
        Len::Pct(p) if (p - 100.0).abs() < 1e-3 => "full".into(),
        Len::Pct(p) => arb(&format!("{}%", num(p))),
    }
}

pub fn color(c: Color, theme: &Theme) -> String {
    if let Some(n) = theme.color(c) {
        return n.to_string();
    }
    if c.a <= 0.0 {
        return "transparent".into();
    }
    match c.hex().as_str() {
        "#FFFFFF" => "white".into(),
        "#000000" => "black".into(),
        h => arb(h),
    }
}

fn css_color(c: Color, theme: &Theme) -> String {
    match theme.color(c) {
        Some(n) => format!("var(--color-{})", n),
        None => c.hex(),
    }
}

fn paint_value(p: &Paint, theme: &Theme, last: bool) -> String {
    match p {
        Paint::Solid(c) => {
            let v = css_color(*c, theme);
            if last {
                v
            } else {
                format!("linear-gradient({},{})", v, v)
            }
        }
        Paint::Linear { angle, stops } => {
            let n = stops.len();
            let even = n >= 2 && stops.iter().enumerate().all(|(i, (p, _))| (p - i as f32 / (n - 1) as f32).abs() < 0.001);
            let s: Vec<String> = stops
                .iter()
                .map(|(p, c)| if even { css_color(*c, theme) } else { format!("{} {}%", css_color(*c, theme), num(p * 100.0)) })
                .collect();
            format!("linear-gradient({}deg,{})", num(*angle), s.join(","))
        }
        Paint::Radial { cx, cy, stops } => {
            let s: Vec<String> = stops.iter().map(|(p, c)| format!("{} {}%", css_color(*c, theme), num(p * 100.0))).collect();
            format!("radial-gradient(circle farthest-corner at {}% {}%,{})", num(cx * 100.0), num(cy * 100.0), s.join(","))
        }
        Paint::Image { src, fit, .. } => format!(
            "url({}) center / {} no-repeat",
            theme.url(src),
            match fit {
                crate::model::Fit::Cover => "cover",
                crate::model::Fit::Contain => "contain",
                crate::model::Fit::Fill => "100% 100%",
            }
        ),
    }
}

fn width_class(prefix: &str, w: f32) -> String {
    if (w - 1.0).abs() < 1e-6 {
        prefix.to_string()
    } else if (w - w.round()).abs() < 1e-6 {
        format!("{}-{}", prefix, num(w))
    } else {
        format!("{}-{}", prefix, arb(&pxs(w)))
    }
}

fn prop_class(p: &str, v: &str) -> String {
    format!("[{}:{}]", p, v.replace('"', "'").replace(' ', "_"))
}

fn shadow_value(s: &[Shadow], theme: &Theme) -> String {
    s.iter()
        .map(|sh| {
            let p = |v: f32| if v == 0.0 { "0".to_string() } else { pxs(v) };
            format!("{} {} {} {} {}", p(sh.x), p(sh.y), p(sh.blur), p(sh.spread), css_color(sh.color, theme))
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn radius_name(v: f32, theme: &Theme) -> String {
    if v >= 999.0 {
        return "full".into();
    }
    if let Some(n) = theme.radius(v) {
        return if n == "default" { String::new() } else { n.to_string() };
    }
    for (n, r) in DEFAULT_RADII {
        if (r - v).abs() < 0.01 && !theme.radii.iter().any(|(tn, _)| tn == n) {
            return n.to_string();
        }
    }
    arb(&pxs(v))
}

fn dash(prefix: &str, suffix: &str) -> String {
    if suffix.is_empty() {
        prefix.to_string()
    } else {
        format!("{}-{}", prefix, suffix)
    }
}

fn signed(prefix: &str, v: f32) -> String {
    if v < 0.0 {
        let s = spacing(-v);
        if s.starts_with('[') {
            format!("{}-{}", prefix, arb(&pxs(v)))
        } else {
            format!("-{}-{}", prefix, s)
        }
    } else {
        format!("{}-{}", prefix, spacing(v))
    }
}

pub fn classes(decls: &[Decl], theme: &Theme) -> Vec<String> {
    let mut size = None;
    let mut lh = None;
    let mut weight = None;
    let mut w = None;
    let mut h = None;
    for d in decls {
        match d {
            Decl::FontSize(v) => size = Some(*v),
            Decl::Leading(v) => lh = Some(*v),
            Decl::Weight(v) => weight = Some(*v),
            Decl::W(l) => w = Some(*l),
            Decl::H(l) => h = Some(*l),
            _ => {}
        }
    }
    let token = match (size, lh, weight) {
        (Some(s), Some(l), wt) => theme.text_style(s, l, wt.unwrap_or(400.0)),
        _ => None,
    };
    let square = matches!((w, h), (Some(a), Some(b)) if a == b);
    let mut out: Vec<String> = Vec::new();
    for d in decls {
        match d {
            Decl::Flex => out.push("flex".into()),
            Decl::Column => out.push("flex-col".into()),
            Decl::Wrap => out.push("flex-wrap".into()),
            Decl::ContentStart => out.push("content-start".into()),
            Decl::StackGrid => out.extend(["grid".to_string(), "auto-cols-fr".into(), "auto-rows-fr".into()]),
            Decl::GridCell => out.extend(["col-start-1".to_string(), "row-start-1".into()]),
            Decl::AlignItems(v) => out.push(
                match *v {
                    "flex-start" | "start" => "items-start",
                    "center" => "items-center",
                    "flex-end" | "end" => "items-end",
                    "baseline" => "items-baseline",
                    _ => "items-stretch",
                }
                .into(),
            ),
            Decl::JustifyContent(v) => out.push(
                match *v {
                    "center" => "justify-center",
                    "flex-end" => "justify-end",
                    "space-between" => "justify-between",
                    "space-around" => "justify-around",
                    "space-evenly" => "justify-evenly",
                    _ => "justify-start",
                }
                .into(),
            ),
            Decl::JustifyItems(v) => out.push(format!("justify-items-{}", v)),
            Decl::Gap(r, c) => {
                if r == c {
                    out.push(format!("gap-{}", spacing(*r)));
                } else {
                    if *c != 0.0 {
                        out.push(format!("gap-x-{}", spacing(*c)));
                    }
                    if *r != 0.0 {
                        out.push(format!("gap-y-{}", spacing(*r)));
                    }
                }
            }
            Decl::Pad([t, r, b, l]) => {
                if t == r && r == b && b == l {
                    out.push(format!("p-{}", spacing(*t)));
                } else if t == b && r == l {
                    if *r != 0.0 {
                        out.push(format!("px-{}", spacing(*r)));
                    }
                    if *t != 0.0 {
                        out.push(format!("py-{}", spacing(*t)));
                    }
                } else {
                    if r == l && *r != 0.0 {
                        out.push(format!("px-{}", spacing(*r)));
                    }
                    for (k, v) in [("pt", t), ("pr", r), ("pb", b), ("pl", l)] {
                        if *v != 0.0 && !(r == l && (k == "pr" || k == "pl")) {
                            out.push(format!("{}-{}", k, spacing(*v)));
                        }
                    }
                }
            }
            Decl::Relative => out.push("relative".into()),
            Decl::Absolute => out.push("absolute".into()),
            Decl::Inset(side, v) => out.push(signed(side.css(), *v)),
            Decl::Margin(side, v) => out.push(signed(
                match side {
                    Side::Left => "ml",
                    Side::Top => "mt",
                    Side::Right => "mr",
                    Side::Bottom => "mb",
                },
                *v,
            )),
            Decl::CenterX => out.push("mx-auto".into()),
            Decl::W(l) => {
                if square {
                    out.push(format!("size-{}", len(*l)));
                } else {
                    out.push(format!("w-{}", len(*l)));
                }
            }
            Decl::H(l) => {
                if !square {
                    out.push(format!("h-{}", len(*l)));
                }
            }
            Decl::MinW(v) => out.push(format!("min-w-{}", dimension(*v))),
            Decl::MinH(v) => out.push(format!("min-h-{}", dimension(*v))),
            Decl::MaxW(v) => out.push(format!("max-w-{}", arb(&pxs(*v)))),
            Decl::MaxH(v) => out.push(format!("max-h-{}", arb(&pxs(*v)))),
            Decl::Aspect(a) => out.push(format!("aspect-{}", arb(&num(*a)))),
            Decl::Grow(g) => {
                if (*g - 1.0).abs() < 1e-6 {
                    out.push("flex-1".into());
                } else {
                    out.push(format!("flex-{}", arb(&format!("{}_1_0%", num(*g)))));
                }
            }
            Decl::NoShrink => out.push("shrink-0".into()),
            Decl::AlignSelf(v) => out.push(
                match *v {
                    "flex-start" | "start" => "self-start",
                    "center" => "self-center",
                    "flex-end" | "end" => "self-end",
                    "baseline" => "self-baseline",
                    _ => "self-stretch",
                }
                .into(),
            ),
            Decl::JustifySelf(v) => out.push(format!("justify-self-{}", v)),
            Decl::Clip => out.push("overflow-hidden".into()),
            Decl::Fill(ps) => {
                if ps.len() == 1 {
                    if let Paint::Solid(c) = &ps[0] {
                        out.push(format!("bg-{}", color(*c, theme)));
                        continue;
                    }
                }
                let n = ps.len();
                let v: Vec<String> = ps.iter().enumerate().map(|(i, p)| paint_value(p, theme, i + 1 == n)).collect();
                if ps.iter().any(|p| matches!(p, Paint::Image { .. })) {
                    out.push(prop_class("background", &v.join(",")));
                } else {
                    out.push(format!("bg-{}", arb(&v.join(","))));
                }
            }
            Decl::Placeholder => out.push("bg-[#E5E7EB]".into()),
            Decl::Radius(r) => {
                if r.iter().all(|v| *v == r[0]) {
                    out.push(dash("rounded", &radius_name(r[0], theme)));
                } else {
                    let p = |v: f32| if v == 0.0 { "0".to_string() } else { pxs(v.min(9999.0)) };
                    out.push(format!("rounded-{}", arb(&format!("{} {} {} {}", p(r[0]), p(r[1]), p(r[2]), p(r[3])))));
                }
            }
            Decl::InsetShadows(outer, inner) => out.push(prop_class("box-shadow", &super::style::box_shadow(outer, inner, theme))),
            Decl::Shadows(list) => match theme.shadow(list) {
                Some(n) => out.push(dash("shadow", if n == "default" { "" } else { n })),
                None => out.push(format!("shadow-{}", arb(&shadow_value(list, theme)))),
            },
            Decl::Stroke { w, color: c } => {
                let width = if (*w - 1.0).abs() < 1e-6 {
                    "outline".to_string()
                } else if (w - w.round()).abs() < 1e-6 {
                    format!("outline-{}", num(*w))
                } else {
                    format!("outline-{}", arb(&pxs(*w)))
                };
                out.push(width);
                out.push(format!("outline-{}", color(*c, theme)));
                if (w - w.round()).abs() < 1e-6 {
                    out.push(format!("-outline-offset-{}", num(*w)));
                } else {
                    out.push(format!("outline-offset-{}", arb(&pxs(-*w))));
                }
            }
            Decl::StrokeOverlay { w, color: c, out: o, dashed, sides, radius } => {
                out.extend(["after:pointer-events-none".to_string(), "after:absolute".into()]);
                out.push(if *o > 0.0 { format!("after:{}", signed("inset", -*o)) } else { "after:inset-0".into() });
                if *o > 0.0 {
                    let p = |v: f32| if v == 0.0 { "0".to_string() } else { pxs(v) };
                    out.push(format!("after:rounded-{}", arb(&format!("{} {} {} {}", p(radius[0]), p(radius[1]), p(radius[2]), p(radius[3])))));
                } else {
                    out.push("after:rounded-[inherit]".into());
                }
                if sides.iter().all(|v| *v) {
                    out.push(format!("after:{}", width_class("border", *w)));
                } else {
                    for (k, side) in ["t", "r", "b", "l"].iter().enumerate() {
                        if sides[k] {
                            out.push(format!("after:{}", width_class(&format!("border-{}", side), *w)));
                        }
                    }
                }
                out.push(format!("after:border-{}", color(*c, theme)));
                if *dashed {
                    out.push("after:border-dashed".into());
                }
            }
            Decl::Css(p, v) => out.push(prop_class(p, v)),
            Decl::Mode(m) => {
                if let Some(cls) = m.parse::<usize>().ok().and_then(|k| theme.mode_class(k)) {
                    out.push(cls);
                }
            }
            Decl::Opacity(o) => {
                let pct = o * 100.0;
                if (pct - pct.round()).abs() < 1e-3 {
                    out.push(format!("opacity-{}", pct.round() as i64));
                } else {
                    out.push(format!("opacity-{}", arb(&num(*o))));
                }
            }
            Decl::Hidden => out.push("hidden".into()),
            Decl::FontSize(v) => match token {
                Some(t) => out.push(format!("text-{}", t.name)),
                None => out.push(format!("text-{}", arb(&pxs(*v)))),
            },
            Decl::Leading(v) => {
                if token.is_none() {
                    if (v / 4.0 - (v / 4.0).round()).abs() < 1e-4 {
                        out.push(format!("leading-{}", num(v / 4.0)));
                    } else {
                        out.push(format!("leading-{}", arb(&pxs(*v))));
                    }
                }
            }
            Decl::Weight(v) => {
                if token.map(|t| t.weight.is_some()).unwrap_or(false) || (*v - 400.0).abs() < 0.5 {
                    continue;
                }
                match WEIGHTS.iter().find(|(wv, _)| (wv - v).abs() < 0.5) {
                    Some((_, n)) => out.push(format!("font-{}", n)),
                    None => out.push(format!("font-{}", arb(&num(*v)))),
                }
            }
            Decl::Color(c) => {
                if super::theme::is_plain(*c) && !theme.varies(*c) {
                    out.push(format!("text-{}", color(*c, &Theme::default())));
                } else {
                    out.push(format!("text-{}", color(*c, theme)));
                }
            }
            Decl::Tracking(v) => out.push(format!("tracking-{}", arb(&pxs(*v)))),
            Decl::TextAlign(v) => out.push(format!("text-{}", v)),
            Decl::Pre => out.push("whitespace-pre".into()),
            Decl::PreWrap => out.push("whitespace-pre-wrap".into()),
            Decl::Upper => out.push("uppercase".into()),
            Decl::Underline => out.push("underline".into()),
            Decl::Strike => out.push("line-through".into()),
            Decl::Clamp(n) => out.push(format!("line-clamp-{}", n)),
            Decl::Fit(v) => out.push(format!("object-{}", v)),
            Decl::FieldSizing => out.push("field-sizing-content".into()),
        }
    }
    out
}

pub fn theme_css(theme: &Theme) -> String {
    use std::fmt::Write as _;
    let mut out = String::from("@theme {\n  --font-sans: \"Inter\", ui-sans-serif, system-ui, sans-serif;\n");
    for (n, c) in &theme.colors {
        let _ = writeln!(out, "  --color-{}: {};", n, c.hex());
    }
    for (n, v) in &theme.radii {
        let name = if n == "default" { "--radius".to_string() } else { format!("--radius-{}", n) };
        let _ = writeln!(out, "  {}: {};", name, pxs(*v));
    }
    for t in &theme.text {
        let _ = writeln!(out, "  --text-{}: {};", t.name, pxs(t.size));
        if let Some(l) = t.lh {
            let _ = writeln!(out, "  --text-{}--line-height: {};", t.name, pxs(super::theme::resolve_lh(l, t.size)));
        }
        if let Some(w) = t.weight {
            let _ = writeln!(out, "  --text-{}--font-weight: {};", t.name, num(w));
        }
    }
    for (n, s) in &theme.shadows {
        let name = if n == "default" { "--shadow".to_string() } else { format!("--shadow-{}", n) };
        let empty = Theme::default();
        let v = s
            .iter()
            .map(|sh| {
                let p = |v: f32| if v == 0.0 { "0".to_string() } else { pxs(v) };
                format!("{} {} {} {} {}", p(sh.x), p(sh.y), p(sh.blur), p(sh.spread), css_color(sh.color, &empty))
            })
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(out, "  {}: {};", name, v);
    }
    out.push_str("}\n");
    for m in &theme.modes {
        let c = format!("mode-{}", super::names::slug(m));
        let _ = writeln!(out, "\n@custom-variant {} (&:where(.{}, .{} *));", super::names::slug(m), c, c);
    }
    if !theme.mode_colors.is_empty() {
        out.push_str("\n@layer base {\n");
        out.push_str(&super::html::mode_rules(theme, "  "));
        out.push_str("}\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales() {
        assert_eq!(spacing(16.0), "4");
        assert_eq!(spacing(18.0), "4.5");
        assert_eq!(spacing(13.0), "[13px]");
        assert_eq!(spacing(1.0), "px");
        assert_eq!(dimension(44.0), "11");
        assert_eq!(dimension(343.0), "[343px]");
        assert_eq!(dimension(200.0), "[200px]");
        assert_eq!(signed("ml", -8.0), "-ml-2");
        assert_eq!(signed("ml", -7.0), "ml-[-7px]");
    }
}

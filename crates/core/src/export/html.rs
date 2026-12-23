use super::assets::{self, Assets};
use super::names::{assign_classes, slug};
use super::style::{self, Ctx, Decl, Len, Tag};
use super::theme::Theme;
use super::{File, Input, Options};
use crate::image::b64_encode;
use crate::layout::Scene;
use crate::model::{Fit, Kind};
use crate::value::{Color, Paint, Shadow};
use std::fmt::Write as _;

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn num(v: f32) -> String {
    let r = (v * 1000.0).round() / 1000.0;
    if (r - r.round()).abs() < 1e-6 {
        format!("{}", r.round() as i64)
    } else {
        format!("{}", r)
    }
}

pub fn px(v: f32) -> String {
    if v == 0.0 {
        "0".into()
    } else {
        format!("{}px", num(v))
    }
}

pub fn color(c: Color, theme: &Theme) -> String {
    match theme.color(c) {
        Some(n) => format!("var(--color-{})", n),
        None => c.hex(),
    }
}

pub fn ink(c: Color, theme: &Theme) -> String {
    if super::theme::is_plain(c) && !theme.varies(c) {
        c.hex()
    } else {
        color(c, theme)
    }
}

fn stops_even(stops: &[(f32, Color)]) -> bool {
    let n = stops.len();
    n >= 2 && stops.iter().enumerate().all(|(i, (p, _))| (p - i as f32 / (n - 1) as f32).abs() < 0.001)
}

pub fn paint(p: &Paint, theme: &Theme, last: bool) -> String {
    match p {
        Paint::Solid(c) => {
            if last {
                color(*c, theme)
            } else {
                let c = color(*c, theme);
                format!("linear-gradient({}, {})", c, c)
            }
        }
        Paint::Linear { angle, stops } => format!("linear-gradient({}deg, {})", num(*angle), stops_css(stops, theme)),
        Paint::Radial { cx, cy, stops } => format!("radial-gradient(circle farthest-corner at {}% {}%, {})", num(cx * 100.0), num(cy * 100.0), stops_css(stops, theme)),
        Paint::Image { src, fit, .. } => format!(
            "url(\"{}\") center / {} no-repeat",
            theme.url(src).replace('"', "%22"),
            match fit {
                Fit::Cover => "cover",
                Fit::Contain => "contain",
                Fit::Fill => "100% 100%",
            }
        ),
    }
}

fn stops_css(stops: &[(f32, Color)], theme: &Theme) -> String {
    let even = stops_even(stops);
    stops
        .iter()
        .map(|(p, c)| if even { color(*c, theme) } else { format!("{} {}%", color(*c, theme), num(p * 100.0)) })
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn shadow(sh: &Shadow, theme: &Theme) -> String {
    format!("{} {} {} {} {}", px(sh.x), px(sh.y), px(sh.blur), px(sh.spread), color(sh.color, theme))
}

pub fn box4(v: [f32; 4]) -> String {
    let [t, r, b, l] = v;
    if t == r && r == b && b == l {
        px(t)
    } else if t == b && r == l {
        format!("{} {}", px(t), px(r))
    } else if r == l {
        format!("{} {} {}", px(t), px(r), px(b))
    } else {
        format!("{} {} {} {}", px(t), px(r), px(b), px(l))
    }
}

fn len(l: Len) -> String {
    match l {
        Len::Px(v) => px(v),
        Len::Pct(p) => format!("{}%", num(p)),
    }
}

pub fn css(d: &Decl, theme: &Theme) -> Vec<(&'static str, String)> {
    let one = |k: &'static str, v: String| vec![(k, v)];
    match d {
        Decl::Flex => one("display", "flex".into()),
        Decl::Column => one("flex-direction", "column".into()),
        Decl::Wrap => one("flex-wrap", "wrap".into()),
        Decl::ContentStart => one("align-content", "flex-start".into()),
        Decl::StackGrid => vec![
            ("display", "grid".into()),
            ("grid-auto-columns", "minmax(0, 1fr)".into()),
            ("grid-auto-rows", "minmax(0, 1fr)".into()),
        ],
        Decl::GridCell => one("grid-area", "1 / 1".into()),
        Decl::AlignItems(v) => one("align-items", v.to_string()),
        Decl::JustifyContent(v) => one("justify-content", v.to_string()),
        Decl::JustifyItems(v) => one("justify-items", v.to_string()),
        Decl::Gap(r, c) => {
            if r == c {
                one("gap", px(*r))
            } else {
                one("gap", format!("{} {}", px(*r), px(*c)))
            }
        }
        Decl::Pad(p) => one("padding", box4(*p)),
        Decl::Relative => one("position", "relative".into()),
        Decl::Absolute => one("position", "absolute".into()),
        Decl::Inset(side, v) => one(side.css(), px(*v)),
        Decl::Margin(side, v) => one(
            match side {
                style::Side::Left => "margin-left",
                style::Side::Top => "margin-top",
                style::Side::Right => "margin-right",
                style::Side::Bottom => "margin-bottom",
            },
            px(*v),
        ),
        Decl::CenterX => one("margin", "0 auto".into()),
        Decl::W(l) => one("width", len(*l)),
        Decl::H(l) => one("height", len(*l)),
        Decl::MinW(v) => one("min-width", px(*v)),
        Decl::MinH(v) => one("min-height", px(*v)),
        Decl::MaxW(v) => one("max-width", px(*v)),
        Decl::MaxH(v) => one("max-height", px(*v)),
        Decl::Aspect(a) => one("aspect-ratio", num(*a)),
        Decl::Grow(g) => one("flex", format!("{} 1 0px", num(*g))),
        Decl::NoShrink => one("flex-shrink", "0".into()),
        Decl::AlignSelf(v) => one("align-self", v.to_string()),
        Decl::JustifySelf(v) => one("justify-self", v.to_string()),
        Decl::Clip => one("overflow", "hidden".into()),
        Decl::Fill(ps) => {
            let n = ps.len();
            let list: Vec<String> = ps.iter().enumerate().map(|(i, p)| paint(p, theme, i + 1 == n)).collect();
            one("background", list.join(", "))
        }
        Decl::Placeholder => one("background", "#E5E7EB".into()),
        Decl::Radius(r) => {
            if r.iter().all(|v| *v == r[0]) {
                match theme.radius(r[0]) {
                    Some(n) => one("border-radius", format!("var(--radius-{})", n)),
                    None => one("border-radius", px(r[0])),
                }
            } else {
                one("border-radius", box4(*r))
            }
        }
        Decl::InsetShadows(outer, inner) => one("box-shadow", style::box_shadow(outer, inner, theme)),
        Decl::Shadows(list) => match theme.shadow(list) {
            Some(n) => one("box-shadow", format!("var(--shadow-{})", n)),
            None => one("box-shadow", list.iter().map(|s| shadow(s, theme)).collect::<Vec<_>>().join(", ")),
        },
        Decl::Stroke { w, color: c } => vec![("outline", format!("{} solid {}", px(*w), color(*c, theme))), ("outline-offset", px(-*w))],
        Decl::StrokeOverlay { .. } | Decl::Mode(_) => vec![],
        Decl::Css(p, v) => one(p, v.clone()),
        Decl::Opacity(o) => one("opacity", num(*o)),
        Decl::Hidden => one("display", "none".into()),
        Decl::FontSize(v) => one("font-size", px(*v)),
        Decl::Weight(v) => one("font-weight", num(*v)),
        Decl::Leading(v) => one("line-height", px(*v)),
        Decl::Color(c) => one("color", ink(*c, theme)),
        Decl::Tracking(v) => one("letter-spacing", px(*v)),
        Decl::TextAlign(v) => one("text-align", v.to_string()),
        Decl::Pre => one("white-space", "pre".into()),
        Decl::PreWrap => one("white-space", "pre-wrap".into()),
        Decl::Upper => one("text-transform", "uppercase".into()),
        Decl::Underline => one("text-decoration", "underline".into()),
        Decl::Strike => one("text-decoration", "line-through".into()),
        Decl::Clamp(n) => vec![
            ("display", "-webkit-box".into()),
            ("-webkit-box-orient", "vertical".into()),
            ("-webkit-line-clamp", n.to_string()),
            ("overflow", "hidden".into()),
        ],
        Decl::Fit(v) => one("object-fit", v.to_string()),
        Decl::FieldSizing => one("field-sizing", "content".into()),
    }
}

fn text_decls(decls: &[Decl], theme: &Theme) -> Vec<(&'static str, String)> {
    let mut size = None;
    let mut lh = None;
    let mut weight = None;
    for d in decls {
        match d {
            Decl::FontSize(v) => size = Some(*v),
            Decl::Leading(v) => lh = Some(*v),
            Decl::Weight(v) => weight = Some(*v),
            _ => {}
        }
    }
    let token = match (size, lh, weight) {
        (Some(s), Some(l), w) => theme.text_style(s, l, w.unwrap_or(400.0)),
        _ => None,
    };
    let mut out = Vec::new();
    for d in decls {
        match (d, token) {
            (Decl::FontSize(_), Some(t)) => out.push(("font-size", format!("var(--text-{})", t.name))),
            (Decl::Leading(_), Some(t)) => out.push(("line-height", format!("var(--text-{}--line-height)", t.name))),
            (Decl::Weight(_), Some(t)) if t.weight.is_some() => out.push(("font-weight", format!("var(--text-{}--font-weight)", t.name))),
            _ => out.extend(css(d, theme)),
        }
    }
    out
}

pub struct Analysis {
    pub mode_class: Vec<Option<String>>,
    pub overlay: Vec<Option<String>>,
    pub cx: Ctx,
    pub decls: Vec<Vec<Decl>>,
    pub css: Vec<Vec<(&'static str, String)>>,
    pub classes: Vec<String>,
    pub theme: Theme,
}

pub fn analyze(s: &Scene, theme: &Theme, doc: &crate::ast::Doc) -> Analysis {
    let cx = style::ctx_doc(s, doc);
    let decls: Vec<Vec<Decl>> = (0..s.nodes.len()).map(|i| style::node(s, i, &cx)).collect();
    let mut eff: Vec<Option<usize>> = vec![None; s.nodes.len()];
    for i in 0..s.nodes.len() {
        eff[i] = cx.modes[i].or_else(|| s.nodes[i].parent.and_then(|p| eff[p]));
    }
    let themes: Vec<Theme> = (0..theme.modes.len().max(1)).map(|m| theme.for_mode(m)).collect();
    let pick = |i: usize| -> &Theme { eff[i].and_then(|m| themes.get(m)).unwrap_or(theme) };
    let css: Vec<Vec<(&'static str, String)>> = decls.iter().enumerate().map(|(i, d)| text_decls(d, pick(i))).collect();
    let overlay: Vec<Option<String>> = decls.iter().enumerate().map(|(i, d)| overlay_css(d, pick(i))).collect();
    let keys: Vec<String> = css
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let mut k = format!("{}|", cx.tags[i].name());
            for (p, v) in c {
                let _ = write!(k, "{}:{};", p, v);
            }
            if let Some(o) = &overlay[i] {
                k.push_str(o);
            }
            k
        })
        .collect();
    let classes = assign_classes(s, &keys);
    let mode_class: Vec<Option<String>> = cx.modes.iter().map(|m| m.and_then(|m| theme.mode_class(m))).collect();
    Analysis { overlay, cx, decls, css, classes, mode_class, theme: theme.clone() }
}

pub fn overlay_css(decls: &[Decl], theme: &Theme) -> Option<String> {
    decls.iter().find_map(|d| match d {
        Decl::StrokeOverlay { w, color: c, out, dashed, sides, radius } => {
            let mut o = String::from("  content: \"\";\n  position: absolute;\n");
            let _ = writeln!(o, "  inset: {};", px(-*out));
            if *out > 0.0 {
                let _ = writeln!(o, "  border-radius: {};", box4(*radius));
            } else {
                o.push_str("  border-radius: inherit;\n");
            }
            let style = if *dashed { "dashed" } else { "solid" };
            if sides.iter().all(|v| *v) {
                let _ = writeln!(o, "  border: {} {} {};", px(*w), style, color(*c, theme));
            } else {
                let _ = writeln!(o, "  border: 0 {} {};", style, color(*c, theme));
                for (k, side) in ["top", "right", "bottom", "left"].iter().enumerate() {
                    if sides[k] {
                        let _ = writeln!(o, "  border-{}-width: {};", side, px(*w));
                    }
                }
            }
            o.push_str("  pointer-events: none;\n");
            Some(o)
        }
        _ => None,
    })
}

pub fn rules(an: &Analysis) -> String {
    let mut out = String::new();
    let mut done: Vec<&str> = Vec::new();
    for (i, cls) in an.classes.iter().enumerate() {
        if done.contains(&cls.as_str()) {
            continue;
        }
        done.push(cls);
        if an.css[i].is_empty() {
            continue;
        }
        let _ = writeln!(out, ".{} {{", cls);
        for (p, v) in &an.css[i] {
            let _ = writeln!(out, "  {}: {};", p, v);
        }
        out.push_str("}\n\n");
        if let Some(o) = &an.overlay[i] {
            let _ = write!(out, ".{}::after {{\n{}}}\n\n", cls, o);
        }
    }
    out
}

fn token_vars(theme: &Theme, out: &mut String) {
    for (n, c) in &theme.colors {
        let _ = writeln!(out, "  --color-{}: {};", n, c.hex());
    }
    for (n, v) in &theme.radii {
        let _ = writeln!(out, "  --radius-{}: {};", n, px(*v));
    }
    for (n, v) in &theme.spacing {
        let _ = writeln!(out, "  --space-{}: {};", n, px(*v));
    }
    for t in &theme.text {
        let _ = writeln!(out, "  --text-{}: {};", t.name, px(t.size));
        if let Some(l) = t.lh {
            let _ = writeln!(out, "  --text-{}--line-height: {};", t.name, px(super::theme::resolve_lh(l, t.size)));
        }
        if let Some(w) = t.weight {
            let _ = writeln!(out, "  --text-{}--font-weight: {};", t.name, num(w));
        }
    }
    for (n, s) in &theme.shadows {
        let empty = Theme::default();
        let list: Vec<String> = s.iter().map(|sh| shadow(sh, &empty)).collect();
        let _ = writeln!(out, "  --shadow-{}: {};", n, list.join(", "));
    }
}

pub fn mode_rules(theme: &Theme, indent: &str) -> String {
    let mut out = String::new();
    for (m, colors) in theme.mode_colors.iter().enumerate() {
        let Some(cls) = theme.mode_class(m) else { continue };
        let _ = writeln!(out, "{}.{} {{", indent, cls);
        for (n, c) in colors {
            let _ = writeln!(out, "{}  --color-{}: {};", indent, n, c.hex());
        }
        let _ = writeln!(out, "{}}}\n", indent);
    }
    if let Some(colors) = theme.modes.iter().position(|m| m.eq_ignore_ascii_case("dark")).filter(|&d| d > 0).and_then(|d| theme.mode_colors.get(d)) {
        let _ = writeln!(out, "{}@media (prefers-color-scheme: dark) {{", indent);
        let _ = writeln!(out, "{}  :root {{", indent);
        for (n, c) in colors {
            let _ = writeln!(out, "{}    --color-{}: {};", indent, n, c.hex());
        }
        let _ = writeln!(out, "{}  }}\n{}}}\n", indent, indent);
    }
    out
}

pub fn tokens_css(theme: &Theme) -> String {
    if theme.is_empty() {
        return String::new();
    }
    let mut out = String::from(":root {\n");
    token_vars(theme, &mut out);
    out.push_str("}\n\n");
    out.push_str(&mode_rules(theme, ""));
    out
}

pub const RESET: &str = "*, *::before, *::after {
  box-sizing: border-box;
  margin: 0;
  padding: 0;
}

body {
  min-height: 100vh;
  background: #E9E9EC;
  font-family: \"Inter\", system-ui, sans-serif;
  font-kerning: normal;
  -webkit-font-smoothing: antialiased;
  -moz-osx-font-smoothing: grayscale;
}

p, h1, h2, h3 {
  font-size: inherit;
  font-weight: inherit;
}

button, input {
  font-family: inherit;
  font-size: inherit;
  font-weight: inherit;
  line-height: inherit;
  letter-spacing: inherit;
  color: inherit;
  text-align: inherit;
  background: none;
  border: 0;
  border-radius: 0;
}

button {
  cursor: pointer;
}

input {
  min-width: 0;
  outline: none;
}

a {
  color: inherit;
  text-decoration: none;
}

img, svg {
  display: block;
}

";

pub fn base_css(theme: &Theme, faces: &str) -> String {
    let mut out = faces.to_string();
    out.push_str(&tokens_css(theme));
    out.push_str(RESET);
    out
}

fn icon_svg(s: &Scene, i: usize) -> String {
    let e = &s.nodes[i].el;
    match crate::icons::resolve(e.icon.as_deref().unwrap_or("")) {
        Some(icon) => icon.svg.to_string(),
        None => String::new(),
    }
}

pub fn icon_attrs(s: &Scene, i: usize) -> String {
    let e = &s.nodes[i].el;
    let icon = crate::icons::resolve(e.icon.as_deref().unwrap_or(""));
    let mut a = match icon {
        Some(icon) if !icon.outline => format!("viewBox=\"0 0 {v} {v}\" fill=\"currentColor\" stroke=\"none\"", v = num(icon.view)),
        _ => format!("viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"", num(e.icon_stroke)),
    };
    match &e.label {
        Some(l) => {
            let _ = write!(a, " role=\"img\" aria-label=\"{}\"", esc(l));
        }
        None => a.push_str(" aria-hidden=\"true\""),
    }
    a
}

pub fn span_color(c: Color, theme: &Theme) -> String {
    match theme.color(c) {
        Some(n) if theme.varies(c) => format!("var(--color-{})", n),
        _ => c.css(),
    }
}

pub fn text_html(e: &crate::model::El, theme: &Theme) -> String {
    if e.spans.is_empty() && (e.valign == crate::text::VAlign::Top || e.max_lines.is_some()) {
        esc(e.text.as_deref().unwrap_or(""))
    } else {
        crate::text::html_text_content_with(e, &|c| span_color(c, theme))
    }
}

pub fn body(s: &Scene, an: &Analysis, annotate: bool, image_url: &dyn Fn(usize) -> Option<String>) -> String {
    let mut out = String::new();
    walk(s, an, 0, 0, annotate, image_url, &mut out);
    out
}

fn walk(s: &Scene, an: &Analysis, i: usize, depth: usize, annotate: bool, image_url: &dyn Fn(usize) -> Option<String>, out: &mut String) {
    let n = &s.nodes[i];
    let e = &n.el;
    let tag = an.cx.tags[i];
    let pad = "  ".repeat(depth);
    let mut attrs = match &an.mode_class[i] {
        Some(m) => format!(" class=\"{} {}\"", an.classes[i], m),
        None => format!(" class=\"{}\"", an.classes[i]),
    };
    if annotate {
        let _ = write!(attrs, " data-p=\"{}\" data-k=\"{}\"", esc(&n.path), e.kind.as_str());
    }
    match tag {
        Tag::Button => {
            attrs.insert_str(0, " type=\"button\"");
            if e.role.as_deref() == Some("tab") {
                attrs.push_str(" role=\"tab\"");
            }
        }
        Tag::A => attrs.insert_str(0, " href=\"#\""),
        Tag::Div if e.kind == Kind::Image => {
            let _ = write!(attrs, " role=\"img\" aria-label=\"{}\"", esc(e.alt.as_deref().unwrap_or("")));
        }
        Tag::Div | Tag::Label => {
            if let Some(r) = &e.role {
                if !matches!(r.as_str(), "input" | "textbox") || tag == Tag::Div {
                    let _ = write!(attrs, " role=\"{}\"", esc(r));
                }
            }
        }
        _ => {}
    }
    if let Some(l) = &e.label {
        if !matches!(tag, Tag::Svg | Tag::Img) {
            let _ = write!(attrs, " aria-label=\"{}\"", esc(l));
        }
    }
    match tag {
        Tag::Img => {
            let src = image_url(i).unwrap_or_default();
            let _ = writeln!(out, "{}<img{} src=\"{}\" alt=\"{}\">", pad, attrs, esc(&src), esc(e.alt.as_deref().unwrap_or("")));
        }
        Tag::Input => {
            let _ = writeln!(out, "{}<input{} type=\"text\" value=\"{}\">", pad, attrs, esc(&style::text_content(s, i)));
        }
        Tag::Svg => {
            let _ = writeln!(out, "{}<svg{} {}>{}</svg>", pad, attrs, icon_attrs(s, i), icon_svg(s, i));
        }
        Tag::Shape => {
            let svg = super::shape::build(e, n.rect.w, n.rect.h, &format!("s{}", i), false, &an.theme);
            let _ = writeln!(out, "{}<svg{} viewBox=\"0 0 {} {}\" overflow=\"visible\" aria-hidden=\"true\">", pad, attrs, num(n.rect.w), num(n.rect.h));
            out.push_str(&svg.inner(&format!("{}  ", pad)));
            let _ = writeln!(out, "{}</svg>", pad);
        }
        Tag::P | Tag::Span | Tag::H(_) => {
            let _ = writeln!(out, "{}<{}{}>{}</{}>", pad, tag.name(), attrs, text_html(e, &an.theme), tag.name());
        }
        _ => {
            if n.children.is_empty() {
                let _ = writeln!(out, "{}<{}{}></{}>", pad, tag.name(), attrs, tag.name());
            } else {
                let _ = writeln!(out, "{}<{}{}>", pad, tag.name(), attrs);
                for &c in &n.children {
                    walk(s, an, c, depth + 1, annotate, image_url, out);
                }
                let _ = writeln!(out, "{}</{}>", pad, tag.name());
            }
        }
    }
}

fn page(title: &str, head: &str, body: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{}</title>\n{}</head>\n<body>\n{}</body>\n</html>\n",
        esc(title),
        head,
        body
    )
}

pub fn folder_name(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    let s = s.trim_matches('-').to_string();
    if s.is_empty() {
        "screen".into()
    } else {
        s
    }
}

pub fn folders(scenes: &[&Scene]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for s in scenes {
        let b = folder_name(&s.name);
        let mut k = b.clone();
        let mut n = 2;
        while out.iter().any(|x| x.eq_ignore_ascii_case(&k)) {
            k = format!("{}-{}", b, n);
            n += 1;
        }
        out.push(k);
    }
    out
}

fn css_name(s: &Scene) -> String {
    format!("{}.css", slug_or(&s.name))
}

pub fn screen_page(input: &Input, s: &Scene, theme: &Theme, assets: &Assets, annotate: bool, inline: bool) -> (String, String) {
    let an = analyze(s, theme, &input.loaded.doc);
    if inline {
        let mut t = theme.clone();
        t.urls = assets.data_urls();
        let an = analyze(s, &t, &input.loaded.doc);
        let faces = assets.font_faces(&|f| format!("data:font/ttf;base64,{}", b64_encode(f.bytes)));
        let image_url = |i: usize| assets.data_url_for(s, i);
        let b = body(s, &an, annotate, &image_url);
        let head = format!("<style>\n{}{}</style>\n", base_css(&t, &faces), rules(&an));
        return (page(&s.name, &head, &b), String::new());
    }
    let image_url = |i: usize| assets.path_for(s, i);
    let b = body(s, &an, annotate, &image_url);
    let head = format!("<link rel=\"stylesheet\" href=\"base.css\">\n<link rel=\"stylesheet\" href=\"{}\">\n", css_name(s));
    (page(&s.name, &head, &b), rules(&an))
}

pub fn files(input: &Input, mut theme: Theme, opts: &Options) -> Vec<File> {
    let assets = assets::collect(input);
    theme.urls = assets.urls("");
    let names = folders(&input.scenes);
    let faces = assets.font_faces(&|f| f.file.clone());
    let mut out = Vec::new();
    let mut links = String::new();
    for (s, dir) in input.scenes.iter().zip(&names) {
        let (html, css) = screen_page(input, s, &theme, &assets, opts.annotate, opts.inline_assets);
        out.push(File::text(format!("{}/index.html", dir), html));
        if !opts.inline_assets {
            out.push(File::text(format!("{}/base.css", dir), base_css(&theme, &faces)));
            out.push(File::text(format!("{}/{}", dir, css_name(s)), css));
            out.extend(assets.font_files(&format!("{}/", dir)));
            out.extend(assets.image_files(&format!("{}/", dir)));
        }
        let _ = writeln!(links, "  <li><a href=\"{}/index.html\">{}</a></li>", esc(dir), esc(&s.name));
    }
    if input.scenes.len() > 1 {
        let body = format!("<nav class=\"screens\">\n<ul>\n{}</ul>\n</nav>\n", links);
        let head = "<style>\nbody { margin: 0; padding: 48px; font: 15px/28px system-ui, sans-serif; background: #E9E9EC; }\na { color: inherit; }\n</style>\n";
        out.push(File::text("index.html", page("Screens", head, &body)));
    }
    out
}

fn slug_or(name: &str) -> String {
    let b = slug(name);
    if b.is_empty() {
        "screen".into()
    } else {
        b
    }
}

pub fn css_files(input: &Input, mut theme: Theme) -> Vec<File> {
    let assets = assets::collect(input);
    theme.urls = assets.urls("");
    let faces = assets.font_faces(&|f| f.file.clone());
    let mut out = vec![File::text("base.css", base_css(&theme, &faces))];
    for s in &input.scenes {
        let an = analyze(s, &theme, &input.loaded.doc);
        out.push(File::text(css_name(s), rules(&an)));
    }
    out
}

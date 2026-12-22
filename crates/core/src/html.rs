use crate::image::b64_encode;
use crate::layout::Scene;
use crate::model::{Align, Dir, Fit, Justify, Kind, TextAlign};
use crate::value::{Paint, SizeSpec};
use std::fmt::Write as _;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn px(v: f32) -> String {
    format!("{}px", fmt_css(v))
}

fn fmt_css(v: f32) -> String {
    let r = (v * 1000.0).round() / 1000.0;
    if (r - r.round()).abs() < 1e-6 {
        format!("{}", r.round() as i64)
    } else {
        format!("{}", r)
    }
}

fn align_css(a: Align) -> &'static str {
    match a {
        Align::Start => "flex-start",
        Align::Center => "center",
        Align::End => "flex-end",
        Align::Stretch => "stretch",
        Align::Baseline => "baseline",
    }
}

fn grid_align_css(a: Align) -> &'static str {
    match a {
        Align::Start => "start",
        Align::Center => "center",
        Align::End => "end",
        Align::Stretch => "stretch",
        Align::Baseline => "baseline",
    }
}

fn justify_css(j: Justify) -> &'static str {
    match j {
        Justify::Start => "flex-start",
        Justify::Center => "center",
        Justify::End => "flex-end",
        Justify::Between => "space-between",
        Justify::Around => "space-around",
        Justify::Evenly => "space-evenly",
    }
}

fn paint_css(p: &Paint) -> String {
    match p {
        Paint::Solid(c) => c.css(),
        Paint::Linear { angle, stops } => {
            let s: Vec<String> = stops.iter().map(|(p, c)| format!("{} {}%", c.css(), fmt_css(p * 100.0))).collect();
            format!("linear-gradient({}deg, {})", fmt_css(*angle), s.join(", "))
        }
    }
}

fn node_css(s: &Scene, i: usize, img_src: &dyn Fn(usize) -> Option<String>) -> String {
    let n = &s.nodes[i];
    let e = &n.el;
    let parent_dir = n.parent.map(|p| s.nodes[p].el.dir);
    let is_root = i == 0;
    let mut c = String::new();
    let container = matches!(e.kind, Kind::Frame | Kind::Screen);
    if !container {
        c.push_str("display:block;");
    } else if e.dir == Dir::Stack {
        c.push_str("display:grid;grid-auto-columns:minmax(0,1fr);grid-auto-rows:minmax(0,1fr);");
        let _ = write!(c, "align-items:{};", grid_align_css(e.align));
        let ji = match e.justify {
            Justify::Center => "center",
            Justify::End => "end",
            _ => "start",
        };
        let _ = write!(c, "justify-items:{};", ji);
    } else {
        c.push_str("display:flex;");
        let _ = write!(c, "flex-direction:{};", if e.dir == Dir::Row { "row" } else { "column" });
        if e.wrap {
            c.push_str("flex-wrap:wrap;align-content:flex-start;");
        }
        let _ = write!(c, "align-items:{};justify-content:{};", align_css(e.align), justify_css(e.justify));
    }
    let main_gap = if e.gap < 0.0 && !e.wrap { 0.0 } else { e.gap };
    let cross_gap = e.row_gap.unwrap_or(e.gap).max(0.0);
    let (rg, cg) = if e.dir == Dir::Row { (cross_gap, main_gap) } else { (main_gap, cross_gap) };
    if rg != 0.0 || cg != 0.0 {
        let _ = write!(c, "row-gap:{};column-gap:{};", px(rg), px(cg));
    }
    if e.pad.iter().any(|v| *v != 0.0) {
        let _ = write!(c, "padding:{} {} {} {};", px(e.pad[0]), px(e.pad[1]), px(e.pad[2]), px(e.pad[3]));
    }
    let size_css = |sz: SizeSpec| -> Option<String> {
        match sz {
            SizeSpec::Fixed(v) => Some(px(v)),
            SizeSpec::Percent(p) => Some(format!("{}%", fmt_css(p * 100.0))),
            _ => None,
        }
    };
    let mut width = size_css(e.w);
    let mut height = size_css(e.h);
    if is_root {
        width = Some(px(s.w));
        height = if matches!(e.h, SizeSpec::Fixed(_)) { Some(px(s.h)) } else { None };
    }
    let _ = write!(c, "position:{};", if e.abs && !is_root { "absolute" } else { "relative" });
    let mut flex = "0 0 auto".to_string();
    let mut min_w: Option<f32> = e.minw;
    let mut min_h: Option<f32> = e.minh;
    let mut align_self: Option<&str> = e.self_align.map(align_css);
    let mut justify_self: Option<&str> = None;
    if !is_root {
        if e.abs {
            let mut l = e.x.map(px);
            let mut r = e.right.map(px);
            let mut t = e.y.map(px);
            let mut b = e.bottom.map(px);
            if e.w == SizeSpec::Fill {
                l = Some(px(e.x.unwrap_or(0.0)));
                r = Some(px(e.right.unwrap_or(0.0)));
            }
            if e.h == SizeSpec::Fill {
                t = Some(px(e.y.unwrap_or(0.0)));
                b = Some(px(e.bottom.unwrap_or(0.0)));
            }
            if l.is_none() && r.is_none() {
                l = Some("0px".into());
            }
            if t.is_none() && b.is_none() {
                t = Some("0px".into());
            }
            for (k, v) in [("left", l), ("right", r), ("top", t), ("bottom", b)] {
                if let Some(v) = v {
                    let _ = write!(c, "{}:{};", k, v);
                }
            }
        } else {
            match parent_dir {
                Some(Dir::Stack) => {
                    c.push_str("grid-area:1/1;");
                    if e.w == SizeSpec::Fill {
                        justify_self = Some("stretch");
                        min_w = Some(e.minw.unwrap_or(0.0));
                    }
                    if e.h == SizeSpec::Fill {
                        align_self = Some("stretch");
                        min_h = Some(e.minh.unwrap_or(0.0));
                    }
                }
                Some(dir) => {
                    let row = dir == Dir::Row;
                    if let Some(p) = n.parent {
                        let pe = &s.nodes[p].el;
                        let first = s.nodes[p].children.iter().copied().find(|&k| !s.nodes[k].el.abs);
                        if pe.gap < 0.0 && !pe.wrap && first != Some(i) {
                            let _ = write!(c, "{}:{};", if row { "margin-left" } else { "margin-top" }, px(pe.gap));
                        }
                    }
                    let (main, cross) = if row { (e.w, e.h) } else { (e.h, e.w) };
                    let grow = match (main, e.grow) {
                        (_, Some(g)) if g > 0.0 => Some(g),
                        (SizeSpec::Fill, _) => Some(1.0),
                        _ => None,
                    };
                    if let Some(g) = grow {
                        flex = format!("{} 1 0px", fmt_css(g));
                        if row {
                            width = None;
                            min_w = Some(e.minw.unwrap_or(0.0));
                        } else {
                            height = None;
                            min_h = Some(e.minh.unwrap_or(0.0));
                        }
                    }
                    if cross == SizeSpec::Fill {
                        align_self = Some("stretch");
                        if row {
                            height = None;
                        } else {
                            width = None;
                        }
                    }
                }
                None => {}
            }
        }
        let _ = write!(c, "flex:{};", flex);
    }
    if let Some(a) = align_self {
        let _ = write!(c, "align-self:{};", if parent_dir == Some(Dir::Stack) { a.trim_start_matches("flex-") } else { a });
    }
    if let Some(j) = justify_self {
        let _ = write!(c, "justify-self:{};", j);
    }
    let mut aspect = e.aspect;
    if e.kind == Kind::Image {
        let (iw, ih) = n.image.as_ref().map(|im| (im.w as f32, im.h as f32)).unwrap_or((100.0, 100.0));
        if aspect.is_none() && crate::layout::image_keeps_aspect(e) {
            aspect = Some(if ih > 0.0 { iw / ih } else { 1.0 });
        }
        if width.is_none() && height.is_none() && e.w == SizeSpec::Hug && e.h == SizeSpec::Hug {
            width = Some(px(iw));
            height = Some(px(ih));
        }
    }
    if let Some(w) = width {
        let _ = write!(c, "width:{};", w);
    }
    if let Some(h) = height {
        let _ = write!(c, "height:{};", h);
    }
    if let Some(a) = aspect {
        let _ = write!(c, "aspect-ratio:{};", fmt_css(a));
    }
    if let Some(v) = min_w {
        let _ = write!(c, "min-width:{};", px(v));
    }
    if let Some(v) = min_h {
        let _ = write!(c, "min-height:{};", px(v));
    }
    if let Some(v) = e.maxw {
        let _ = write!(c, "max-width:{};", px(v));
    }
    if let Some(v) = e.maxh {
        let _ = write!(c, "max-height:{};", px(v));
    }
    if e.clip {
        c.push_str("overflow:hidden;");
    }
    if let Some(f) = &e.fill {
        let _ = write!(c, "background:{};", paint_css(f));
    }
    if e.radius.iter().any(|v| *v > 0.0) {
        let _ = write!(c, "border-radius:{} {} {} {};", px(e.radius[0]), px(e.radius[1]), px(e.radius[2]), px(e.radius[3]));
    }
    let mut shadows: Vec<String> = e.shadows.iter().map(|sh| format!("{} {} {} {} {}", px(sh.x), px(sh.y), px(sh.blur), px(sh.spread), sh.color.css())).collect();
    if let Some((w, col)) = e.stroke {
        shadows.push(format!("inset 0 0 0 {} {}", px(w), col.css()));
    }
    if !shadows.is_empty() {
        let _ = write!(c, "box-shadow:{};", shadows.join(","));
    }
    if e.opacity < 1.0 {
        let _ = write!(c, "opacity:{};", fmt_css(e.opacity));
    }
    if !e.visible {
        c.push_str("visibility:hidden;");
    }
    if e.kind == Kind::Text {
        let lh = e.effective_line_height();
        let _ = write!(
            c,
            "font-family:MLInter;font-size:{};font-weight:{};line-height:{};color:{};white-space:{};text-align:{};",
            px(e.font_size),
            e.weight.round(),
            px(lh),
            e.color.css(),
            if e.text_wraps() { "pre-wrap" } else { "pre" },
            match e.text_align {
                TextAlign::Left => "left",
                TextAlign::Center => "center",
                TextAlign::Right => "right",
            }
        );
        if e.tracking != 0.0 {
            let _ = write!(c, "letter-spacing:{};", px(e.tracking));
        }
        if e.upper {
            c.push_str("text-transform:uppercase;");
        }
        if e.underline || e.strike {
            let _ = write!(c, "text-decoration:{};", if e.underline { "underline" } else { "line-through" });
        }
        if let (Some(ml), true) = (e.max_lines, e.text_wraps()) {
            let _ = write!(c, "display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:{};overflow:hidden;", ml);
        }
    }
    if e.kind == Kind::Image {
        if let Some(src) = img_src(i) {
            let _ = write!(
                c,
                "background-image:url(\"{}\");background-size:{};background-position:center;background-repeat:no-repeat;",
                src,
                match e.fit {
                    Fit::Cover => "cover",
                    Fit::Contain => "contain",
                    Fit::Fill => "100% 100%",
                }
            );
        } else {
            c.push_str("background:#E5E7EB;");
        }
    }
    c
}

pub fn export(s: &Scene, font_url: &str, embed_images: bool) -> String {
    let embedded;
    let font_url = if font_url == "embed" {
        embedded = format!("data:font/ttf;base64,{}", b64_encode(crate::text::FONT_DATA));
        embedded.as_str()
    } else {
        font_url
    };
    let img_src = |i: usize| -> Option<String> {
        let n = &s.nodes[i];
        if embed_images {
            n.image.as_ref().and_then(|im| im.png.as_ref()).map(|png| format!("data:image/png;base64,{}", b64_encode(png)))
        } else {
            n.el.src.clone()
        }
    };
    let mut out = String::new();
    let _ = write!(
        out,
        "<!doctype html>\n<html><head><meta charset=\"utf-8\"><title>{}</title><style>\n@font-face{{font-family:MLInter;src:url(\"{}\") format(\"truetype\");font-weight:100 900;font-style:normal;font-display:block}}\n*{{box-sizing:border-box;margin:0;padding:0}}\nhtml,body{{background:#d4d4d8}}\nbody{{padding:0}}\n[data-p]{{min-width:auto;min-height:auto;font-kerning:normal;-webkit-font-smoothing:antialiased}}\n</style></head><body>\n",
        esc(&s.name),
        font_url
    );
    fn walk(s: &Scene, i: usize, depth: usize, out: &mut String, img_src: &dyn Fn(usize) -> Option<String>) {
        let n = &s.nodes[i];
        let css = node_css(s, i, img_src);
        for _ in 0..depth {
            out.push(' ');
        }
        let _ = write!(out, "<div data-p=\"{}\" data-k=\"{}\" style=\"{}\">", esc(&n.path), n.el.kind.as_str(), esc(&css));
        match n.el.kind {
            Kind::Text => {
                let t = n.el.text.clone().unwrap_or_default();
                out.push_str(&esc(&t));
            }
            Kind::Icon => {
                if let Some(icon) = crate::icons::lookup(n.el.icon.as_deref().unwrap_or("")) {
                    let _ = write!(
                        out,
                        "<svg width=\"100%\" height=\"100%\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\" style=\"display:block\">{}</svg>",
                        n.el.color.css(),
                        fmt_css(n.el.icon_stroke),
                        icon.svg
                    );
                }
            }
            _ => {
                if !n.children.is_empty() {
                    out.push('\n');
                    for &c in &n.children {
                        walk(s, c, depth + 1, out, img_src);
                    }
                    for _ in 0..depth {
                        out.push(' ');
                    }
                }
            }
        }
        out.push_str("</div>\n");
    }
    walk(s, 0, 0, &mut out, &img_src);
    out.push_str("</body></html>\n");
    out
}

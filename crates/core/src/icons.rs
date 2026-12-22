use std::collections::HashMap;
use std::sync::OnceLock;
use tiny_skia::{Path, PathBuilder};

static DATA: &str = include_str!("../../../assets/icons/lucide.txt");

pub struct Icon {
    pub name: String,
    pub path: Path,
    pub svg: String,
}

struct Set {
    icons: HashMap<String, Icon>,
    aliases: HashMap<String, String>,
}

fn nums(s: &str) -> Vec<f32> {
    s.split(|c: char| c.is_whitespace() || c == ',').filter(|p| !p.is_empty()).filter_map(|p| p.parse().ok()).collect()
}

fn push_svg_path(pb: &mut PathBuilder, d: &str) {
    use svgtypes::SimplePathSegment as S;
    for seg in svgtypes::SimplifyingPathParser::from(d).flatten() {
        match seg {
            S::MoveTo { x, y } => pb.move_to(x as f32, y as f32),
            S::LineTo { x, y } => pb.line_to(x as f32, y as f32),
            S::CurveTo { x1, y1, x2, y2, x, y } => pb.cubic_to(x1 as f32, y1 as f32, x2 as f32, y2 as f32, x as f32, y as f32),
            S::Quadratic { x1, y1, x, y } => pb.quad_to(x1 as f32, y1 as f32, x as f32, y as f32),
            S::ClosePath => pb.close(),
        }
    }
}

fn round_rect(pb: &mut PathBuilder, x: f32, y: f32, w: f32, h: f32, rx: f32, ry: f32) {
    let rx = rx.min(w / 2.0);
    let ry = ry.min(h / 2.0);
    if rx <= 0.0 || ry <= 0.0 {
        if let Some(r) = tiny_skia::Rect::from_xywh(x, y, w, h) {
            pb.push_rect(r);
        }
        return;
    }
    let k = 0.552_284_8;
    pb.move_to(x + rx, y);
    pb.line_to(x + w - rx, y);
    pb.cubic_to(x + w - rx + rx * k, y, x + w, y + ry - ry * k, x + w, y + ry);
    pb.line_to(x + w, y + h - ry);
    pb.cubic_to(x + w, y + h - ry + ry * k, x + w - rx + rx * k, y + h, x + w - rx, y + h);
    pb.line_to(x + rx, y + h);
    pb.cubic_to(x + rx - rx * k, y + h, x, y + h - ry + ry * k, x, y + h - ry);
    pb.line_to(x, y + ry);
    pb.cubic_to(x, y + ry - ry * k, x + rx - rx * k, y, x + rx, y);
    pb.close();
}

fn parse_icon(name: &str, body: &str) -> Option<Icon> {
    let mut pb = PathBuilder::new();
    let mut svg = String::new();
    for part in body.split(';') {
        let (tag, rest) = part.split_at(1);
        let rest = rest.trim();
        match tag {
            "P" => {
                push_svg_path(&mut pb, rest);
                svg.push_str(&format!("<path d=\"{}\"/>", rest));
            }
            "C" => {
                let v = nums(rest);
                if v.len() >= 3 {
                    if let Some(r) = tiny_skia::Rect::from_xywh(v[0] - v[2], v[1] - v[2], v[2] * 2.0, v[2] * 2.0) {
                        pb.push_oval(r);
                    }
                    svg.push_str(&format!("<circle cx=\"{}\" cy=\"{}\" r=\"{}\"/>", v[0], v[1], v[2]));
                }
            }
            "E" => {
                let v = nums(rest);
                if v.len() >= 4 {
                    if let Some(r) = tiny_skia::Rect::from_xywh(v[0] - v[2], v[1] - v[3], v[2] * 2.0, v[3] * 2.0) {
                        pb.push_oval(r);
                    }
                    svg.push_str(&format!("<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\"/>", v[0], v[1], v[2], v[3]));
                }
            }
            "R" => {
                let v = nums(rest);
                if v.len() >= 6 {
                    round_rect(&mut pb, v[0], v[1], v[2], v[3], v[4], v[5]);
                    svg.push_str(&format!(
                        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" ry=\"{}\"/>",
                        v[0], v[1], v[2], v[3], v[4], v[5]
                    ));
                }
            }
            "L" => {
                let v = nums(rest);
                if v.len() >= 4 {
                    pb.move_to(v[0], v[1]);
                    pb.line_to(v[2], v[3]);
                    svg.push_str(&format!("<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/>", v[0], v[1], v[2], v[3]));
                }
            }
            "Y" | "G" => {
                let v = nums(rest);
                for (i, p) in v.chunks(2).enumerate() {
                    if p.len() < 2 {
                        break;
                    }
                    if i == 0 {
                        pb.move_to(p[0], p[1]);
                    } else {
                        pb.line_to(p[0], p[1]);
                    }
                }
                if tag == "G" {
                    pb.close();
                    svg.push_str(&format!("<polygon points=\"{}\"/>", rest));
                } else {
                    svg.push_str(&format!("<polyline points=\"{}\"/>", rest));
                }
            }
            _ => {}
        }
    }
    let path = pb.finish()?;
    Some(Icon { name: name.to_string(), path, svg })
}

fn set() -> &'static Set {
    static SET: OnceLock<Set> = OnceLock::new();
    SET.get_or_init(|| {
        let mut icons = HashMap::new();
        let mut aliases = HashMap::new();
        for line in DATA.lines() {
            let Some((name, body)) = line.split_once('\t') else { continue };
            if let Some(alias) = name.strip_prefix('=') {
                aliases.insert(alias.to_string(), body.to_string());
                continue;
            }
            if let Some(icon) = parse_icon(name, body) {
                icons.insert(name.to_string(), icon);
            }
        }
        Set { icons, aliases }
    })
}

pub fn lookup(name: &str) -> Option<&'static Icon> {
    let s = set();
    let key = name.trim().to_ascii_lowercase().replace('_', "-");
    let key = key.strip_prefix("lucide:").unwrap_or(&key).to_string();
    if let Some(i) = s.icons.get(&key) {
        return Some(i);
    }
    s.aliases.get(&key).and_then(|a| s.icons.get(a))
}

pub fn names() -> Vec<String> {
    let s = set();
    let mut v: Vec<String> = s.icons.keys().cloned().collect();
    v.sort();
    v
}

pub fn aliases() -> Vec<(String, String)> {
    let s = set();
    let mut v: Vec<(String, String)> = s.aliases.iter().map(|(a, b)| (a.clone(), b.clone())).collect();
    v.sort();
    v
}

pub fn suggest(name: &str) -> String {
    let key = name.to_ascii_lowercase();
    let mut best: Vec<String> = names()
        .into_iter()
        .filter(|n| {
            !key.is_empty() && (n.contains(&key) || key.contains(n.as_str()) || n.split('-').any(|p| key.split('-').any(|q| q == p && q.len() > 2)))
        })
        .take(5)
        .collect();
    best.sort();
    if best.is_empty() {
        String::new()
    } else {
        format!("; close matches: {}", best.join(", "))
    }
}

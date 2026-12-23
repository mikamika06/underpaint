use crate::layout::Scene;
use crate::value::{parse_color, parse_num, Color};

#[derive(Default)]
pub struct Context<'a> {
    pub spacing: Vec<(String, f32)>,
    pub radii: Vec<(String, f32)>,
    pub type_sizes: Vec<(String, f32)>,
    pub colors: Vec<(String, Color)>,
    pub responsive: Option<(f32, f32)>,
    pub target_set: bool,
    pub relayout: Option<&'a dyn Fn(f32) -> Option<Scene>>,
    pub token_defects: Vec<super::Defect>,
}

fn starts_any(name: &str, prefixes: &[&str]) -> bool {
    prefixes.iter().any(|p| name == *p || name.starts_with(&format!("{}.", p)) || name.starts_with(&format!("{}-", p)) || name.starts_with(&format!("{}_", p)))
}

fn letter_digits(name: &str, letters: &[&str]) -> bool {
    letters.iter().any(|l| name.strip_prefix(l).map(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit())).unwrap_or(false))
}

pub fn token_kind(name: &str, value: &str) -> Option<&'static str> {
    let n = name.trim_start_matches('$').to_ascii_lowercase();
    let v = value.trim();
    if v.contains('/') {
        let first = v.split('/').next().unwrap_or("");
        if parse_num(first).is_ok() {
            return Some("type");
        }
    }
    let numeric = parse_num(v).is_ok();
    if numeric {
        if starts_any(&n, &["radius", "radii", "rounded", "corner", "r", "round"]) || letter_digits(&n, &["r", "radius"]) {
            return Some("radius");
        }
        if starts_any(&n, &["space", "spacing", "gap", "pad", "padding", "inset", "gutter", "sp", "s", "size.space"]) || letter_digits(&n, &["s", "sp", "space"]) {
            return Some("spacing");
        }
        if starts_any(&n, &["text", "font", "fs", "type", "fontsize", "font-size"]) {
            return Some("type");
        }
        return None;
    }
    if parse_color(v).is_ok() {
        return Some("color");
    }
    None
}

pub fn parse_range(v: &str) -> Option<(f32, f32)> {
    let v = v.trim();
    let (a, b) = v.split_once("..").or_else(|| v.split_once('-'))?;
    let (a, b) = (parse_num(a).ok()?, parse_num(b).ok()?);
    if a > 0.0 && b > a {
        Some((a, b))
    } else {
        None
    }
}

impl<'a> Context<'a> {
    pub fn new(tokens: &[(String, String)], screen_props: &[(String, String)]) -> Context<'a> {
        let mut c = Context::default();
        for (k, v) in tokens {
            let name = k.trim_start_matches('$').to_string();
            match token_kind(&name, v) {
                Some("type") => {
                    if let Ok(n) = parse_num(v.split('/').next().unwrap_or("")) {
                        c.type_sizes.push((name, n));
                    }
                }
                Some("spacing") => c.spacing.push((name, parse_num(v).unwrap_or(0.0))),
                Some("radius") => c.radii.push((name, parse_num(v).unwrap_or(0.0))),
                Some("color") => {
                    if let Ok(col) = parse_color(v) {
                        c.colors.push((name, col));
                    }
                }
                _ => {}
            }
        }
        for (k, v) in screen_props {
            match k.as_str() {
                "responsive" => c.responsive = parse_range(v),
                "target" => c.target_set = true,
                _ => {}
            }
        }
        c
    }

    pub fn with_relayout(mut self, f: &'a dyn Fn(f32) -> Option<Scene>) -> Context<'a> {
        self.relayout = Some(f);
        self
    }
}

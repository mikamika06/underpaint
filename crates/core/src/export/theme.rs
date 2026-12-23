use super::names::slug;
use std::cell::RefCell;
use std::rc::Rc;
use crate::ast::Doc;
use crate::value::{parse_color, parse_num, parse_shadows, parse_type_style, Color, Shadow};

#[derive(Clone, Debug, PartialEq)]
pub struct TextToken {
    pub name: String,
    pub size: f32,
    pub lh: Option<f32>,
    pub weight: Option<f32>,
}

#[derive(Clone, Debug, Default)]
pub struct Theme {
    pub colors: Vec<(String, Color)>,
    pub radii: Vec<(String, f32)>,
    pub spacing: Vec<(String, f32)>,
    pub text: Vec<TextToken>,
    pub shadows: Vec<(String, Vec<Shadow>)>,
    pub modes: Vec<String>,
    pub mode_colors: Vec<Vec<(String, Color)>>,
    pub urls: Vec<(String, String)>,
    pub pins: Rc<RefCell<Vec<Pin>>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pin {
    base: [u8; 4],
    token: Option<usize>,
    varies: bool,
}

const PIN_STEP: f32 = 0.0005;
const PIN_MAX: usize = 900;

fn bytes(c: Color) -> [u8; 4] {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    [q(c.r), q(c.g), q(c.b), q(c.a)]
}

fn resolve_value(tokens: &[(String, String)], v: &str, depth: usize) -> String {
    if depth > 8 || !v.contains('$') {
        return v.to_string();
    }
    let mut out = String::new();
    let chars: Vec<char> = v.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '$' {
            let mut j = i + 1;
            while j < chars.len() && (chars[j].is_alphanumeric() || matches!(chars[j], '_' | '-' | '.')) {
                j += 1;
            }
            let mut name: String = chars[i + 1..j].iter().collect();
            while name.ends_with('.') {
                name.pop();
                j -= 1;
            }
            match tokens.iter().rev().find(|(k, _)| *k == name) {
                Some((_, tv)) => out.push_str(&resolve_value(tokens, tv, depth + 1)),
                None => {
                    out.push('$');
                    out.push_str(&name);
                }
            }
            i = j;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

fn strip_group<'a>(name: &'a str, groups: &[&str]) -> Option<&'a str> {
    for g in groups {
        if name == *g {
            return Some("");
        }
        for sep in [".", "-", "_"] {
            if let Some(rest) = name.strip_prefix(&format!("{}{}", g, sep)) {
                return Some(rest);
            }
        }
    }
    None
}

fn same_color(a: Color, b: Color) -> bool {
    bytes(a) == bytes(b)
}

impl Theme {
    pub fn from_doc(doc: &Doc) -> Theme {
        let mut t = Theme::from_tokens(&token_list(doc, 0));
        t.modes = doc.tokens.modes.clone();
        for m in 0..t.modes.len() {
            let mt = Theme::from_tokens(&token_list(doc, m));
            t.mode_colors.push(mt.colors);
        }
        t
    }

    pub fn for_mode(&self, m: usize) -> Theme {
        let mut t = self.clone();
        if let Some(c) = self.mode_colors.get(m) {
            t.colors = c.clone();
        }
        t
    }

    pub fn mode_class(&self, m: usize) -> Option<String> {
        self.modes.get(m).map(|n| format!("mode-{}", slug(n)))
    }

    pub fn url(&self, src: &str) -> String {
        self.urls.iter().find(|(s, _)| s == src).map(|(_, u)| u.clone()).unwrap_or_else(|| src.to_string())
    }

    fn from_tokens(tokens: &[(String, String)]) -> Theme {
        let mut t = Theme::default();
        for (idx, (name, raw)) in tokens.iter().enumerate() {
            if tokens[idx + 1..].iter().any(|(k, _)| k == name) {
                continue;
            }
            let v = resolve_value(tokens, raw, 0);
            let v = v.trim();
            let lname = name.to_ascii_lowercase();
            if let Some(rest) = strip_group(&lname, &["radius", "radii", "rounded", "corner"]) {
                if let Ok(n) = parse_num(v) {
                    let key = if rest.is_empty() { "default".to_string() } else { slug(rest) };
                    t.radii.push((key, n));
                    continue;
                }
            }
            if let Some(rest) = strip_group(&lname, &["shadow", "shadows", "elevation"]) {
                if let Ok(s) = parse_shadows(v) {
                    if !s.is_empty() {
                        let key = if rest.is_empty() { "default".to_string() } else { slug(rest) };
                        t.shadows.push((key, s));
                        continue;
                    }
                }
            }
            if let Some(rest) = strip_group(&lname, &["space", "spacing", "gap", "size"]) {
                if let Ok(n) = parse_num(v) {
                    let key = if rest.is_empty() { "default".to_string() } else { slug(rest) };
                    t.spacing.push((key, n));
                    continue;
                }
            }
            if parse_num(v).is_err() {
                if let Ok(c) = parse_color(v) {
                    t.colors.push((slug(name), c));
                    continue;
                }
            }
            if v.contains('/') {
                if let Ok(ts) = parse_type_style(v) {
                    if let Some(size) = ts.size {
                        t.text.push(TextToken { name: slug(name), size, lh: ts.line_height, weight: ts.weight });
                        continue;
                    }
                }
            }
            if let Ok(s) = parse_shadows(v) {
                if s.len() == 1 && v.matches(',').count() >= 2 {
                    t.shadows.push((slug(name), s));
                }
            }
        }
        t
    }

    pub fn color(&self, c: Color) -> Option<&str> {
        match self.pinned(c) {
            Some(p) => p.token.and_then(|i| self.colors.get(i)).map(|(n, _)| n.as_str()),
            None => self.colors.iter().find(|(_, v)| same_color(*v, c)).map(|(n, _)| n.as_str()),
        }
    }

    pub fn varies(&self, c: Color) -> bool {
        self.pinned(c).map(|p| p.varies).unwrap_or(false)
    }

    pub fn vary(&self, c: Color) -> Option<(&str, f32)> {
        let p = self.tagged(c).filter(|p| p.varies && p.base[..3] == bytes(c)[..3])?;
        let name = self.colors.get(p.token?)?.0.as_str();
        let alpha = if bytes(c) == p.base {
            1.0
        } else if p.base[3] == 0 {
            return None;
        } else {
            c.a * 255.0 / p.base[3] as f32
        };
        (alpha <= 1.001).then_some((name, alpha.min(1.0)))
    }

    fn pinned(&self, c: Color) -> Option<Pin> {
        self.tagged(c).filter(|p| p.base == bytes(c))
    }

    fn tagged(&self, c: Color) -> Option<Pin> {
        let x = c.r * 255.0;
        let d = (x - x.round()).abs();
        let k = (d / PIN_STEP).round();
        if k < 1.0 || (d - k * PIN_STEP).abs() > PIN_STEP / 4.0 {
            return None;
        }
        self.pins.borrow().get(k as usize - 1).copied()
    }

    pub fn pin(&mut self, values: &[Color], only: Option<usize>, synth: bool) -> Option<Color> {
        let base = *values.first()?;
        let modes: Vec<usize> = match only {
            Some(m) => vec![m],
            None => (0..values.len()).collect(),
        };
        let varies = modes.iter().any(|&m| values.get(m).map(|v| !same_color(*v, values[modes[0]])).unwrap_or(false));
        let matches = |name: &str, m: usize| {
            let v = self.mode_colors.get(m).and_then(|list| list.iter().find(|(n, _)| n == name));
            matches!((v, values.get(m)), (Some((_, a)), Some(b)) if same_color(*a, *b))
        };
        let mut token = self.colors.iter().position(|(n, _)| modes.iter().all(|&m| matches(n, m)));
        if token.is_none() && varies && synth {
            let mut k = 1;
            while self.colors.iter().any(|(n, _)| *n == format!("mix-{}", k)) {
                k += 1;
            }
            let name = format!("mix-{}", k);
            for (m, list) in self.mode_colors.iter_mut().enumerate() {
                list.push((name.clone(), values.get(m).copied().unwrap_or(base)));
            }
            token = Some(self.colors.len());
            self.colors.push((name, base));
        }
        let pin = Pin { base: bytes(base), token, varies };
        let found = self.pins.borrow().iter().position(|p| *p == pin);
        let k = match found {
            Some(k) => k,
            None => {
                let mut pins = self.pins.borrow_mut();
                if pins.len() >= PIN_MAX {
                    return None;
                }
                pins.push(pin);
                pins.len() - 1
            }
        };
        let q = (base.r.clamp(0.0, 1.0) * 255.0).round();
        let d = (k + 1) as f32 * PIN_STEP;
        let r = if q >= 128.0 { (q - d) / 255.0 } else { (q + d) / 255.0 };
        Some(Color { r, ..base })
    }

    pub fn radius(&self, v: f32) -> Option<&str> {
        self.radii.iter().find(|(_, r)| (r - v).abs() < 0.01).map(|(n, _)| n.as_str())
    }

    pub fn shadow(&self, s: &[Shadow]) -> Option<&str> {
        self.shadows
            .iter()
            .find(|(_, v)| {
                v.len() == s.len()
                    && s.iter().all(|b| !self.varies(b.color))
                    && v.iter().zip(s).all(|(a, b)| {
                        (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01 && (a.blur - b.blur).abs() < 0.01 && (a.spread - b.spread).abs() < 0.01 && same_color(a.color, b.color)
                    })
            })
            .map(|(n, _)| n.as_str())
    }

    pub fn text_style(&self, size: f32, lh: f32, weight: f32) -> Option<&TextToken> {
        self.text.iter().find(|t| {
            (t.size - size).abs() < 0.01
                && t.lh.map(|l| (resolve_lh(l, t.size) - lh).abs() < 0.01).unwrap_or(false)
                && t.weight.map(|w| (w - weight).abs() < 0.5).unwrap_or(true)
        })
    }

    pub fn is_empty(&self) -> bool {
        self.colors.is_empty() && self.radii.is_empty() && self.text.is_empty() && self.shadows.is_empty() && self.spacing.is_empty()
    }
}

fn token_list(doc: &Doc, mode: usize) -> Vec<(String, String)> {
    doc.tokens
        .items
        .iter()
        .filter_map(|t| t.values.get(mode).or(t.values.first()).map(|v| (t.name.clone(), v.clone())))
        .collect()
}

pub fn is_plain(c: Color) -> bool {
    same_color(c, Color::WHITE) || same_color(c, Color::BLACK)
}

pub fn resolve_lh(lh: f32, size: f32) -> f32 {
    if lh > 0.0 && lh <= 4.0 {
        (lh * size).round()
    } else {
        lh
    }
}

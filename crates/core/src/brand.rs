use crate::ast::{fmt_num, Doc, Node, Style, TokenItem, Tokens};
use crate::value::{parse_color, parse_num, Color};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub const PAIRS: &[(&str, &str, f32)] = &[
    ("ink", "bg", 4.5),
    ("ink", "surface", 4.5),
    ("ink", "surface2", 4.5),
    ("ink", "accent.soft", 4.5),
    ("muted", "bg", 4.5),
    ("muted", "surface", 4.5),
    ("muted", "surface2", 4.5),
    ("muted", "accent.soft", 4.5),
    ("subtle", "surface", 4.5),
    ("link", "bg", 4.5),
    ("link", "surface", 4.5),
    ("accent.ink", "accent.soft", 4.5),
    ("accent.ink", "bg", 4.5),
    ("accent.ink", "surface", 4.5),
    ("onAccent", "accent", 4.5),
    ("accent", "bg", 3.0),
    ("accent", "surface", 3.0),
    ("success", "success.soft", 4.5),
    ("warning", "warning.soft", 4.5),
    ("danger", "danger.soft", 4.5),
    ("onInverse", "inverse", 4.5),
];

const ORDER: &[&str] = &[
    "bg",
    "surface",
    "surface2",
    "surface3",
    "accent.soft",
    "success.soft",
    "warning.soft",
    "danger.soft",
    "inverse",
    "accent",
    "accent.ink",
    "onAccent",
    "ink",
    "muted",
    "subtle",
    "link",
    "success",
    "warning",
    "danger",
    "onInverse",
];

const NEUTRAL: &[&str] = &[
    "bg",
    "surface",
    "surface2",
    "surface3",
    "ink",
    "muted",
    "subtle",
    "line",
    "line2",
    "inverse",
    "onInverse",
    "scrim",
    "glass",
    "success",
    "warning",
    "danger",
    "success.soft",
    "warning.soft",
    "danger.soft",
    "success.solid",
    "warning.solid",
    "danger.solid",
];

const FAMILY: &[&str] = &["accent", "accent.soft", "accent.ink", "onAccent", "focus"];

const TINTED: &[&str] = &["bg", "surface", "surface2", "surface3", "line", "line2", "ink", "muted", "subtle"];

const TEXT_NEUTRALS: &[&str] = &["ink", "muted", "subtle"];

const RADII: &[(&str, f64)] = &[
    ("radius.xs", 6.0),
    ("radius.sm", 8.0),
    ("radius.md", 12.0),
    ("radius.lg", 16.0),
    ("radius.xl", 20.0),
    ("radius.2xl", 28.0),
    ("radius.control", 10.0),
    ("radius.card", 16.0),
    ("radius.sheet", 28.0),
];

pub const MARGIN: f32 = 0.03;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lch {
    pub l: f64,
    pub c: f64,
    pub h: f64,
}

fn to_lin(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn to_gamma(v: f64) -> f64 {
    if v <= 0.0031308 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

pub fn lch(c: Color) -> Lch {
    let (r, g, b) = (to_lin(c.r as f64), to_lin(c.g as f64), to_lin(c.b as f64));
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    let ll = 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s;
    let a = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s;
    let bb = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s;
    Lch { l: ll, c: (a * a + bb * bb).sqrt(), h: bb.atan2(a) }
}

fn lin_rgb(l: f64, c: f64, h: f64) -> [f64; 3] {
    let (a, b) = (c * h.cos(), c * h.sin());
    let l_ = l + 0.3963377774 * a + 0.2158037573 * b;
    let m_ = l - 0.1055613458 * a - 0.0638541728 * b;
    let s_ = l - 0.0894841775 * a - 1.2914855480 * b;
    let (l3, m3, s3) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    [
        4.0767416621 * l3 - 3.3077115913 * m3 + 0.2309699292 * s3,
        -1.2684380046 * l3 + 2.6097574011 * m3 - 0.3413193965 * s3,
        -0.0041960863 * l3 - 0.7034186147 * m3 + 1.7076147010 * s3,
    ]
}

fn in_gamut(v: &[f64; 3]) -> bool {
    v.iter().all(|x| *x >= -1e-4 && *x <= 1.0 + 1e-4)
}

pub fn from_lch(l: f64, c: f64, h: f64, alpha: f32) -> Color {
    let l = l.clamp(0.0, 1.0);
    let mut c = c.max(0.0);
    if !in_gamut(&lin_rgb(l, c, h)) {
        let (mut lo, mut hi) = (0.0, c);
        for _ in 0..24 {
            let mid = (lo + hi) / 2.0;
            if in_gamut(&lin_rgb(l, mid, h)) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        c = lo;
    }
    let v = lin_rgb(l, c, h);
    let q = |x: f64| (to_gamma(x.clamp(0.0, 1.0)) * 255.0).round().clamp(0.0, 255.0) as u8;
    Color::rgba8(q(v[0]), q(v[1]), q(v[2]), (alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
}

pub fn quant(c: Color) -> Color {
    let q = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color::rgba8(q(c.r), q(c.g), q(c.b), q(c.a))
}

fn same(a: Color, b: Color) -> bool {
    quant(a) == quant(b)
}

fn max_chroma(l: f64, h: f64) -> f64 {
    let (mut lo, mut hi) = (0.0, 0.5);
    for _ in 0..20 {
        let mid = (lo + hi) / 2.0;
        if in_gamut(&lin_rgb(l, mid, h)) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

fn keep_chroma(l: f64, c: f64, h: f64) -> f64 {
    let want = 0.85 * c;
    if c < 0.05 || max_chroma(l, h) >= want {
        return l;
    }
    let mut best = (max_chroma(l, h), l);
    for k in 1..=50 {
        let d = k as f64 * 0.002;
        for x in [l - d, l + d] {
            if !(0.0..=1.0).contains(&x) {
                continue;
            }
            let m = max_chroma(x, h);
            if m >= want {
                return x;
            }
            if m > best.0 {
                best = (m, x);
            }
        }
    }
    best.1
}

pub fn moved(author: Color, k0: Color, k1: Color, swing: Option<f64>) -> Color {
    let (a, p, q) = (lch(author), lch(k0), lch(k1));
    let swing = swing.filter(|s| s.abs() > 0.05).unwrap_or(-0.8);
    let neutral = p.c < 0.03 && q.c < 0.03;
    let against = (q.l - p.l) * swing < 0.0;
    let follow = ((q.l - p.l).abs() / swing.abs()).min(1.0);
    let c = if neutral { a.c } else { a.c * (q.c + 0.02) / (p.c + 0.02) };
    let l = if neutral && against && a.c >= 0.05 { a.l } else { q.l + (a.l - p.l) * (1.0 - 2.0 * follow) };
    let l = keep_chroma(l.clamp(0.0, 1.0), c, a.h);
    let alpha = if k0.a > 0.0 { (author.a * k1.a / k0.a).min(1.0) } else { author.a };
    from_lch(l, c, a.h, alpha)
}

pub fn passes(c: Color, cons: &[(Color, f32)], margin: f32) -> bool {
    cons.iter().all(|(b, need)| c.contrast(*b) >= need + margin)
}

pub fn fit(c: Color, cons: &[(Color, f32)]) -> Color {
    let c = quant(c);
    if cons.is_empty() || c.a < 0.999 || passes(c, cons, MARGIN) {
        return c;
    }
    let p = lch(c);
    let score = |x: Color| cons.iter().map(|(b, n)| x.contrast(*b) / n).fold(f32::MAX, f32::min);
    let mut best = (score(c), c);
    for step in 1..=500 {
        let d = step as f64 * 0.002;
        for l in [p.l + d, p.l - d] {
            if !(0.0..=1.0).contains(&l) {
                continue;
            }
            let x = from_lch(l, p.c, p.h, 1.0);
            if passes(x, cons, MARGIN) {
                return x;
            }
            let s = score(x);
            if s > best.0 {
                best = (s, x);
            }
        }
    }
    best.1
}

fn pick_on(bg: Color, cands: &[Color]) -> Color {
    let cons = [(bg, 4.5)];
    for c in cands {
        if passes(quant(*c), &cons, MARGIN) {
            return quant(*c);
        }
    }
    let best = cands.iter().copied().fold(Color::WHITE, |b, c| if c.contrast(bg) > b.contrast(bg) { c } else { b });
    fit(best, &cons)
}

pub fn raw_in<'a>(t: &'a Tokens, name: &str, mode: usize) -> Option<&'a str> {
    t.get(name).and_then(|it| it.values.get(mode).or(it.values.first())).map(|s| s.as_str())
}

pub fn color_in(t: &Tokens, name: &str, mode: usize) -> Option<Color> {
    let mut v = raw_in(t, name, mode)?.trim();
    for _ in 0..8 {
        match v.strip_prefix('$') {
            Some(r) => v = raw_in(t, r, mode)?.trim(),
            None => break,
        }
    }
    parse_color(v).ok()
}

fn explicit(t: &Tokens, name: &str, mode: usize) -> Option<Color> {
    let it = t.get(name)?;
    if mode > 0 && it.values.len() <= mode {
        return None;
    }
    color_in(t, name, mode)
}

fn map_mode(from: &[String], to: &[String], m: usize) -> Option<usize> {
    let name = from.get(m)?;
    to.iter().position(|x| x == name).or(if from.len() == to.len() { Some(m) } else { None })
}

fn swing(t: &Tokens, m0: usize, m1: usize) -> Option<f64> {
    Some(lch(explicit(t, "bg", m1)?).l - lch(color_in(t, "bg", m0)?).l)
}

fn constraints(name: &str, look: &dyn Fn(&str) -> Option<Color>) -> Vec<(Color, f32)> {
    let mut out = Vec::new();
    for (fg, bg, need) in PAIRS {
        let other = if *fg == name {
            bg
        } else if *bg == name {
            fg
        } else {
            continue;
        };
        if let Some(c) = look(other) {
            if c.a >= 0.999 {
                out.push((c, *need));
            }
        }
    }
    out
}

fn rank(name: &str) -> usize {
    ORDER.iter().position(|x| *x == name).unwrap_or(ORDER.len())
}

pub fn derive_missing(t: &mut Tokens, model: &Tokens, pending: &[String]) {
    if t.modes.len() < 2 || model.modes.is_empty() {
        return;
    }
    let Some(m0) = map_mode(&t.modes, &model.modes, 0) else { return };
    let mut todo: Vec<String> = Vec::new();
    for p in pending {
        if !todo.contains(p) {
            todo.push(p.clone());
        }
    }
    todo.sort_by_key(|n| rank(n));
    let mut waiting: HashSet<String> = todo.iter().cloned().collect();
    for name in todo {
        let first = t.get(&name).and_then(|i| i.values.first()).cloned();
        let author = first.as_deref().filter(|f| !f.contains('$')).and_then(|f| parse_color(f.trim()).ok());
        if let (Some(first), Some(a0)) = (first, author) {
            let mut vals = t.get(&name).map(|i| i.values.clone()).unwrap_or_default();
            let mut wrote = Vec::new();
            for m in 1..t.modes.len() {
                if vals.len() > m {
                    continue;
                }
                let Some(mi) = map_mode(&t.modes, &model.modes, m) else { continue };
                let (Some(k0), Some(k1)) = (color_in(model, &name, m0), explicit(model, &name, mi)) else { continue };
                let base = moved(a0, k0, k1, swing(model, m0, mi));
                let view: &Tokens = t;
                let cons = constraints(&name, &|o: &str| if waiting.contains(o) { None } else { color_in(view, o, m) });
                let d = fit(base, &cons);
                while vals.len() < m {
                    vals.push(first.clone());
                }
                vals.push(d.hex());
                wrote.push(m);
            }
            if !wrote.is_empty() {
                if let Some(i) = t.items.iter().rposition(|x| x.name == name) {
                    t.items[i].values = vals;
                }
                for m in wrote {
                    t.derived.push((name.clone(), m));
                }
            }
        }
        waiting.remove(&name);
    }
}

#[derive(Clone, Debug)]
pub struct PairIssue {
    pub fg: String,
    pub bg: String,
    pub mode: String,
    pub fg_color: Color,
    pub bg_color: Color,
    pub ratio: f32,
    pub need: f32,
    pub token: String,
    pub light: String,
    pub fix: Color,
    pub fix_ratio: f32,
    pub first_mode: bool,
    pub line: usize,
    pub derived: bool,
}

fn mode_name(t: &Tokens, m: usize) -> String {
    t.modes.get(m).cloned().unwrap_or_else(|| "default".into())
}

pub fn is_own(t: &Tokens, name: &str) -> bool {
    t.get(name).is_some() && !t.imported.iter().any(|x| x == name)
}

pub fn pair_issues(t: &Tokens) -> Vec<PairIssue> {
    let mut out = Vec::new();
    for m in 0..t.modes.len().max(1) {
        for (fg, bg, need) in PAIRS {
            if !is_own(t, fg) && !is_own(t, bg) {
                continue;
            }
            let (Some(f), Some(b)) = (color_in(t, fg, m), color_in(t, bg, m)) else { continue };
            if f.a < 0.999 || b.a < 0.999 {
                continue;
            }
            let r = f.contrast(b);
            if r >= *need - 0.005 {
                continue;
            }
            let (tok, mine) = if is_own(t, fg) { (*fg, f) } else { (*bg, b) };
            let cons = constraints(tok, &|o: &str| color_in(t, o, m));
            let mut fix = fit(mine, &cons);
            if !passes(fix, &[(if tok == *fg { b } else { f }, *need)], 0.0) {
                fix = fit(mine, &[(if tok == *fg { b } else { f }, *need)]);
            }
            let other = if tok == *fg { b } else { f };
            out.push(PairIssue {
                fg: fg.to_string(),
                bg: bg.to_string(),
                mode: mode_name(t, m),
                fg_color: f,
                bg_color: b,
                ratio: r,
                need: *need,
                token: tok.to_string(),
                light: raw_in(t, tok, 0).unwrap_or("").to_string(),
                fix,
                fix_ratio: fix.contrast(other),
                first_mode: m == 0,
                line: t.get(tok).map(|i| i.line).unwrap_or(0),
                derived: t.derived.iter().any(|(n, dm)| n == tok && *dm == m),
            });
        }
    }
    out
}

pub fn fix_op(p: &PairIssue) -> String {
    if p.first_mode {
        format!("{{\"op\":\"token\",\"name\":\"{}\",\"value\":\"{}\"}}", p.token, p.fix.hex())
    } else {
        format!("{{\"op\":\"token\",\"name\":\"{}\",\"value\":\"{}\",\"values\":{{\"{}\":\"{}\"}}}}", p.token, p.light, p.mode, p.fix.hex())
    }
}

fn r2(v: f32) -> String {
    let s = format!("{:.2}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn view(doc: &Doc) -> Doc {
    crate::expand_kit(doc).0.into_owned()
}

fn set_token(doc: &mut Doc, name: &str, values: Vec<String>) {
    match doc.tokens.items.iter().rposition(|t| t.name == name) {
        Some(i) => doc.tokens.items[i].values = values,
        None => doc.tokens.items.push(TokenItem { name: name.to_string(), values, ..Default::default() }),
    }
}

fn adopt_modes(doc: &mut Doc, modes: &[String]) {
    if doc.tokens.modes.is_empty() && modes.len() > 1 {
        doc.tokens.modes = modes.to_vec();
    }
}

fn ratios(t: &Tokens, names: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for m in 0..t.modes.len().max(1) {
        let mut parts = Vec::new();
        for (fg, bg, need) in PAIRS {
            if !names.iter().any(|n| n == fg || n == bg) {
                continue;
            }
            let (Some(f), Some(b)) = (color_in(t, fg, m), color_in(t, bg, m)) else { continue };
            if f.a < 0.999 || b.a < 0.999 {
                continue;
            }
            let r = f.contrast(b);
            if r >= *need - 0.005 {
                parts.push(format!("{}/{} {}", fg, bg, r2(r)));
            } else {
                parts.push(format!("{}/{} {} (under {})", fg, bg, r2(r), r2(*need)));
            }
        }
        if !parts.is_empty() {
            out.push(format!("  contrast {}: {}", mode_name(t, m), parts.join(", ")));
        }
    }
    out
}

fn value_text(v: &Value) -> Result<String, String> {
    match crate::ops::value_str(v)? {
        Some(s) => Ok(s),
        None => Err("a token value cannot be null here".into()),
    }
}

pub fn op_token(doc: &mut Doc, op: &Value, name: &str, value: String) -> Result<Vec<String>, String> {
    let before = view(doc);
    let modes = if doc.tokens.modes.is_empty() { before.tokens.modes.clone() } else { doc.tokens.modes.clone() };
    let mut given: Vec<(usize, String)> = Vec::new();
    match op.get("values") {
        None | Some(Value::Null) => {}
        Some(Value::Object(o)) => {
            for (k, x) in o {
                let i = modes.iter().position(|m| m == k).ok_or_else(|| {
                    if modes.is_empty() {
                        format!("the document has no modes; give one \"value\", or add them with tokens modes=light,{}", k)
                    } else {
                        format!("unknown mode `{}` in \"values\"; modes: {}", k, modes.join(", "))
                    }
                })?;
                if i == 0 {
                    if value_text(x)? == value {
                        continue;
                    }
                    return Err(format!("\"value\" is the {} value; \"values\" gives the other modes ({})", modes[0], modes[1..].join(", ")));
                }
                given.push((i, value_text(x)?));
            }
        }
        _ => return Err("\"values\" is an object of mode names and values, for example {\"dark\": \"#F97316\"}".into()),
    }
    if modes.len() < 2 {
        set_token(doc, name, vec![value.clone()]);
        return Ok(vec![format!("token {} = {}", name, value)]);
    }
    let old = doc.tokens.get(name).map(|t| t.values.clone());
    let author = if value.contains('$') { None } else { parse_color(&value).ok() };
    let mut probe = doc.clone();
    set_token(&mut probe, name, vec![value.clone()]);
    let pv = view(&probe);
    let mut vals = vec![value.clone()];
    let mut how: Vec<String> = Vec::new();
    for m in 1..modes.len() {
        if let Some((_, g)) = given.iter().find(|(i, _)| *i == m) {
            vals.push(g.clone());
            how.push(format!("{} given", modes[m]));
            continue;
        }
        let own_pair = match (author, &old) {
            (Some(a), Some(ov)) if ov.len() > m => match (parse_color(&ov[0]), parse_color(&ov[m])) {
                (Ok(o0), Ok(om)) => Some((a, o0, om)),
                _ => None,
            },
            _ => None,
        };
        if let Some((a, o0, om)) = own_pair {
            let base = moved(a, o0, om, swing(&before.tokens, 0, m));
            let cons = constraints(name, &|o: &str| color_in(&pv.tokens, o, m));
            vals.push(fit(base, &cons).hex());
            how.push(format!("{} derived from its old {} value", modes[m], modes[m]));
            continue;
        }
        if pv.tokens.derived.iter().any(|(n, dm)| n == name && *dm == m) {
            if let Some(v) = pv.tokens.get(name).and_then(|t| t.values.get(m)) {
                vals.push(v.clone());
                how.push(format!("{} derived from the kit", modes[m]));
                continue;
            }
        }
        match &old {
            Some(ov) if ov.len() > m => {
                vals.push(ov[m].clone());
                how.push(format!("{} kept", modes[m]));
            }
            _ => vals.push(value.clone()),
        }
    }
    if given.is_empty() && vals.iter().all(|x| x == &value) {
        vals.truncate(1);
    }
    if vals.len() > 1 {
        adopt_modes(doc, &modes);
    }
    set_token(doc, name, vals.clone());
    let mut line = if vals.len() == 1 {
        format!("token {} = {} in every mode", name, value)
    } else {
        format!("token {}: {}", name, modes.iter().zip(vals.iter()).map(|(m, v)| format!("{} {}", m, v)).collect::<Vec<_>>().join(", "))
    };
    if !how.is_empty() {
        line.push_str(&format!(" ({})", how.join("; ")));
    }
    let mut out = vec![line];
    out.extend(ratios(&view(doc).tokens, &[name.to_string()]));
    Ok(out)
}

fn str_opt(op: &Value, key: &str) -> Result<Option<String>, String> {
    match op.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(Some(s.trim().trim_matches('"').to_string())),
        _ => Err(format!("\"{}\" is a font family such as \"Manrope\"", key)),
    }
}

fn norm(s: &str) -> String {
    s.trim().trim_matches('"').chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

fn check_family(doc: &Doc, f: &str) -> Result<(), String> {
    if crate::fonts::is_known_family(f) || doc.uses.iter().any(|u| u.font) {
        return Ok(());
    }
    Err(format!("unknown font family \"{}\"{}; bundled: {}", f, crate::fonts::suggest_family(f), crate::fonts::bundled_families().join(", ")))
}

pub fn op_theme(doc: &mut Doc, op: &Value) -> Result<Vec<String>, String> {
    if let Some(o) = op.as_object() {
        for k in o.keys() {
            if !matches!(k.as_str(), "op" | "accent" | "font" | "title_font" | "radius") {
                return Err(format!("theme takes accent, font, title_font and radius; `{}` is not one of them", k));
            }
        }
    }
    let accent = match op.get("accent") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(s.trim().to_string()),
        _ => return Err("\"accent\" is a colour such as \"#C2410C\"".into()),
    };
    let font = str_opt(op, "font")?;
    let title_font = str_opt(op, "title_font")?;
    let radius = match op.get("radius") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_f64().or_else(|| v.as_str().and_then(|s| parse_num(s).ok().map(|x| x as f64))).ok_or("\"radius\" is a number of pixels such as 12")?),
    };
    if accent.is_none() && font.is_none() && title_font.is_none() && radius.is_none() {
        return Err("theme needs at least one of accent, font, title_font and radius, for example {\"op\":\"theme\",\"accent\":\"#C2410C\",\"font\":\"Manrope\",\"radius\":12}".into());
    }
    for f in font.iter().chain(title_font.iter()) {
        check_family(doc, f)?;
    }
    let mut notes = Vec::new();
    if let Some(a) = accent {
        notes.extend(theme_accent(doc, &a)?);
    }
    if font.is_some() || title_font.is_some() {
        notes.extend(theme_font(doc, font.as_deref(), title_font.as_deref()));
    }
    if let Some(r) = radius {
        notes.extend(theme_radius(doc, r)?);
    }
    Ok(notes)
}

fn hue_gap(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(std::f64::consts::TAU);
    d.min(std::f64::consts::TAU - d)
}

fn retint(t: &Tokens, nm: usize, to: Lch) -> Vec<(String, Vec<Color>)> {
    let Some(was) = color_in(t, "accent", 0).map(lch).filter(|a| a.c >= 0.03) else { return Vec::new() };
    let grey = to.c < 0.03;
    if !grey && hue_gap(to.h, was.h) < 10f64.to_radians() {
        return Vec::new();
    }
    let mut out: Vec<(String, Vec<Color>)> = Vec::new();
    for name in TINTED {
        if t.get(name).is_none() || raw_in(t, name, 0).map(|r| r.contains('$')).unwrap_or(true) {
            continue;
        }
        let mut vals = Vec::new();
        let mut changed = false;
        for m in 0..nm {
            let Some(c) = color_in(t, name, m) else { break };
            let p = lch(c);
            let ah = color_in(t, "accent", m).map(lch).filter(|a| a.c >= 0.03).map(|a| a.h).unwrap_or(was.h);
            if p.c >= 0.006 && hue_gap(p.h, ah) <= 50f64.to_radians() {
                let x = if grey { from_lch(p.l, 0.0, p.h, c.a) } else { from_lch(p.l, p.c, to.h, c.a) };
                changed |= !same(x, c);
                vals.push(x);
            } else {
                vals.push(quant(c));
            }
        }
        if changed && vals.len() == nm {
            out.push((name.to_string(), vals));
        }
    }
    let snapshot = out.clone();
    let look = |o: &str, m: usize| -> Option<Color> { snapshot.iter().find(|(n, _)| n == o).and_then(|(_, v)| v.get(m).copied()).or_else(|| color_in(t, o, m)) };
    for (name, vals) in out.iter_mut() {
        if !TEXT_NEUTRALS.contains(&name.as_str()) {
            continue;
        }
        for (m, v) in vals.iter_mut().enumerate() {
            let cons: Vec<(Color, f32)> = PAIRS
                .iter()
                .filter(|(f, b, _)| f == name && !FAMILY.contains(b))
                .filter_map(|(_, b, need)| look(b, m).filter(|c| c.a >= 0.999).map(|c| (c, *need)))
                .collect();
            *v = fit(*v, &cons);
        }
    }
    out
}

fn soft_from(n: Lch, soft: Lch, acc: Lch) -> (f64, f64) {
    let c = if acc.c >= 0.04 && soft.c >= 0.01 { soft.c * (n.c / acc.c).clamp(0.5, 1.5) } else { (n.c * 0.15).min(0.03) };
    (soft.l, c)
}

fn theme_accent(doc: &mut Doc, value: &str) -> Result<Vec<String>, String> {
    let n = parse_color(value).map_err(|e| format!("accent: {}", e))?;
    if n.a < 0.999 {
        return Err("accent must be an opaque colour".into());
    }
    let n = quant(n);
    let v = view(doc);
    let t = &v.tokens;
    let modes: Vec<String> = if t.modes.len() > 1 { t.modes.clone() } else { Vec::new() };
    let nm = modes.len().max(1);
    let old = |name: &str, m: usize| color_in(t, name, m);
    let was = old("accent", 0);
    let mut new: HashMap<String, Vec<Color>> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    let has = |name: &str| t.get(name).is_some();
    let nl = lch(n);
    let tinted = retint(t, nm, nl);
    for (name, vals) in &tinted {
        new.insert(name.clone(), vals.clone());
        order.push(name.clone());
    }
    new.insert("accent".into(), vec![n]);
    order.push("accent".into());
    if let (true, Some(os), Some(oa)) = (has("accent.soft"), old("accent.soft", 0), was) {
        let (l, c) = soft_from(nl, lch(os), lch(oa));
        new.insert("accent.soft".into(), vec![from_lch(l, c, nl.h, 1.0)]);
        order.push("accent.soft".into());
    }
    let look0 = |new: &HashMap<String, Vec<Color>>, o: &str, m: usize| -> Option<Color> {
        if let Some(v) = new.get(o) {
            return v.get(m).copied();
        }
        if FAMILY.contains(&o) && has(o) {
            return None;
        }
        old(o, m)
    };
    if let (true, Some(oi), Some(oa)) = (has("accent.ink"), old("accent.ink", 0), was) {
        let (pi, pa) = (lch(oi), lch(oa));
        let start = if same(oi, oa) { n } else { from_lch(nl.l + (pi.l - pa.l).clamp(-0.12, 0.0), nl.c * ((pi.c + 0.02) / (pa.c + 0.02)).clamp(0.6, 1.2), nl.h, 1.0) };
        let cons = constraints("accent.ink", &|o: &str| look0(&new, o, 0));
        new.insert("accent.ink".into(), vec![fit(start, &cons)]);
        order.push("accent.ink".into());
    }
    let dark_ink = old("ink", 0).filter(|c| c.luminance() < 0.2).unwrap_or(Color::rgba8(0x11, 0x11, 0x14, 255));
    if has("onAccent") {
        let first = old("onAccent", 0).unwrap_or(Color::WHITE);
        new.insert("onAccent".into(), vec![pick_on(n, &[first, Color::WHITE, dark_ink])]);
        order.push("onAccent".into());
    }
    if has("focus") {
        let a = old("focus", 0).map(|c| c.a).unwrap_or(0.2);
        new.insert("focus".into(), vec![quant(n.with_alpha(a))]);
        order.push("focus".into());
    }
    let mut extras: Vec<(String, String)> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for it in &t.items {
        if !seen.insert(it.name.clone()) || FAMILY.contains(&it.name.as_str()) || NEUTRAL.contains(&it.name.as_str()) {
            continue;
        }
        if raw_in(t, &it.name, 0).map(|r| r.contains('$')).unwrap_or(true) {
            continue;
        }
        let Some(c) = old(&it.name, 0) else { continue };
        for src in ["accent", "accent.ink", "accent.soft"] {
            if new.contains_key(src) && old(src, 0).map(|o| same(o, c)).unwrap_or(false) {
                extras.push((it.name.clone(), src.to_string()));
                break;
            }
        }
    }
    for (name, src) in &extras {
        let base = new[src][0];
        let cons = constraints(name, &|o: &str| look0(&new, o, 0));
        new.insert(name.clone(), vec![fit(base, &cons)]);
        order.push(name.clone());
    }
    for m in 1..nm {
        let sw = swing(t, 0, m);
        let step = |new: &HashMap<String, Vec<Color>>, name: &str| -> Option<Color> {
            let first = new.get(name)?[0];
            let (o0, om) = (old(name, 0)?, old(name, m)?);
            Some(moved(first, o0, om, sw))
        };
        for name in ["accent.soft", "accent", "accent.ink"] {
            if !new.contains_key(name) {
                continue;
            }
            let base = step(&new, name).unwrap_or(new[name][0]);
            let cons = constraints(name, &|o: &str| look0(&new, o, m));
            let c = fit(base, &cons);
            if let Some(v) = new.get_mut(name) {
                v.push(c);
            }
        }
        let acc = new["accent"][m];
        if new.contains_key("onAccent") {
            let base = step(&new, "onAccent").unwrap_or(new["onAccent"][0]);
            let c = pick_on(acc, &[base, Color::WHITE, dark_ink]);
            if let Some(v) = new.get_mut("onAccent") {
                v.push(c);
            }
        }
        if new.contains_key("focus") {
            let a = old("focus", m).map(|c| c.a).unwrap_or(0.25);
            if let Some(v) = new.get_mut("focus") {
                v.push(quant(acc.with_alpha(a)));
            }
        }
        for (name, src) in &extras {
            let follows = match (old(name, m), old(src, m)) {
                (Some(a), Some(b)) => same(a, b),
                _ => false,
            };
            let c = if follows {
                new[src][m]
            } else {
                let base = step(&new, name).unwrap_or(new[name][0]);
                let cons = constraints(name, &|o: &str| look0(&new, o, m));
                fit(base, &cons)
            };
            if let Some(v) = new.get_mut(name) {
                v.push(c);
            }
        }
    }
    adopt_modes(doc, &modes);
    for name in &order {
        let vals: Vec<String> = new[name].iter().map(|c| c.hex()).collect();
        set_token(doc, name, vals);
    }
    let after = view(doc);
    let mut out = vec![format!(
        "theme accent {}{}: wrote {}",
        n.hex(),
        was.map(|w| format!(" (was {})", w.hex())).unwrap_or_default(),
        order.join(", ")
    )];
    if !tinted.is_empty() {
        out.push(format!(
            "  the theme's neutrals were tinted with the old accent's hue; {} now carry the new hue at the same lightness and chroma",
            tinted.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", ")
        ));
    }
    for m in 0..nm {
        let list: Vec<String> = order.iter().filter_map(|name| new.get(name).and_then(|v| v.get(m)).map(|c| format!("{} {}", name, c.hex()))).collect();
        out.push(format!("  {}: {}", if modes.is_empty() { "value".to_string() } else { modes[m].clone() }, list.join(", ")));
    }
    out.extend(ratios(&after.tokens, &order));
    Ok(out)
}

fn style_font(s: &Style) -> String {
    s.props.iter().rev().find(|(k, _)| k == "font").map(|(_, v)| v.trim().trim_matches('"').to_string()).unwrap_or_else(|| crate::fonts::DEFAULT_FAMILY.to_string())
}

fn is_type_style(s: &Style) -> bool {
    s.props.iter().any(|(k, _)| matches!(k.as_str(), "size" | "font" | "weight" | "lh" | "tracking")) && !style_font(s).to_ascii_lowercase().contains("mono")
}

fn set_font(props: &mut Vec<(String, String)>, f: &str) {
    match props.iter_mut().find(|(k, _)| k == "font") {
        Some(p) => p.1 = f.to_string(),
        None => props.insert(0, ("font".to_string(), f.to_string())),
    }
}

fn theme_font(doc: &mut Doc, font: Option<&str>, title: Option<&str>) -> Vec<String> {
    let v = view(doc);
    let get = |name: &str| v.styles.items.iter().find(|s| s.name == name);
    let disp = get("display").map(style_font);
    let body = get("body").map(style_font);
    let split = disp.is_some() && disp.as_ref().map(|d| norm(d)) != body.as_ref().map(|b| norm(b));
    let is_title = |s: &Style| matches!(s.name.as_str(), "display" | "title1" | "title2" | "title3") || (split && disp.as_ref().map(|d| norm(d) == norm(&style_font(s))).unwrap_or(false));
    let mut map: Vec<(String, String)> = Vec::new();
    let mut wrote: Vec<String> = Vec::new();
    let mut kept: Vec<String> = Vec::new();
    let styles: Vec<(&Style, Option<&str>)> = v.styles.items.iter().filter(|s| is_type_style(s)).map(|s| (s, if is_title(s) { title.or(font) } else { font })).collect();
    for pass in [false, true] {
        for (s, want) in &styles {
            if is_title(s) != pass {
                continue;
            }
            if let Some(w) = want {
                let was = style_font(s);
                if !map.iter().any(|(o, _)| norm(o) == norm(&was)) {
                    map.push((was, w.to_string()));
                }
            }
        }
    }
    for (s, want) in &styles {
        let Some(want) = want else {
            kept.push(s.name.clone());
            continue;
        };
        match doc.styles.items.iter_mut().find(|d| d.name == s.name) {
            Some(d) => set_font(&mut d.props, want),
            None => {
                let mut props: Vec<(String, String)> = s.props.clone();
                set_font(&mut props, want);
                doc.styles.items.push(Style { name: s.name.clone(), props, ..Default::default() });
            }
        }
        wrote.push(format!("{} {}", s.name, want));
    }
    let mut nodes = 0;
    let swap = |n: &mut Node, count: &mut usize| {
        if let Some(f) = n.prop("font").map(|f| f.to_string()) {
            if let Some((_, to)) = map.iter().find(|(o, _)| norm(o) == norm(&f)) {
                if norm(to) != norm(&f) {
                    n.set_prop("font", to);
                    *count += 1;
                }
            }
        }
    };
    for p in doc.pages.iter_mut() {
        for f in p.children.iter_mut() {
            f.walk_mut(&mut |n| swap(n, &mut nodes));
        }
    }
    for c in doc.components.iter_mut() {
        c.root.walk_mut(&mut |n| swap(n, &mut nodes));
    }
    let mut out = vec![format!("theme font: styles {}", wrote.join(", "))];
    let mono: Vec<String> = v.styles.items.iter().filter(|s| !is_type_style(s) && style_font(s).to_ascii_lowercase().contains("mono")).map(|s| s.name.clone()).collect();
    if !mono.is_empty() {
        out.push(format!("  kept the monospace style {}", mono.join(", ")));
    }
    if !kept.is_empty() {
        out.push(format!("  unchanged (no \"font\" given for them): {}", kept.join(", ")));
    }
    out.push(format!("  {} text node{} with a written font= changed", nodes, if nodes == 1 { "" } else { "s" }));
    out
}

fn theme_radius(doc: &mut Doc, r: f64) -> Result<Vec<String>, String> {
    if !(0.0..=999.0).contains(&r) {
        return Err("\"radius\" is between 0 and 999".into());
    }
    let v = view(doc);
    let num = |n: &str| v.tokens.get(n).and_then(|t| t.values.first()).and_then(|x| parse_num(x).ok()).map(|x| x as f64);
    let card = num("radius.card").unwrap_or(16.0);
    let mut parts = Vec::new();
    for (name, base) in RADII {
        let was = num(name);
        if was.map(|w| w >= 999.0).unwrap_or(false) {
            parts.push(format!("{} stays a pill", name));
            continue;
        }
        let new = if *name == "radius.card" {
            r
        } else if card > 0.0 {
            (was.unwrap_or(*base) * r / card).round()
        } else {
            (base * r / 16.0).round()
        };
        set_token(doc, name, vec![fmt_num(new)]);
        parts.push(match was {
            Some(w) => format!("{} {}→{}", name, fmt_num(w), fmt_num(new)),
            None => format!("{} {}", name, fmt_num(new)),
        });
    }
    Ok(vec![format!("theme radius {}: {}", fmt_num(r), parts.join(", "))])
}

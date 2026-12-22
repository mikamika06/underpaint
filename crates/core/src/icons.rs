use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use tiny_skia::{FillRule, LineCap, LineJoin, Mask, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};

use crate::value::Color;

static LUCIDE: &[u8] = include_bytes!("../../../assets/icons/lucide.z");
#[cfg(feature = "embed-icons")]
static PHOSPHOR: Option<&[u8]> = Some(include_bytes!("../../../assets/icons/phosphor.z"));
#[cfg(not(feature = "embed-icons"))]
static PHOSPHOR: Option<&[u8]> = None;

static ADDED: OnceLock<Vec<u8>> = OnceLock::new();
static WANTED: AtomicBool = AtomicBool::new(false);

pub const WEIGHTS: [&str; 6] = ["regular", "thin", "light", "bold", "fill", "duotone"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SetId {
    Lucide,
    Phosphor,
}

impl SetId {
    pub fn prefix(self) -> &'static str {
        match self {
            SetId::Lucide => "lucide",
            SetId::Phosphor => "ph",
        }
    }
}

pub struct Part {
    pub d: String,
    pub path: Path,
    pub fill: bool,
    pub stroke: bool,
    pub opacity: f32,
}

pub struct Icon {
    pub name: String,
    pub set: SetId,
    pub view: f32,
    pub outline: bool,
    pub parts: Vec<Part>,
    pub path: Path,
    pub svg: String,
}

struct Entry {
    tags: String,
    cols: Vec<String>,
}

struct Set {
    id: SetId,
    entries: HashMap<String, Entry>,
    order: Vec<String>,
    aliases: HashMap<String, String>,
}

fn load(id: SetId, bytes: &[u8]) -> Set {
    let raw = fdeflate::decompress_to_vec(bytes).unwrap_or_default();
    let text = String::from_utf8(raw).unwrap_or_default();
    let mut entries = HashMap::new();
    let mut order = Vec::new();
    let mut aliases = HashMap::new();
    for line in text.lines().skip(1) {
        if let Some(rest) = line.strip_prefix('=') {
            if let Some((a, b)) = rest.split_once('\t') {
                aliases.insert(a.to_string(), b.to_string());
            }
            continue;
        }
        let mut it = line.split('\t');
        let Some(name) = it.next() else { continue };
        let tags = it.next().unwrap_or("").to_string();
        let cols: Vec<String> = it.map(|s| s.to_string()).collect();
        order.push(name.to_string());
        entries.insert(name.to_string(), Entry { tags, cols });
    }
    order.sort();
    Set { id, entries, order, aliases }
}

fn lucide() -> &'static Set {
    static S: OnceLock<Set> = OnceLock::new();
    S.get_or_init(|| load(SetId::Lucide, LUCIDE))
}

fn phosphor() -> &'static Set {
    static S: OnceLock<Set> = OnceLock::new();
    static NONE: OnceLock<Set> = OnceLock::new();
    match PHOSPHOR.or_else(|| ADDED.get().map(|v| v.as_slice())) {
        Some(bytes) => S.get_or_init(|| load(SetId::Phosphor, bytes)),
        None => {
            WANTED.store(true, Ordering::Relaxed);
            NONE.get_or_init(|| load(SetId::Phosphor, &[]))
        }
    }
}

pub fn phosphor_ready() -> bool {
    PHOSPHOR.is_some() || ADDED.get().is_some()
}

pub fn phosphor_missing() -> bool {
    WANTED.load(Ordering::Relaxed) && !phosphor_ready()
}

pub fn add_phosphor(bytes: Vec<u8>) -> Result<usize, String> {
    let count = load(SetId::Phosphor, &bytes).order.len();
    if count == 0 {
        return Err("not a Phosphor icon pack".into());
    }
    let _ = ADDED.set(bytes);
    Ok(count)
}

pub fn waits_for_pack(name: &str) -> bool {
    let key = norm(name);
    (key.starts_with("ph:") || key.starts_with("phosphor:")) && !phosphor_ready()
}

fn cache() -> &'static Mutex<HashMap<String, &'static Icon>> {
    static C: OnceLock<Mutex<HashMap<String, &'static Icon>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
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

fn to_path(d: &str) -> Option<Path> {
    let mut pb = PathBuilder::new();
    push_svg_path(&mut pb, d);
    pb.finish()
}

fn build(set: &Set, name: &str, weight: usize) -> Option<Icon> {
    let e = set.entries.get(name)?;
    let col = e.cols.get(weight).or_else(|| e.cols.first())?;
    let outline = set.id == SetId::Lucide;
    let mut parts = Vec::new();
    let mut all = PathBuilder::new();
    let mut svg = String::new();
    for raw in col.split('|').filter(|s| !s.is_empty()) {
        let (d, fill, stroke, opacity) = if let Some(d) = raw.strip_prefix('*') {
            (d, true, true, 1.0)
        } else if let Some(d) = raw.strip_prefix('~') {
            (d, true, false, 0.2)
        } else if outline {
            (raw, false, true, 1.0)
        } else {
            (raw, true, false, 1.0)
        };
        let Some(path) = to_path(d) else { continue };
        push_svg_path(&mut all, d);
        if outline {
            if fill {
                svg.push_str(&format!("<path d=\"{}\" fill=\"currentColor\"/>", d));
            } else {
                svg.push_str(&format!("<path d=\"{}\"/>", d));
            }
        } else if opacity < 1.0 {
            svg.push_str(&format!("<path d=\"{}\" opacity=\"{}\"/>", d, opacity));
        } else {
            svg.push_str(&format!("<path d=\"{}\"/>", d));
        }
        parts.push(Part { d: d.to_string(), path, fill, stroke, opacity });
    }
    let path = all.finish()?;
    let full = match (set.id, weight) {
        (SetId::Lucide, _) => name.to_string(),
        (SetId::Phosphor, 0) => format!("ph:{}", name),
        (SetId::Phosphor, w) => format!("ph:{}-{}", name, WEIGHTS[w]),
    };
    Some(Icon { name: full, set: set.id, view: if outline { 24.0 } else { 256.0 }, outline, parts, path, svg })
}

fn norm(name: &str) -> String {
    name.trim().to_ascii_lowercase().replace(['_', ' '], "-")
}

fn split_weight(name: &str) -> (&str, usize) {
    let p = phosphor();
    if p.entries.contains_key(name) {
        return (name, 0);
    }
    for (i, w) in WEIGHTS.iter().enumerate().skip(1) {
        if let Some(base) = name.strip_suffix(w).and_then(|b| b.strip_suffix('-')) {
            if p.entries.contains_key(base) {
                return (base, i);
            }
        }
    }
    (name, 0)
}

fn locate(name: &str) -> Option<(SetId, String, usize)> {
    let key = norm(name);
    if let Some(rest) = key.strip_prefix("ph:").or_else(|| key.strip_prefix("phosphor:")) {
        let (base, w) = split_weight(rest);
        if phosphor().entries.contains_key(base) {
            return Some((SetId::Phosphor, base.to_string(), w));
        }
        return None;
    }
    let key = key.strip_prefix("lucide:").unwrap_or(&key);
    let l = lucide();
    if l.entries.contains_key(key) {
        return Some((SetId::Lucide, key.to_string(), 0));
    }
    let a = l.aliases.get(key)?;
    Some((SetId::Lucide, a.clone(), 0))
}

fn get(set: SetId, base: &str, weight: usize) -> Option<&'static Icon> {
    let ck = format!("{}:{}:{}", set.prefix(), base, weight);
    if let Some(i) = cache().lock().ok()?.get(&ck) {
        return Some(*i);
    }
    let s = match set {
        SetId::Lucide => lucide(),
        SetId::Phosphor => phosphor(),
    };
    let icon: &'static Icon = Box::leak(Box::new(build(s, base, weight)?));
    cache().lock().ok()?.insert(ck, icon);
    Some(icon)
}

pub fn lookup(name: &str) -> Option<&'static Icon> {
    let (set, base, w) = locate(name)?;
    get(set, &base, w)
}

pub fn resolve(name: &str) -> Option<&'static Icon> {
    lookup(name).or_else(|| substitute(name).and_then(|n| lookup(&n)))
}

pub fn substitute(name: &str) -> Option<String> {
    if lookup(name).is_some() || waits_for_pack(name) || matches!(norm(name).as_str(), "" | "none") {
        return None;
    }
    let key = norm(name);
    let (want_ph, rest) = match key.strip_prefix("ph:").or_else(|| key.strip_prefix("phosphor:")) {
        Some(r) => (true, r.to_string()),
        None => (false, key.strip_prefix("lucide:").unwrap_or(&key).to_string()),
    };
    let (rest, weight) = if want_ph {
        let mut r = (rest.clone(), 0);
        for (i, w) in WEIGHTS.iter().enumerate().skip(1) {
            if let Some(b) = rest.strip_suffix(w).and_then(|b| b.strip_suffix('-')) {
                r = (b.to_string(), i);
            }
        }
        r
    } else {
        (rest, 0)
    };
    let sets: &[SetId] = if want_ph { &[SetId::Phosphor, SetId::Lucide] } else { &[SetId::Lucide, SetId::Phosphor] };
    for &s in sets {
        let hits = rank(s, &rest);
        if let Some((n, score)) = hits.first() {
            if *score >= 3.0 {
                return Some(match (s, weight) {
                    (SetId::Lucide, _) => n.clone(),
                    (SetId::Phosphor, 0) => format!("ph:{}", n),
                    (SetId::Phosphor, w) => format!("ph:{}-{}", n, WEIGHTS[w]),
                });
            }
        }
    }
    None
}

fn words(q: &str) -> Vec<String> {
    q.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| w.to_string())
        .collect()
}

fn score(name: &str, tags: &str, q: &[String], whole: &str) -> f32 {
    if name == whole {
        return 100.0;
    }
    if name.replace('-', "") == whole.replace('-', "") {
        return 90.0;
    }
    let nparts: Vec<&str> = name.split('-').collect();
    let tparts: Vec<&str> = tags.split(' ').filter(|t| !t.is_empty()).collect();
    let mut total = 0.0;
    let mut matched = 0;
    for w in q {
        let mut best: f32 = 0.0;
        for (i, p) in nparts.iter().enumerate() {
            if p == w {
                best = best.max(if i == 0 { 4.0 } else { 3.5 });
            } else if w.len() >= 3 && p.starts_with(w.as_str()) {
                best = best.max(2.0);
            }
        }
        for (i, t) in tparts.iter().enumerate() {
            let early = match i {
                0 => 1.1,
                1..=3 => 0.5,
                _ => 0.0,
            };
            if t == w {
                best = best.max(2.5 + early);
            } else if w.len() >= 3 && (t.starts_with(w.as_str()) || (t.len() >= 4 && w.starts_with(t))) {
                best = best.max(1.2 + early.min(0.5));
            } else if w.len() == 2 && t.starts_with(w.as_str()) {
                best = best.max(1.0);
            }
        }
        if best > 0.0 {
            matched += 1;
        }
        total += best;
    }
    if matched == 0 {
        return 0.0;
    }
    let extra = nparts.len().saturating_sub(q.len()) as f32;
    total * (matched as f32 / q.len() as f32) - extra * 0.3
}

fn rank(set: SetId, query: &str) -> Vec<(String, f32)> {
    let s = match set {
        SetId::Lucide => lucide(),
        SetId::Phosphor => phosphor(),
    };
    let q = words(query);
    if q.is_empty() {
        return Vec::new();
    }
    let whole = q.join("-");
    let alias = s.aliases.get(&whole).cloned();
    let mut v: Vec<(String, f32)> = s
        .order
        .iter()
        .filter_map(|n| {
            let e = &s.entries[n];
            let sc = if alias.as_deref() == Some(n.as_str()) { 95.0 } else { score(n, &e.tags, &q, &whole) };
            (sc > 0.0).then(|| (n.clone(), sc))
        })
        .collect();
    v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal).then(a.0.len().cmp(&b.0.len())).then(a.0.cmp(&b.0)));
    v
}

pub struct Hit {
    pub name: String,
    pub set: SetId,
    pub tags: String,
    pub score: f32,
}

pub fn search(query: &str, limit: usize) -> Vec<Hit> {
    let mut out = Vec::new();
    let q = norm(query);
    let (only, q) = if let Some(r) = q.strip_prefix("ph:") {
        (Some(SetId::Phosphor), r.to_string())
    } else if let Some(r) = q.strip_prefix("lucide:") {
        (Some(SetId::Lucide), r.to_string())
    } else {
        (None, q)
    };
    for set in [SetId::Lucide, SetId::Phosphor] {
        if only.is_some_and(|o| o != set) {
            continue;
        }
        let s = match set {
            SetId::Lucide => lucide(),
            SetId::Phosphor => phosphor(),
        };
        for (n, sc) in rank(set, &q) {
            out.push(Hit {
                name: if set == SetId::Phosphor { format!("ph:{}", n) } else { n.clone() },
                set,
                tags: s.entries[&n].tags.clone(),
                score: sc,
            });
        }
    }
    out.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal).then((a.set as u8).cmp(&(b.set as u8))));
    out.truncate(limit);
    out
}

pub fn closest(name: &str, limit: usize, skip: Option<&str>) -> Vec<String> {
    let key = norm(name);
    let (ph, rest) = match key.strip_prefix("ph:").or_else(|| key.strip_prefix("phosphor:")) {
        Some(r) => (true, r.to_string()),
        None => (false, key.strip_prefix("lucide:").unwrap_or(&key).to_string()),
    };
    let weight = WEIGHTS.iter().skip(1).find(|w| ph && rest.strip_suffix(*w).is_some_and(|b| b.ends_with('-'))).copied();
    let base = weight.map(|w| rest[..rest.len() - w.len() - 1].to_string()).unwrap_or(rest);
    let full = |n: &str| match (ph, weight) {
        (false, _) => n.to_string(),
        (true, None) => format!("ph:{}", n),
        (true, Some(w)) => format!("ph:{}-{}", n, w),
    };
    let set = if ph { SetId::Phosphor } else { SetId::Lucide };
    let mut out: Vec<String> = Vec::new();
    for (n, _) in rank(set, &base).into_iter().filter(|(_, sc)| *sc >= 2.0) {
        let n = full(&n);
        if skip != Some(n.as_str()) && !out.contains(&n) && out.len() < limit {
            out.push(n);
        }
    }
    let order = match set {
        SetId::Lucide => &lucide().order,
        SetId::Phosphor => &phosphor().order,
    };
    let mut near: Vec<(usize, &String)> = order.iter().map(|n| (distance(&base, n), n)).collect();
    near.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.len().cmp(&b.1.len())).then(a.1.cmp(b.1)));
    for (_, n) in near {
        if out.len() >= limit {
            break;
        }
        let n = full(n);
        if skip != Some(n.as_str()) && !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = if ca == *cb { prev } else { prev + 1 };
            prev = row[j + 1];
            row[j + 1] = cost.min(prev + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

pub fn listing(query: &str, limit: usize) -> String {
    let q = query.trim();
    if q.is_empty() {
        let (l, p) = count();
        return format!(
            "{} Lucide icons (outline, ISC): icon \"heart\" or icon \"lucide:heart\"; sw= sets the stroke width.\n{} Phosphor icons (MIT) in 6 weights: icon \"ph:heart\" (regular), ph:heart-fill, ph:heart-duotone, ph:heart-bold, ph:heart-light, ph:heart-thin.\nSearch by meaning: underpaint icons QUERY (for example `icons bank`, `icons face id`, `icons ph:wallet`).",
            l, p
        );
    }
    let hits = search(q, limit);
    if hits.is_empty() {
        return format!("no icon matches `{}`; try a plainer word (for example `money` instead of `revenue`)", q);
    }
    hits.iter()
        .map(|h| {
            let t: Vec<&str> = h.tags.split(' ').filter(|t| !t.is_empty()).take(3).collect();
            if t.is_empty() {
                h.name.clone()
            } else {
                format!("{} ({})", h.name, t.join(" "))
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn names() -> Vec<String> {
    lucide().order.clone()
}

pub fn phosphor_names() -> Vec<String> {
    phosphor().order.iter().map(|n| format!("ph:{}", n)).collect()
}

pub fn count() -> (usize, usize) {
    (lucide().order.len(), phosphor().order.len())
}

pub fn tags(name: &str) -> Option<String> {
    let (set, base, _) = locate(name)?;
    let s = match set {
        SetId::Lucide => lucide(),
        SetId::Phosphor => phosphor(),
    };
    s.entries.get(&base).map(|e| e.tags.clone())
}

pub fn aliases() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = lucide().aliases.iter().map(|(a, b)| (a.clone(), b.clone())).collect();
    v.sort();
    v
}

pub fn suggest(name: &str) -> String {
    let hits = search(name, 5);
    if hits.is_empty() {
        String::new()
    } else {
        format!("; close matches: {}", hits.iter().map(|h| h.name.as_str()).collect::<Vec<_>>().join(", "))
    }
}

pub fn fit(view: f32, x: f32, y: f32, w: f32, h: f32) -> Transform {
    let k = (w / view).min(h / view);
    let ox = x + (w - view * k) / 2.0;
    let oy = y + (h - view * k) / 2.0;
    Transform::from_row(k, 0.0, 0.0, k, ox, oy)
}

fn paint(c: Color, alpha: f32) -> Paint<'static> {
    let mut p = Paint { anti_alias: true, ..Default::default() };
    p.set_color(tiny_skia::Color::from_rgba(c.r.clamp(0.0, 1.0), c.g.clamp(0.0, 1.0), c.b.clamp(0.0, 1.0), (c.a * alpha).clamp(0.0, 1.0)).unwrap_or(tiny_skia::Color::BLACK));
    p
}

#[allow(clippy::too_many_arguments)]
pub fn draw(pm: &mut Pixmap, icon: &Icon, x: f32, y: f32, w: f32, h: f32, color: Color, sw: f32, ts: Transform, mask: Option<&Mask>) {
    let local = ts.pre_concat(fit(icon.view, x, y, w, h));
    if icon.outline {
        let stroke = Stroke { width: sw, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
        let p = paint(color, 1.0);
        for part in &icon.parts {
            if part.fill {
                pm.fill_path(&part.path, &p, FillRule::Winding, local, mask);
            }
            if part.stroke {
                pm.stroke_path(&part.path, &p, &stroke, local, mask);
            }
        }
    } else {
        for part in &icon.parts {
            pm.fill_path(&part.path, &paint(color, part.opacity), FillRule::Winding, local, mask);
        }
    }
}

fn hex(c: Color) -> String {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02X}{:02X}{:02X}", q(c.r), q(c.g), q(c.b))
}

fn num(v: f32) -> String {
    let s = format!("{:.3}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".into()
    } else {
        s.to_string()
    }
}

pub fn svg_attrs(icon: &Icon, color: Color, sw: f32) -> String {
    let op = if color.a < 1.0 { format!(" opacity=\"{}\"", num(color.a)) } else { String::new() };
    if icon.outline {
        format!(
            "fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\" color=\"{}\"{}",
            hex(color),
            num(sw),
            hex(color),
            op
        )
    } else {
        format!("fill=\"{}\" stroke=\"none\"{}", hex(color), op)
    }
}

pub fn svg_group(icon: &Icon, x: f32, y: f32, w: f32, h: f32, color: Color, sw: f32) -> String {
    let t = fit(icon.view, x, y, w, h);
    format!(
        "<g transform=\"translate({} {}) scale({})\" {}>{}</g>",
        num(t.tx),
        num(t.ty),
        num(t.sx),
        svg_attrs(icon, color, sw),
        icon.svg
    )
}

pub fn svg_element(icon: &Icon, color: Color, sw: f32) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100%\" height=\"100%\" viewBox=\"0 0 {v} {v}\" {} style=\"display:block\">{}</svg>",
        svg_attrs(icon, color, sw),
        icon.svg,
        v = num(icon.view)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_sets_load() {
        let (l, p) = count();
        assert!(l > 2000, "lucide {}", l);
        assert!(p > 1400, "phosphor {}", p);
    }

    #[test]
    fn names_and_prefixes() {
        assert!(lookup("heart").is_some());
        assert!(lookup("lucide:heart").is_some());
        assert_eq!(lookup("ph:heart").unwrap().name, "ph:heart");
        assert_eq!(lookup("ph:heart-fill").unwrap().name, "ph:heart-fill");
        assert_eq!(lookup("ph:heart-duotone").unwrap().parts.iter().filter(|p| p.opacity < 1.0).count(), 1);
        assert!(lookup("ph:heart-bold").is_some());
        assert!(lookup("ph:heart-light").is_some());
        assert!(lookup("ph:heart-thin").is_some());
        assert!(lookup("home").is_some());
        assert!(lookup("trash").is_some());
        assert!(lookup("no-such-icon-anywhere").is_none());
        assert!(lookup("ph:no-such-icon").is_none());
    }

    #[test]
    fn agent_names_from_real_runs() {
        for n in ["scan-face", "landmark", "waypoints", "hexagon", "aperture", "mountain", "orbit", "shuffle", "repeat", "signal", "battery-full", "speaker"] {
            assert!(lookup(n).is_some(), "{}", n);
        }
    }

    #[test]
    fn search_by_meaning() {
        let top = |q: &str| search(q, 5).into_iter().map(|h| h.name).collect::<Vec<_>>();
        assert!(top("bank").iter().any(|n| n == "landmark"), "{:?}", top("bank"));
        assert!(top("face id").iter().any(|n| n == "scan-face"), "{:?}", top("face id"));
        assert_eq!(top("heart")[0], "heart");
    }

    #[test]
    fn unknown_names_resolve_to_a_meaning_match() {
        assert_eq!(substitute("bank").as_deref(), Some("landmark"));
        assert!(substitute("heart").is_none());
        assert!(resolve("credit-card-front").is_some());
        assert!(substitute("qwzxv").is_none());
        assert!(substitute("ph:banking-fill").unwrap().starts_with("ph:"));
    }

    #[test]
    fn draws_pixels() {
        let mut pm = Pixmap::new(48, 48).unwrap();
        draw(&mut pm, lookup("ph:heart-fill").unwrap(), 0.0, 0.0, 48.0, 48.0, Color::BLACK, 2.0, Transform::identity(), None);
        let filled = pm.pixels().iter().filter(|p| p.alpha() > 128).count();
        assert!(filled > 400, "{}", filled);
        let mut pm2 = Pixmap::new(48, 48).unwrap();
        draw(&mut pm2, lookup("heart").unwrap(), 0.0, 0.0, 48.0, 48.0, Color::BLACK, 2.0, Transform::identity(), None);
        let stroked = pm2.pixels().iter().filter(|p| p.alpha() > 128).count();
        assert!(stroked > 100 && stroked < filled, "{} {}", stroked, filled);
    }
}

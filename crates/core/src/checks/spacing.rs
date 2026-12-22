use super::*;
use crate::model::{Dir, Justify};
use std::collections::HashMap;

pub(crate) fn check_grid(c: &mut Ctx) {
    let s = c.s;
    let g = s.grid;
    if g <= 1.0 {
        return;
    }
    let mut seen: HashSet<(usize, String, i64)> = HashSet::new();
    let token_spacing = c.cx.spacing.len() >= 3;
    for i in 1..s.nodes.len() {
        let n = &s.nodes[i];
        if is_chrome(s, i) {
            continue;
        }
        let placed_freely = n.parent.map(|p| s.nodes[p].el.dir == Dir::None).unwrap_or(false);
        let leaf_shape = n.el.kind == Kind::Rect && n.children.is_empty();
        let mut bad: Vec<(String, f32)> = Vec::new();
        for (k, v) in &n.el.authored {
            let a = v.abs();
            if a <= 2.0 || (*v < 0.0 && k.ends_with("gap")) {
                continue;
            }
            let size_key = matches!(k.as_str(), "w" | "h" | "minw" | "maxw" | "minh" | "maxh");
            if placed_freely && matches!(k.as_str(), "x" | "y" | "right" | "bottom" | "w" | "h") {
                continue;
            }
            if (leaf_shape && (size_key || matches!(k.as_str(), "x" | "y" | "right" | "bottom"))) || (size_key && a <= 8.0) {
                continue;
            }
            if token_spacing && super::scale::SPACING_KEYS.contains(&k.as_str()) {
                continue;
            }
            let screen_side = matches!(k.as_str(), "w" | "minw" | "maxw") && (a - s.w).abs() < 0.01 || matches!(k.as_str(), "h" | "minh" | "maxh") && (a - s.h).abs() < 0.01;
            if screen_side {
                continue;
            }
            let rem = a % g;
            if rem > 0.01 && g - rem > 0.01 {
                if !seen.insert((n.el.line, k.clone(), (v * 100.0) as i64)) {
                    continue;
                }
                if !bad.iter().any(|(bk, bv)| bk == k && bv == v) {
                    bad.push((k.clone(), *v));
                }
            }
        }
        if bad.is_empty() {
            continue;
        }
        let mut seen_kv = HashSet::new();
        bad.retain(|(k, v)| seen_kv.insert((k.clone(), (*v * 100.0) as i64)));
        let list = bad.iter().map(|(k, v)| format!("{}={}", k, fmt_px(*v))).collect::<Vec<_>>().join(", ");
        let fixes = bad
            .iter()
            .map(|(k, v)| {
                let lo = (v / g).floor() * g;
                let hi = lo + g;
                let near = if (v - lo).abs() <= (hi - v).abs() { lo } else { hi };
                format!("{}={}", k, fmt_px(near))
            })
            .collect::<Vec<_>>()
            .join(" ");
        let msg = format!("{} uses {} off the {} px grid", describe(s, i), list, fmt_px(g));
        let first = bad[0].1;
        if let Some(d) = c.push(i, "off-grid", Severity::Warning, n.rect, msg, format!("use {}", fixes), Some(first % g)) {
            d.tag = format!("off-grid {}", list);
        }
    }
}

pub(crate) fn signature_kinds(s: &Scene, i: usize) -> String {
    let n = &s.nodes[i];
    let kids: Vec<String> = n.children.iter().map(|&k| s.nodes[k].el.kind.as_str().to_string()).collect();
    format!("{}:{:?}:{}", n.el.kind.as_str(), n.el.dir, kids.join(","))
}

pub(crate) fn signature(s: &Scene, i: usize) -> String {
    let n = &s.nodes[i];
    let kids: Vec<String> = n.children.iter().map(|&k| s.nodes[k].el.kind.as_str().to_string()).collect();
    format!("{}:{:?}:{}:h{}", n.el.kind.as_str(), n.el.dir, kids.join(","), (n.rect.h - n.el.pad[0] - n.el.pad[2]).round())
}

type PropFn = fn(&crate::model::El) -> f32;

const SPACING_PROPS: [(&str, PropFn); 6] = [
    ("padding-top", |e| e.pad[0]),
    ("padding-right", |e| e.pad[1]),
    ("padding-bottom", |e| e.pad[2]),
    ("padding-left", |e| e.pad[3]),
    ("gap", |e| e.gap),
    ("radius", |e| e.radius[0].min(999.0)),
];

fn compare_group(c: &mut Ctx, g: &[usize], what: &str) {
    let s = c.s;
    for (pname, f) in SPACING_PROPS.iter() {
        let vals: Vec<f32> = g.iter().map(|&k| f(&s.nodes[k].el)).collect();
        let Some((mode, cnt)) = mode_of(&vals) else { continue };
        if cnt < 2 {
            continue;
        }
        for (&k, &v) in g.iter().zip(vals.iter()) {
            if (v - mode).abs() > 0.5 && !super::rhythm::emphasised(s, k, g) {
                let msg = format!("{} uses {} {} px where {} {} use {} px", describe(s, k), pname, fmt_px(v), cnt, what, fmt_px(mode));
                let key = match *pname {
                    "gap" => "gap".to_string(),
                    "radius" => "radius".to_string(),
                    other => format!("p{}", &other[8..9]),
                };
                let fix = format!("set {}={} to match", key, fmt_px(mode));
                if let Some(d) = c.push(k, "spacing", Severity::Warning, s.nodes[k].rect, msg, fix, Some((v - mode).abs())) {
                    d.tag = format!("{} {} vs {}", pname, fmt_px(v), fmt_px(mode));
                }
            }
        }
    }
}

pub(crate) fn check_spacing(c: &mut Ctx) {
    let s = c.s;
    for p in 0..s.nodes.len() {
        let pn = &s.nodes[p];
        if !s.visible(p) || !matches!(pn.el.kind, Kind::Frame | Kind::Screen) {
            continue;
        }
        if !matches!(pn.el.dir, Dir::Stack | Dir::Grid | Dir::None) && !pn.el.wrap && matches!(pn.el.justify, Justify::Start | Justify::Center | Justify::End) {
            let row = pn.el.dir == Dir::Row;
            let kids: Vec<usize> = pn.children.iter().copied().filter(|&k| s.visible(k) && !s.nodes[k].el.abs && !is_spacer(s, k)).collect();
            if kids.len() >= 3 {
                let mut gaps = Vec::new();
                for w in kids.windows(2) {
                    let (a, b) = (s.nodes[w[0]].rect, s.nodes[w[1]].rect);
                    let g = if row { b.x - a.right() } else { b.y - a.bottom() };
                    gaps.push((g, w[0], w[1]));
                }
                let vals: Vec<f32> = gaps.iter().map(|g| g.0).collect();
                if let Some((mode, cnt)) = mode_of(&vals) {
                    if cnt >= 2 {
                        for &(g, a, b) in &gaps {
                            if near_miss(g, mode) {
                                let (ra, rb) = (s.nodes[a].rect, s.nodes[b].rect);
                                let r = if row {
                                    Rect::new(ra.right().min(rb.x), ra.y.min(rb.y), (rb.x - ra.right()).abs().max(1.0), ra.h.max(rb.h))
                                } else {
                                    Rect::new(ra.x.min(rb.x), ra.bottom().min(rb.y), ra.w.max(rb.w), (rb.y - ra.bottom()).abs().max(1.0))
                                };
                                let msg = format!(
                                    "gap between {} and {} is {} px; the other gaps here are {} px",
                                    describe(s, a),
                                    describe(s, b),
                                    fmt_px(g),
                                    fmt_px(mode)
                                );
                                let fix = format!("use one spacing value ({} px): set gap={} on {} and drop the spacers", fmt_px(mode), fmt_px(mode), describe(s, p));
                                if let Some(d) = c.push(b, "spacing", Severity::Warning, r, msg, fix, Some((g - mode).abs())) {
                                    d.tag = format!("gap {} vs {}", fmt_px(g), fmt_px(mode));
                                }
                            }
                        }
                    }
                }
            }
        }
        let abs_kids: Vec<usize> = pn.children.iter().copied().filter(|&k| s.visible(k) && s.nodes[k].el.abs).collect();
        if abs_kids.len() >= 3 && pn.el.dir != Dir::None {
            for vertical in [true, false] {
                let mut groups: Vec<Vec<usize>> = Vec::new();
                for &k in &abs_kids {
                    let key = if vertical { s.nodes[k].rect.x } else { s.nodes[k].rect.y };
                    match groups.iter_mut().find(|g| {
                        let o = &s.nodes[g[0]].rect;
                        ((if vertical { o.x } else { o.y }) - key).abs() <= 2.0
                    }) {
                        Some(g) => g.push(k),
                        None => groups.push(vec![k]),
                    }
                }
                for mut g in groups.into_iter().filter(|g| g.len() >= 3) {
                    g.sort_by(|a, b| {
                        let (ra, rb) = (s.nodes[*a].rect, s.nodes[*b].rect);
                        if vertical { ra.y.partial_cmp(&rb.y).unwrap() } else { ra.x.partial_cmp(&rb.x).unwrap() }
                    });
                    let gaps: Vec<(f32, usize, usize)> = g
                        .windows(2)
                        .map(|w| {
                            let (a, b) = (s.nodes[w[0]].rect, s.nodes[w[1]].rect);
                            (if vertical { b.y - a.bottom() } else { b.x - a.right() }, w[0], w[1])
                        })
                        .collect();
                    let vals: Vec<f32> = gaps.iter().map(|x| x.0).collect();
                    if let Some((mode, cnt)) = mode_of(&vals) {
                        if cnt < 2 {
                            continue;
                        }
                        for &(gv, a, b) in &gaps {
                            if near_miss(gv, mode) {
                                let msg = format!("gap between {} and {} is {} px; the other gaps here are {} px", describe(s, a), describe(s, b), fmt_px(gv), fmt_px(mode));
                                let fix = format!("move {} by {} px, or replace the absolute positions with a col/row and gap={}", describe(s, b), fmt_px(mode - gv), fmt_px(mode));
                                let r = s.nodes[a].rect.union(&s.nodes[b].rect);
                                if let Some(d) = c.push(b, "spacing", Severity::Warning, r, msg, fix, Some((gv - mode).abs())) {
                                    d.tag = format!("gap {} vs {}", fmt_px(gv), fmt_px(mode));
                                }
                            }
                        }
                    }
                }
            }
        }
        let kids: Vec<usize> = pn.children.iter().copied().filter(|&k| s.visible(k) && matches!(s.nodes[k].el.kind, Kind::Frame)).collect();
        let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
        for &k in &kids {
            groups.entry(signature(s, k)).or_default().push(k);
        }
        let mut keys: Vec<String> = groups.keys().cloned().collect();
        keys.sort();
        for key in keys {
            let g = groups[&key].clone();
            if g.len() >= 3 {
                compare_group(c, &g, "matching siblings");
            }
        }
    }
    let mut by_comp: HashMap<String, Vec<usize>> = HashMap::new();
    for i in 0..s.nodes.len() {
        if let Some(name) = &s.nodes[i].el.component {
            if s.visible(i) && s.nodes[i].el.kind == Kind::Frame {
                by_comp.entry(name.clone()).or_default().push(i);
            }
        }
    }
    let mut names: Vec<String> = by_comp.keys().cloned().collect();
    names.sort();
    for name in names {
        let g = by_comp[&name].clone();
        if g.len() >= 3 {
            compare_group(c, &g, &format!("other {} instances", name));
        }
    }
}

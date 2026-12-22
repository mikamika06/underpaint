use super::*;

pub(crate) const SPACING_KEYS: [&str; 9] = ["gap", "rowgap", "colgap", "pt", "pr", "pb", "pl", "px", "py"];

fn name_of(s: &Scene, i: usize) -> String {
    leaf_name(&s.nodes[i].path).to_string()
}

fn nearest(v: f32, set: &[(String, f32)]) -> Option<(String, f32)> {
    set.iter().filter(|(_, x)| *x > 0.0).min_by(|a, b| (a.1 - v).abs().partial_cmp(&(b.1 - v).abs()).unwrap().then(a.1.partial_cmp(&b.1).unwrap())).cloned()
}

fn scale_list(set: &[(String, f32)]) -> String {
    let mut v: Vec<f32> = set.iter().map(|x| x.1).filter(|x| *x > 0.0).collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v.dedup_by(|a, b| same(*a, *b));
    v.iter().map(|x| fmt_px(*x)).collect::<Vec<_>>().join(", ")
}

pub(crate) fn check_scale(c: &mut Ctx) {
    spacing_tokens(c);
    radius_tokens(c);
    type_scale(c);
}

fn spacing_tokens(c: &mut Ctx) {
    let s = c.s;
    if c.cx.spacing.len() < 3 {
        return;
    }
    let set = c.cx.spacing.clone();
    let lo = set.iter().map(|x| x.1).filter(|x| *x > 0.0).fold(f32::INFINITY, f32::min);
    let hi = set.iter().map(|x| x.1).fold(0.0, f32::max);
    let insets = super::safe_area::insets(s.w, s.h).filter(|_| matches!(s.nodes[0].el.h, crate::value::SizeSpec::Fixed(_)));
    let mut seen: HashSet<usize> = HashSet::new();
    for i in 0..s.nodes.len() {
        let n = &s.nodes[i];
        if !s.visible(i) || n.el.line == 0 || is_chrome(s, i) || !seen.insert(n.el.line) {
            continue;
        }
        let at_top = n.rect.y <= 0.5;
        let at_bottom = (n.rect.bottom() - s.h).abs() <= 0.5;
        let mut bad: Vec<(String, f32, String, f32)> = Vec::new();
        for (k, v) in &n.el.authored {
            if !SPACING_KEYS.contains(&k.as_str()) || v.abs() < 0.5 {
                continue;
            }
            let mut val = v.abs();
            if let Some((top, bottom)) = insets {
                if at_top && matches!(k.as_str(), "pt" | "py") && val >= top - 0.5 {
                    val -= top;
                } else if at_bottom && matches!(k.as_str(), "pb" | "py") && val >= bottom - 0.5 {
                    val -= bottom;
                }
            }
            if val < 0.5 || val < lo - 0.01 || val > hi + 0.01 {
                continue;
            }
            if set.iter().any(|(_, x)| same(*x, val)) || bad.iter().any(|b| b.0 == *k && same(b.1, *v)) {
                continue;
            }
            if let Some((tn, tv)) = nearest(v.abs(), &set) {
                bad.push((k.clone(), *v, tn, tv));
            }
        }
        if bad.is_empty() {
            continue;
        }
        let list = bad.iter().map(|b| format!("{}={}", b.0, fmt_px(b.1))).collect::<Vec<_>>().join(", ");
        let fix = format!("use the spacing tokens: {}", bad.iter().map(|b| format!("{}=${} ({})", b.0, b.2, fmt_px(b.3))).collect::<Vec<_>>().join(" "));
        let msg = format!("{} uses {} off the spacing scale ({})", describe(s, i), list, scale_list(&set));
        let amount = (bad[0].1.abs() - bad[0].3).abs();
        if let Some(d) = c.push(i, "scale", Severity::Warning, n.rect, msg, fix, Some(amount)) {
            d.tag = format!("off scale {}", list);
        }
    }
}

fn radius_of(s: &Scene, i: usize) -> Option<f32> {
    let n = &s.nodes[i];
    let r = n.el.radius.iter().copied().fold(0.0, f32::max);
    if r <= 0.5 || r >= 9998.0 {
        return None;
    }
    if r >= n.rect.w.min(n.rect.h) / 2.0 - 0.5 {
        return None;
    }
    let shows = has_fill_or_stroke(s, i) || n.el.kind == Kind::Image || n.el.clip;
    if shows {
        Some(r)
    } else {
        None
    }
}

fn radius_tokens(c: &mut Ctx) {
    let s = c.s;
    if c.cx.radii.len() < 2 {
        return;
    }
    let set = c.cx.radii.clone();
    let mut seen: HashSet<usize> = HashSet::new();
    for i in 0..s.nodes.len() {
        if !s.visible(i) {
            continue;
        }
        let Some(r) = radius_of(s, i) else { continue };
        let smallest = set.iter().map(|x| x.1).filter(|x| *x > 0.0).fold(f32::INFINITY, f32::min);
        if r < smallest - 0.01 || is_chrome(s, i) || (s.nodes[i].el.kind == Kind::Rect && s.nodes[i].children.is_empty()) {
            continue;
        }
        if set.iter().any(|(_, x)| same(*x, r)) || !seen.insert(s.nodes[i].el.line) {
            continue;
        }
        let Some((tn, tv)) = nearest(r, &set) else { continue };
        let msg = format!("{} uses radius={} off the radius scale ({})", describe(s, i), fmt_px(r), scale_list(&set));
        let fix = format!("set radius=${} ({}) on {}", tn, fmt_px(tv), name_of(s, i));
        if let Some(d) = c.push(i, "scale", Severity::Warning, s.nodes[i].rect, msg, fix, Some((r - tv).abs())) {
            d.tag = format!("radius {} off scale", fmt_px(r));
        }
    }
}

fn type_scale(c: &mut Ctx) {
    let s = c.s;
    if c.cx.type_sizes.len() < 3 {
        return;
    }
    let set = c.cx.type_sizes.clone();
    let lo = set.iter().map(|x| x.1).fold(f32::INFINITY, f32::min);
    let hi = set.iter().map(|x| x.1).fold(f32::NEG_INFINITY, f32::max);
    let mut groups: Vec<(f32, Vec<usize>)> = Vec::new();
    let mut seen: HashSet<usize> = HashSet::new();
    for i in 0..s.nodes.len() {
        if !s.visible(i) || !is_text(s, i) {
            continue;
        }
        let f = s.nodes[i].el.font_size;
        if f < lo - 0.01 || f > hi + 0.01 || set.iter().any(|(_, x)| same(*x, f)) || !seen.insert(s.nodes[i].el.line) {
            continue;
        }
        match groups.iter_mut().find(|g| same(g.0, f)) {
            Some(g) => g.1.push(i),
            None => groups.push((f, vec![i])),
        }
    }
    for (f, nodes) in groups {
        let Some((tn, tv)) = nearest(f, &set) else { continue };
        let first = nodes[0];
        let more = if nodes.len() > 1 { format!(" and {} other text{}", nodes.len() - 1, if nodes.len() == 2 { "" } else { "s" }) } else { String::new() };
        let msg = format!("{}{} {} {} px, which is not in the type scale ({})", describe(s, first), more, if nodes.len() > 1 { "use" } else { "uses" }, fmt_px(f), scale_list(&set));
        let fix = format!("use style=${} ({} px), or add a type token for {} px", tn, fmt_px(tv), fmt_px(f));
        let r = content_box(s, first).unwrap_or(s.nodes[first].rect);
        let marks: Vec<Mark> = nodes.iter().skip(1).filter_map(|&k| content_box(s, k)).map(Mark::Ref).collect();
        if let Some(d) = c.push(first, "scale", Severity::Warning, r, msg, fix, Some((f - tv).abs())) {
            d.tag = format!("size {} off scale", fmt_px(f));
            d.marks = marks;
        }
    }
}

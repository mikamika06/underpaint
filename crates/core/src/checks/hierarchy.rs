use super::*;
use std::collections::HashMap;

fn heading_name(s: &Scene, i: usize) -> bool {
    let n = &s.nodes[i];
    if matches!(n.el.src_kind.as_str(), "h1" | "h2" | "h3") {
        return true;
    }
    let name = leaf_name(&n.path).to_ascii_lowercase();
    if name.contains("sub") || name.contains("caption") || name.contains("eyebrow") || name.contains("overline") {
        return false;
    }
    name.contains("title") || name.contains("heading") || name.contains("headline") || name == "hero" || name == "h1" || name == "h2" || name == "h3" || name == "header"
}

pub(crate) fn body_text(s: &Scene) -> Option<(f32, f32)> {
    let mut by: Vec<(f32, f32, f32)> = Vec::new();
    for i in 0..s.nodes.len() {
        if !s.visible(i) || !is_text(s, i) || s.nodes[i].el.weight > 500.0 {
            continue;
        }
        let e = &s.nodes[i].el;
        let chars = e.text.as_deref().unwrap_or("").chars().count() as f32;
        let w = if e.text_wraps() { chars * 2.0 } else { chars };
        match by.iter_mut().find(|(sz, _, _)| same(*sz, e.font_size)) {
            Some(x) => {
                x.1 += w;
                x.2 = x.2.min(e.weight);
            }
            None => by.push((e.font_size, w, e.weight)),
        }
    }
    let total: f32 = by.iter().map(|x| x.1).sum();
    if total < 40.0 {
        return None;
    }
    by.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    by.first().map(|x| (x.0, x.2))
}

pub(crate) fn check_hierarchy(c: &mut Ctx) {
    headings(c);
    sizes(c);
    families(c);
}

fn family_key(name: Option<&String>) -> (String, String) {
    let name = name.map(|n| n.trim()).filter(|n| !n.is_empty() && crate::fonts::is_known_family(n)).unwrap_or("Inter");
    (name.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase(), name.to_string())
}

fn families(c: &mut Ctx) {
    let s = c.s;
    let mut used: Vec<(String, String, Vec<usize>)> = Vec::new();
    for i in 0..s.nodes.len() {
        if !s.visible(i) || !is_text(s, i) {
            continue;
        }
        let e = &s.nodes[i].el;
        let own = family_key(e.font_family.as_ref());
        let mut here = vec![own];
        here.extend(e.spans.iter().filter(|x| !x.text.trim().is_empty()).filter_map(|x| x.family.as_ref()).map(|f| family_key(Some(f))));
        for (key, name) in here {
            match used.iter_mut().find(|u| u.0 == key) {
                Some(u) => {
                    if u.2.last() != Some(&i) {
                        u.2.push(i);
                    }
                }
                None => used.push((key, name, vec![i])),
            }
        }
    }
    if used.len() <= 3 {
        return;
    }
    used.sort_by(|a, b| b.2.len().cmp(&a.2.len()).then(a.0.cmp(&b.0)));
    let list = used.iter().map(|u| u.1.clone()).collect::<Vec<_>>().join(", ");
    let keep = used[..3].iter().map(|u| u.1.clone()).collect::<Vec<_>>().join(", ");
    let drop = used[3..].iter().map(|u| u.1.clone()).collect::<Vec<_>>().join(", ");
    let msg = format!("{} font families on one screen ({}); use at most 3", used.len(), list);
    let fix = format!("keep {} and set the text in {} in one of them", keep, drop);
    let first = used[3].2[0];
    let r = content_box(s, first).unwrap_or(s.nodes[first].rect);
    let marks: Vec<Mark> = used[3..].iter().flat_map(|u| u.2.iter()).skip(1).filter_map(|&i| content_box(s, i)).map(Mark::Ref).collect();
    if let Some(d) = c.push(first, "hierarchy", Severity::Warning, r, msg, fix, Some(used.len() as f32)) {
        d.tag = format!("{} fonts", used.len());
        d.marks = marks;
    }
}

fn headings(c: &mut Ctx) {
    let s = c.s;
    let Some((body, body_w)) = body_text(s) else { return };
    let need = body * 1.2;
    let mut per_line: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for i in 0..s.nodes.len() {
        if s.visible(i) && is_text(s, i) {
            *per_line.entry(s.nodes[i].el.line).or_insert(0) += 1;
        }
    }
    let heads: Vec<usize> = (0..s.nodes.len())
        .filter(|&i| s.visible(i) && is_text(s, i) && heading_name(s, i) && !s.ancestors(i).iter().any(|&a| s.nodes[a].el.is_interactive()) && per_line.get(&s.nodes[i].el.line).copied().unwrap_or(0) == 1 && s.nodes[i].el.font_size + 0.01 >= body)
        .collect();
    let Some(&main) = heads.iter().max_by(|&&a, &&b| s.nodes[a].el.font_size.partial_cmp(&s.nodes[b].el.font_size).unwrap().then(b.cmp(&a))) else { return };
    let largest = (0..s.nodes.len()).filter(|&i| s.visible(i) && is_text(s, i)).map(|i| s.nodes[i].el.font_size).fold(0.0, f32::max);
    let up = |v: f32| -> f32 {
        let mut t: Vec<f32> = c.cx.type_sizes.iter().map(|x| x.1).filter(|x| *x >= v - 0.01).collect();
        t.sort_by(|a, b| a.partial_cmp(b).unwrap());
        t.first().copied().unwrap_or_else(|| (v / 2.0).ceil() * 2.0)
    };
    for &h in &heads {
        let e = &s.nodes[h].el;
        if e.font_size + 0.01 >= need {
            continue;
        }
        let is_main = h == main && largest < need;
        if !is_main && e.weight >= body_w + 200.0 {
            continue;
        }
        let target = up(need);
        let msg = if is_main {
            format!("the screen's heading {} is {} px, less than 1.2x the {} px body text; nothing on the screen stands out", describe(s, h), fmt_px(e.font_size), fmt_px(body))
        } else {
            format!("heading {} is {} px / {} next to {} px / {} body text, so it reads as body text", describe(s, h), fmt_px(e.font_size), e.weight as i32, fmt_px(body), body_w as i32)
        };
        let fix = if is_main { format!("set size={} on {}", fmt_px(target), leaf_name(&s.nodes[h].path)) } else { format!("set size={} or weight={} on {}", fmt_px(target), ((body_w + 200.0).min(900.0)) as i32, leaf_name(&s.nodes[h].path)) };
        let r = content_box(s, h).unwrap_or(s.nodes[h].rect);
        if let Some(d) = c.push(h, "hierarchy", Severity::Warning, r, msg, fix, Some(need - e.font_size)) {
            d.tag = format!("heading {} vs body {}", fmt_px(e.font_size), fmt_px(body));
        }
    }
}

fn sizes(c: &mut Ctx) {
    let s = c.s;
    let mut counts: Vec<(f32, Vec<usize>)> = Vec::new();
    for i in 0..s.nodes.len() {
        if !s.visible(i) || !is_text(s, i) {
            continue;
        }
        let f = (s.nodes[i].el.font_size * 2.0).round() / 2.0;
        match counts.iter_mut().find(|x| same(x.0, f)) {
            Some(x) => x.1.push(i),
            None => counts.push((f, vec![i])),
        }
    }
    if counts.len() <= 6 {
        return;
    }
    counts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let lines = |v: &Vec<usize>| v.iter().map(|&i| s.nodes[i].el.line).collect::<HashSet<_>>().len();
    let mut merges: Vec<(f32, f32, Vec<usize>)> = Vec::new();
    let mut taken: HashMap<usize, bool> = HashMap::new();
    for k in 0..counts.len() - 1 {
        let (a, b) = (&counts[k], &counts[k + 1]);
        if b.0 - a.0 > 2.01 || taken.contains_key(&k) || taken.contains_key(&(k + 1)) {
            continue;
        }
        let (from, to) = if lines(&a.1) <= lines(&b.1) { (a, b) } else { (b, a) };
        merges.push((from.0, to.0, from.1.clone()));
        taken.insert(k, true);
        taken.insert(k + 1, true);
    }
    let list = counts.iter().map(|x| fmt_px(x.0)).collect::<Vec<_>>().join(", ");
    let msg = format!("{} font sizes on one screen ({}); a clear type scale uses at most 6", counts.len(), list);
    let fix = if merges.is_empty() {
        "drop the least used sizes and reuse the nearest remaining ones".to_string()
    } else {
        format!("merge {}", merges.iter().map(|m| format!("{} into {}", fmt_px(m.0), fmt_px(m.1))).collect::<Vec<_>>().join(", "))
    };
    let focus: Vec<usize> = match merges.first() {
        Some(m) => m.2.clone(),
        None => counts.iter().min_by_key(|x| x.1.len()).map(|x| x.1.clone()).unwrap_or_default(),
    };
    let Some(&first) = focus.first() else { return };
    let r = content_box(s, first).unwrap_or(s.nodes[first].rect);
    let marks: Vec<Mark> = merges.iter().flat_map(|m| m.2.iter()).skip(1).filter_map(|&i| content_box(s, i)).map(Mark::Ref).collect();
    if let Some(d) = c.push(first, "hierarchy", Severity::Warning, r, msg, fix, Some(counts.len() as f32)) {
        d.tag = format!("{} sizes", counts.len());
        d.marks = marks;
    }
}

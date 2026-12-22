use super::*;
use crate::model::Dir;
use crate::value::fmt_px;

fn overlap_allowed(s: &Scene, i: usize, stop: Option<usize>) -> bool {
    let mut cur = Some(i);
    while let Some(c) = cur {
        if Some(c) == stop {
            break;
        }
        if s.nodes[c].el.overlap_ok {
            return true;
        }
        cur = s.nodes[c].parent;
    }
    false
}

fn content_hit(s: &Scene, i: usize, x: Rect) -> Option<usize> {
    (i..s.nodes.len()).take_while(|&j| j == i || s.is_ancestor(i, j)).find(|&j| {
        matches!(s.nodes[j].el.kind, Kind::Text | Kind::Icon)
            && s.visible(j)
            && has_content(s, j)
            && visible_band(s, j).iter().any(|r| r.intersect(&x).map(|k| k.w > 1.0 && k.h > 1.0).unwrap_or(false))
    })
}

fn pulled_together(s: &Scene, p: usize, a: usize, b: usize, x: Rect) -> bool {
    let e = &s.nodes[p].el;
    if e.gap >= 0.0 || !matches!(e.dir, Dir::Row | Dir::Col) || s.nodes[a].el.abs || s.nodes[b].el.abs {
        return false;
    }
    let along = if e.dir == Dir::Row { x.w } else { x.h };
    along <= -e.gap + 0.5 && content_hit(s, a, x).is_none()
}

pub(crate) fn check_overlap(c: &mut Ctx) {
    let s = c.s;
    let mut pairs: HashSet<(usize, usize)> = HashSet::new();
    let mut found: Vec<(usize, usize, Rect)> = Vec::new();
    let mut layered: Vec<(usize, Vec<usize>, Rect)> = Vec::new();
    for p in 0..s.nodes.len() {
        let pn = &s.nodes[p];
        if pn.el.dir == Dir::Stack || !s.visible(p) {
            continue;
        }
        let kids: Vec<usize> = pn.children.iter().copied().filter(|&k| s.visible(k)).collect();
        for (ai, &a) in kids.iter().enumerate() {
            for &b in &kids[ai + 1..] {
                if overlap_allowed(s, a, None) || overlap_allowed(s, b, None) {
                    continue;
                }
                let (na, nb) = (&s.nodes[a], &s.nodes[b]);
                let Some(x) = na.rect.intersect(&nb.rect) else { continue };
                if x.w <= 0.5 || x.h <= 0.5 {
                    continue;
                }
                if pulled_together(s, p, a, b, x) {
                    continue;
                }
                if na.el.abs || nb.el.abs {
                    if !has_content(s, a) || !has_content(s, b) {
                        continue;
                    }
                    let parea = pn.rect.area().max(1.0);
                    if na.rect.area() >= 0.9 * parea || nb.rect.area() >= 0.9 * parea {
                        continue;
                    }
                    let (layer, under) = if nb.el.abs { (b, a) } else { (a, b) };
                    let Some(hit) = content_hit(s, under, x).or_else(|| content_hit(s, layer, x).map(|_| under)) else { continue };
                    let under = hit;
                    pairs.insert((a, b));
                    match layered.iter_mut().find(|e| e.0 == layer) {
                        Some(e) => {
                            e.1.push(under);
                            e.2 = e.2.union(&x);
                        }
                        None => layered.push((layer, vec![under], x)),
                    }
                    continue;
                }
                pairs.insert((a, b));
                found.push((a, b, x));
            }
        }
    }
    let leaves: Vec<usize> = (0..s.nodes.len())
        .filter(|&i| matches!(s.nodes[i].el.kind, Kind::Text | Kind::Icon) && s.visible(i) && has_content(s, i))
        .collect();
    for (ai, &a) in leaves.iter().enumerate() {
        for &b in &leaves[ai + 1..] {
            if s.is_ancestor(a, b) || s.is_ancestor(b, a) {
                continue;
            }
            let both_text = s.nodes[a].el.kind == Kind::Text && s.nodes[b].el.kind == Kind::Text;
            let l = lca(s, a, b);
            if let Some(l) = l {
                if s.nodes[l].el.dir == Dir::Stack && !both_text {
                    continue;
                }
            }
            if overlap_allowed(s, a, None) || overlap_allowed(s, b, None) {
                continue;
            }
            let ra = visible_band(s, a);
            let rb = visible_band(s, b);
            let mut hit: Option<Rect> = None;
            for x in &ra {
                for y in &rb {
                    if let Some(i) = x.intersect(y) {
                        if i.w > 1.0 && i.h > 1.0 {
                            hit = Some(match hit {
                                Some(h) => h.union(&i),
                                None => i,
                            });
                        }
                    }
                }
            }
            if let Some(h) = hit {
                let covered = pairs.iter().any(|&(x, y)| {
                    (x == a || s.is_ancestor(x, a)) && (y == b || s.is_ancestor(y, b)) || (x == b || s.is_ancestor(x, b)) && (y == a || s.is_ancestor(y, a))
                });
                if !covered {
                    pairs.insert((a, b));
                    found.push((a, b, h));
                }
            }
        }
    }
    for (layer, unders, x) in layered {
        if s.ignored(layer, "overlap") || unders.iter().any(|&u| s.ignored(u, "overlap")) {
            continue;
        }
        let names: Vec<String> = unders.iter().take(3).map(|&u| describe(s, u)).collect();
        let more = if unders.len() > 3 { format!(" and {} more", unders.len() - 3) } else { String::new() };
        let msg = format!("{} covers {}{} ({}x{} px)", describe(s, layer), names.join(" and "), more, fmt_px(x.w), fmt_px(x.h));
        let fix = "move the absolutely positioned layer (x/y), put deliberate layering in a stack, or mark it overlap=ok".to_string();
        let other = s.nodes[unders[0]].path.clone();
        if let Some(d) = c.push(layer, "overlap", Severity::Error, x, msg, fix, Some(x.w.min(x.h))) {
            d.other = Some(other);
            d.tag = format!("overlap {}x{}", fmt_px(x.w), fmt_px(x.h));
        }
    }
    for (a, b, x) in found {
        if s.ignored(a, "overlap") || s.ignored(b, "overlap") {
            continue;
        }
        let (na, nb) = (&s.nodes[a], &s.nodes[b]);
        let fix = if na.el.abs || nb.el.abs {
            "move the absolutely positioned layer (x/y), put deliberate layering in a stack, or mark it overlap=ok".to_string()
        } else {
            "the overlap comes from content spilling out of its box; fix the overflow first or add spacing".to_string()
        };
        let msg = format!("{} overlaps {} by {}x{} px", describe(s, a), describe(s, b), fmt_px(x.w), fmt_px(x.h));
        let other = nb.path.clone();
        let mut key_node = a;
        if c.reported.contains(&(a, "overlap")) {
            key_node = b;
        }
        if let Some(d) = c.push(key_node, "overlap", Severity::Error, x, msg, fix, Some(x.w.min(x.h))) {
            d.other = Some(if key_node == a { other } else { na.path.clone() });
            d.tag = format!("overlap {}x{}", fmt_px(x.w), fmt_px(x.h));
        }
    }
}

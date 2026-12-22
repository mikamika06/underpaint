use super::*;
use crate::model::{Align, Dir, Justify};
use crate::value::SizeSpec;
use std::collections::HashMap;

fn name_of(s: &Scene, i: usize) -> String {
    leaf_name(&s.nodes[i].path).to_string()
}

pub(crate) fn look(s: &Scene, i: usize) -> String {
    let e = &s.nodes[i].el;
    let fill = e.fill.as_ref().filter(|p| p.is_visible()).map(|p| p.average().hex()).unwrap_or_default();
    let stroke = e.stroke.map(|(w, c)| format!("{}{}", fmt_px(w), c.hex())).unwrap_or_default();
    format!("{}|{}|{}", fill, stroke, e.shadows.len())
}

pub(crate) fn emphasised(s: &Scene, k: usize, group: &[usize]) -> bool {
    let r = s.nodes[k].rect;
    if r.w < 120.0 || r.h < 120.0 {
        return false;
    }
    let mine = look(s, k);
    let others: Vec<String> = group.iter().filter(|&&g| g != k).map(|&g| look(s, g)).collect();
    if others.is_empty() || others.iter().any(|o| *o == mine) {
        return false;
    }
    let first = &others[0];
    others.iter().all(|o| o == first)
}

pub(crate) fn check_rhythm(c: &mut Ctx) {
    mixed_gaps(c);
    grid_cells(c);
    touching(c);
    card_radii(c);
    controls(c);
    instance_heights(c);
    row_heights(c);
}

fn main_gaps(s: &Scene, p: usize) -> Vec<(f32, usize, usize)> {
    let pn = &s.nodes[p];
    let row = pn.el.dir == Dir::Row;
    let kids: Vec<usize> = flow_kids(s, p).into_iter().filter(|&k| !is_spacer(s, k)).collect();
    kids.windows(2)
        .map(|w| {
            let (a, b) = (s.nodes[w[0]].rect, s.nodes[w[1]].rect);
            (if row { b.x - a.right() } else { b.y - a.bottom() }, w[0], w[1])
        })
        .collect()
}

fn padded_apart(s: &Scene, p: usize) -> bool {
    let row = s.nodes[p].el.dir == Dir::Row;
    let keys: &[&str] = if row { &["pl", "px", "pad"] } else { &["pt", "py", "pad"] };
    let kids: Vec<usize> = flow_kids(s, p).into_iter().filter(|&k| !is_spacer(s, k)).collect();
    kids.len() >= 4 && kids[1..].iter().all(|&k| !has_paint(s, k) && s.nodes[k].el.authored.iter().any(|(key, v)| keys.contains(&key.as_str()) && *v > 0.5))
}

fn ink_gaps(s: &Scene, p: usize) -> Vec<(f32, usize, usize)> {
    let row = s.nodes[p].el.dir == Dir::Row;
    let kids: Vec<(usize, Rect)> = flow_kids(s, p).into_iter().filter(|&k| !is_spacer(s, k)).filter_map(|k| ink_extent(s, k).map(|(r, _)| (k, r))).collect();
    kids.windows(2).map(|w| (if row { w[1].1.x - w[0].1.right() } else { w[1].1.y - w[0].1.bottom() }, w[0].0, w[1].0)).collect()
}

fn gap_mark(s: &Scene, a: usize, b: usize, row: bool, g: f32) -> Mark {
    let (ra, rb) = (s.nodes[a].rect, s.nodes[b].rect);
    if row {
        let y = (ra.y.max(rb.y) + ra.bottom().min(rb.bottom())) / 2.0;
        Mark::Measure { from: (ra.right(), y), to: (rb.x, y), label: fmt_px(g) }
    } else {
        let x = (ra.x.max(rb.x) + ra.right().min(rb.right())) / 2.0;
        Mark::Measure { from: (x, ra.bottom()), to: (x, rb.y), label: fmt_px(g) }
    }
}

fn mixed_gaps(c: &mut Ctx) {
    let s = c.s;
    for p in 0..s.nodes.len() {
        let pn = &s.nodes[p];
        if !s.visible(p) || !matches!(pn.el.kind, Kind::Frame | Kind::Screen) || matches!(pn.el.dir, Dir::Stack | Dir::Grid | Dir::None) || pn.el.wrap {
            continue;
        }
        if !matches!(pn.el.justify, Justify::Start | Justify::Center | Justify::End) {
            continue;
        }
        let gaps = if pn.el.gap < 0.5 && padded_apart(s, p) { ink_gaps(s, p) } else { main_gaps(s, p) };
        if gaps.len() < 3 {
            continue;
        }
        let vals: Vec<f32> = gaps.iter().map(|g| g.0).collect();
        if let Some((_, cnt)) = mode_of(&vals) {
            if cnt >= 2 {
                continue;
            }
        }
        let mut distinct: Vec<f32> = Vec::new();
        for &v in &vals {
            if !distinct.iter().any(|d| same(*d, v)) {
                distinct.push(v);
            }
        }
        if distinct.len() < 3 {
            continue;
        }
        let lo = vals.iter().copied().fold(f32::INFINITY, f32::min);
        let hi = vals.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        if lo <= 0.5 || hi > 1.6 * lo || hi - lo < 2.0 {
            continue;
        }
        let mut sorted = vals.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let pick = round_to(sorted[sorted.len() / 2], s.grid.max(1.0));
        distinct.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let list = distinct.iter().map(|v| fmt_px(*v)).collect::<Vec<_>>().join(", ");
        let msg = format!("the {} gaps between the children of {} are all different ({} px); pick one spacing value", gaps.len(), describe(s, p), list);
        let fix = format!("set gap={} on {} and remove the spacers or extra padding between its children", fmt_px(pick), name_of(s, p));
        let row = pn.el.dir == Dir::Row;
        let marks: Vec<Mark> = gaps.iter().map(|&(g, a, b)| gap_mark(s, a, b, row, g)).collect();
        if let Some(d) = c.push(p, "rhythm", Severity::Warning, pn.rect, msg, fix, Some(hi - lo)) {
            d.tag = format!("gaps {}", list);
            d.marks = marks;
        }
    }
}

fn ink_extent(s: &Scene, i: usize) -> Option<(Rect, bool)> {
    let mut r: Option<Rect> = None;
    let mut painted = false;
    for k in subtree(s, i) {
        if !s.visible(k) {
            continue;
        }
        let n = &s.nodes[k];
        let b = if is_text(s, k) {
            content_box(s, k)
        } else if n.el.kind == Kind::Image {
            painted = true;
            Some(n.rect)
        } else if n.el.kind == Kind::Icon {
            Some(n.rect)
        } else if has_fill_or_stroke(s, k) && n.rect.w > 0.5 && n.rect.h > 0.5 {
            painted = true;
            Some(n.rect)
        } else {
            None
        };
        if let Some(b) = b {
            r = Some(match r {
                Some(a) => a.union(&b),
                None => b,
            });
        }
    }
    r.map(|r| (r, painted))
}

fn facing_painted(s: &Scene, i: usize, row: bool, edge: f32, toward_start: bool) -> bool {
    subtree(s, i).into_iter().any(|k| {
        if !s.visible(k) {
            return false;
        }
        let n = &s.nodes[k];
        let painted = n.el.kind == Kind::Image || (has_fill_or_stroke(s, k) && n.rect.w > 2.0 && n.rect.h > 2.0);
        if !painted {
            return false;
        }
        let v = if row {
            if toward_start {
                n.rect.x
            } else {
                n.rect.right()
            }
        } else if toward_start {
            n.rect.y
        } else {
            n.rect.bottom()
        };
        (v - edge).abs() < 1.0
    })
}

fn touching(c: &mut Ctx) {
    let s = c.s;
    for p in 0..s.nodes.len() {
        let pn = &s.nodes[p];
        if !s.visible(p) || !matches!(pn.el.kind, Kind::Frame | Kind::Screen) || matches!(pn.el.dir, Dir::Stack | Dir::None) {
            continue;
        }
        let grid = pn.el.dir == Dir::Grid;
        let pairs: Vec<(usize, usize, bool)> = if grid { grid_pairs(s, p) } else { flow_kids(s, p).windows(2).map(|w| (w[0], w[1], pn.el.dir == Dir::Row)).collect() };
        for (a, b, row) in pairs {
            if is_spacer(s, a) || is_spacer(s, b) {
                continue;
            }
            let (Some((ea, _)), Some((eb, _))) = (ink_extent(s, a), ink_extent(s, b)) else { continue };
            let gap = if row { eb.x - ea.right() } else { eb.y - ea.bottom() };
            if !(-0.5..4.0).contains(&gap) {
                continue;
            }
            let a_text = is_text(s, a);
            let b_text = is_text(s, b);
            if a_text == b_text {
                continue;
            }
            let (t, blk) = if a_text { (a, b) } else { (b, a) };
            let edge = if a_text {
                if row {
                    eb.x
                } else {
                    eb.y
                }
            } else if row {
                ea.right()
            } else {
                ea.bottom()
            };
            if !facing_painted(s, blk, row, edge, a_text) {
                continue;
            }
            let others: Vec<f32> = if grid { Vec::new() } else { main_gaps(s, p) }.iter().map(|g| g.0).filter(|g| (8.0..=48.0).contains(g)).collect();
            let want = mode_of(&others).map(|m| m.0).unwrap_or(if s.nodes[t].el.font_size <= 14.0 { 8.0 } else { 16.0 });
            let msg = format!("{} touches {} ({} px apart); text needs room from the block next to it", describe(s, t), describe(s, blk), fmt_px(gap.max(0.0)));
            let fix = if grid {
                format!("set {}={} on {}", if row { "colgap" } else { "rowgap" }, fmt_px(want), name_of(s, p))
            } else if pn.el.gap < 0.5 {
                format!("set gap={} on {} (now 0)", fmt_px(want), name_of(s, p))
            } else {
                format!("add space between them: a spacer h={} or a larger gap on {}", fmt_px(want), name_of(s, p))
            };
            let r = ea.union(&eb);
            let mark = if row {
                let y = (ea.y.max(eb.y) + ea.bottom().min(eb.bottom())) / 2.0;
                Mark::Measure { from: (ea.right(), y), to: (eb.x, y), label: fmt_px(gap.max(0.0)) }
            } else {
                let x = (ea.x.max(eb.x) + ea.right().min(eb.right())) / 2.0;
                Mark::Measure { from: (x, ea.bottom()), to: (x, eb.y), label: fmt_px(gap.max(0.0)) }
            };
            if let Some(d) = c.push(t, "rhythm", Severity::Warning, r, msg, fix, Some(gap.max(0.0))) {
                d.other = Some(s.nodes[blk].path.clone());
                d.tag = format!("touching {}px", fmt_px(gap.max(0.0)));
                d.marks.push(mark);
            }
        }
    }
}

fn grid_pairs(s: &Scene, p: usize) -> Vec<(usize, usize, bool)> {
    let kids: Vec<usize> = flow_kids(s, p).into_iter().filter(|&k| !is_spacer(s, k)).collect();
    let mut out = Vec::new();
    for &a in &kids {
        let ra = s.nodes[a].rect;
        for row in [true, false] {
            let next = kids
                .iter()
                .copied()
                .filter(|&b| {
                    let rb = s.nodes[b].rect;
                    if row {
                        rb.x >= ra.x + ra.w / 2.0 && rb.y < ra.bottom() && rb.bottom() > ra.y
                    } else {
                        rb.y >= ra.y + ra.h / 2.0 && rb.x < ra.right() && rb.right() > ra.x
                    }
                })
                .min_by(|&x, &y| {
                    let (rx, ry) = (s.nodes[x].rect, s.nodes[y].rect);
                    if row { rx.x.partial_cmp(&ry.x).unwrap() } else { rx.y.partial_cmp(&ry.y).unwrap() }
                });
            if let Some(b) = next {
                out.push((a, b, row));
            }
        }
    }
    out
}

fn tracks(s: &Scene, cards: &[usize], horizontal: bool) -> Vec<Vec<usize>> {
    let span = |k: usize| {
        let r = s.nodes[k].rect;
        if horizontal { (r.x, r.right()) } else { (r.y, r.bottom()) }
    };
    let mut sorted = cards.to_vec();
    sorted.sort_by(|&a, &b| span(a).0.partial_cmp(&span(b).0).unwrap());
    let mut out: Vec<Vec<usize>> = Vec::new();
    let mut end = f32::NEG_INFINITY;
    for k in sorted {
        let (from, to) = span(k);
        match out.last_mut() {
            Some(t) if from < end - 0.5 => t.push(k),
            _ => out.push(vec![k]),
        }
        end = end.max(to);
    }
    out
}

fn grid_cells(c: &mut Ctx) {
    let s = c.s;
    for p in 0..s.nodes.len() {
        let pn = &s.nodes[p];
        if !s.visible(p) || pn.el.dir != Dir::Grid {
            continue;
        }
        let cards: Vec<usize> = flow_kids(s, p).into_iter().filter(|&k| is_card(s, k) && s.nodes[k].el.self_align.is_none() && s.nodes[k].el.span <= 1 && s.nodes[k].el.rowspan <= 1).collect();
        if cards.len() < 2 || !same_kind(s, &cards) {
            continue;
        }
        for row in tracks(s, &cards, false) {
            let hug: Vec<usize> = row.into_iter().filter(|&k| matches!(s.nodes[k].el.h, SizeSpec::Hug)).collect();
            if hug.len() < 2 {
                continue;
            }
            let hs: Vec<f32> = hug.iter().map(|&k| s.nodes[k].rect.h).collect();
            let lo = hs.iter().copied().fold(f32::INFINITY, f32::min);
            let hi = hs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            if hi - lo <= 2.0 || hi - lo > 0.25 * hi {
                continue;
            }
            let short = hug[hs.iter().position(|h| same(*h, lo)).unwrap_or(0)];
            let list = hs.iter().map(|h| fmt_px(*h)).collect::<Vec<_>>().join(", ");
            let msg = format!("the cards in one row of {} have different heights ({} px) because they hug their content", describe(s, p), list);
            let fix = format!("set h=fill on the cards in {} so each row shares the tallest height", name_of(s, p));
            if let Some(d) = c.push(short, "rhythm", Severity::Warning, s.nodes[short].rect, msg, fix, Some(hi - lo)) {
                d.other = Some(s.nodes[p].path.clone());
                d.tag = format!("heights {}", list);
                d.marks = hug.iter().map(|&k| Mark::Ref(s.nodes[k].rect)).collect();
            }
        }
        let equal = pn.el.cols.windows(2).all(|w| format!("{:?}", w[0]) == format!("{:?}", w[1]));
        let groups = if equal { vec![cards.clone()] } else { tracks(s, &cards, true) };
        for g in groups {
            let hi = g.iter().map(|&k| s.nodes[k].rect.w).fold(0.0, f32::max);
            let Some(&wide) = g.iter().find(|&&k| same(s.nodes[k].rect.w, hi)) else { continue };
            for &k in &g {
                let w = s.nodes[k].rect.w;
                if hi - w <= 2.0 {
                    continue;
                }
                let gap = pn.el.col_gap.unwrap_or(pn.el.gap);
                let msg = format!("{} is {} px narrower than {} in the same grid, so the gutter beside it looks wider than the {} px column gap", describe(s, k), fmt_px(hi - w), describe(s, wide), fmt_px(gap));
                let fix = format!("set w=fill on {}", name_of(s, k));
                if let Some(d) = c.push(k, "rhythm", Severity::Warning, s.nodes[k].rect, msg, fix, Some(hi - w)) {
                    d.other = Some(s.nodes[wide].path.clone());
                    d.tag = format!("width {} vs {}", fmt_px(w), fmt_px(hi));
                    d.marks.push(Mark::Ref(s.nodes[wide].rect));
                }
            }
        }
    }
}

fn same_kind(s: &Scene, cards: &[usize]) -> bool {
    let sig0 = super::spacing::signature_kinds(s, cards[0]);
    let set0 = kind_set(s, cards[0]);
    cards.iter().all(|&k| super::spacing::signature_kinds(s, k) == sig0)
        || cards.iter().all(|&k| s.nodes[k].el.component.is_some() && s.nodes[k].el.component == s.nodes[cards[0]].el.component)
        || cards.iter().all(|&k| flow_kids(s, k).len() >= 3 && kind_set(s, k) == set0)
}

fn eff_radius(s: &Scene, i: usize) -> f32 {
    let n = &s.nodes[i];
    let r = n.el.radius.iter().copied().fold(0.0, f32::max);
    r.min(n.rect.w.min(n.rect.h) / 2.0)
}

fn is_card(s: &Scene, i: usize) -> bool {
    let n = &s.nodes[i];
    n.el.kind == Kind::Frame && has_fill_or_stroke(s, i) && n.rect.w >= 48.0 && n.rect.h >= 48.0 && !n.children.is_empty() && !n.el.is_interactive()
}

fn card_radii(c: &mut Ctx) {
    let s = c.s;
    let all: Vec<f32> = (0..s.nodes.len()).filter(|&i| s.visible(i) && is_card(s, i)).map(|i| eff_radius(s, i)).collect();
    let screen_mode = mode_of(&all).map(|m| m.0);
    for p in 0..s.nodes.len() {
        if !s.visible(p) || s.nodes[p].el.dir == Dir::Stack {
            continue;
        }
        let cards: Vec<usize> = flow_kids(s, p).into_iter().filter(|&k| is_card(s, k)).collect();
        if cards.len() < 2 {
            continue;
        }
        let kinds0 = super::spacing::signature_kinds(s, cards[0]);
        if s.nodes[p].el.dir != Dir::Row && !cards.iter().all(|&k| super::spacing::signature_kinds(s, k) == kinds0) {
            continue;
        }
        let vals: Vec<f32> = cards.iter().map(|&k| eff_radius(s, k)).collect();
        let lo = vals.iter().copied().fold(f32::INFINITY, f32::min);
        let hi = vals.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        if hi - lo <= 1.0 {
            continue;
        }
        let target = match mode_of(&vals) {
            Some((m, cnt)) if cnt >= 2 => m,
            _ => match screen_mode {
                Some(m) if vals.iter().any(|v| same(*v, m)) => m,
                _ => hi,
            },
        };
        let Some(&rk) = cards.iter().zip(vals.iter()).find(|(_, v)| same(**v, target)).map(|(k, _)| k) else { continue };
        for (&k, &v) in cards.iter().zip(vals.iter()) {
            if same(v, target) || c.reported.contains(&(k, "spacing")) {
                continue;
            }
            let msg = format!("{} has radius {} next to {} with radius {}; sibling cards should share one radius", describe(s, k), fmt_px(v), describe(s, rk), fmt_px(target));
            let fix = format!("set radius={} on {}", fmt_px(target), name_of(s, k));
            if let Some(d) = c.push(k, "rhythm", Severity::Warning, s.nodes[k].rect, msg, fix, Some((v - target).abs())) {
                d.other = Some(s.nodes[rk].path.clone());
                d.tag = format!("radius {} vs {}", fmt_px(v), fmt_px(target));
                d.marks.push(Mark::Ref(s.nodes[rk].rect));
            }
        }
    }
}

fn is_control(s: &Scene, i: usize) -> bool {
    let n = &s.nodes[i];
    if !matches!(n.el.role.as_deref(), Some("button")) || !has_fill_or_stroke(s, i) || first_text(s, i).is_none() || n.rect.h > 64.0 {
        return false;
    }
    !subtree(s, i).into_iter().skip(1).any(|k| s.visible(k) && (matches!(s.nodes[k].el.w, SizeSpec::Fill) || s.nodes[k].el.grow.map(|g| g > 0.0).unwrap_or(false)))
}

fn controls(c: &mut Ctx) {
    let s = c.s;
    let all: Vec<f32> = (0..s.nodes.len()).filter(|&i| s.visible(i) && is_control(s, i)).map(|i| s.nodes[i].rect.h).collect();
    let screen_mode = mode_of(&all).map(|m| m.0);
    for p in 0..s.nodes.len() {
        if !s.visible(p) || s.nodes[p].el.dir != Dir::Row {
            continue;
        }
        let ctl: Vec<usize> = flow_kids(s, p).into_iter().filter(|&k| is_control(s, k)).collect();
        if ctl.len() < 2 {
            continue;
        }
        let hs: Vec<f32> = ctl.iter().map(|&k| s.nodes[k].rect.h).collect();
        let lo = hs.iter().copied().fold(f32::INFINITY, f32::min);
        let hi = hs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        if hi - lo <= 1.0 {
            continue;
        }
        let target = match mode_of(&hs) {
            Some((m, cnt)) if cnt >= 2 => m,
            _ => match screen_mode {
                Some(m) if hs.iter().any(|v| same(*v, m)) => m,
                _ => hi,
            },
        };
        let Some(&rk) = ctl.iter().zip(hs.iter()).find(|(_, v)| same(**v, target)).map(|(k, _)| k) else { continue };
        for (&k, &h) in ctl.iter().zip(hs.iter()) {
            if same(h, target) {
                continue;
            }
            let mut fixes = vec![format!("h={}", fmt_px(target))];
            let (ra, rb) = (eff_radius(s, k), eff_radius(s, rk));
            let pill_b = rb >= s.nodes[rk].rect.h / 2.0 - 0.5;
            let mut extra = String::new();
            if (ra - rb).abs() > 1.0 {
                fixes.push(if pill_b { "radius=full".to_string() } else { format!("radius={}", fmt_px(rb)) });
                extra = format!(" and radius {} vs {}", fmt_px(ra), fmt_px(rb));
            }
            let msg = format!("{} is {} px tall next to {} at {} px{}; buttons side by side should match", describe(s, k), fmt_px(h), describe(s, rk), fmt_px(target), extra);
            let fix = format!("set {} on {}", fixes.join(" "), name_of(s, k));
            if let Some(d) = c.push(k, "rhythm", Severity::Warning, s.nodes[k].rect, msg, fix, Some((h - target).abs())) {
                d.other = Some(s.nodes[rk].path.clone());
                d.tag = format!("height {} vs {}", fmt_px(h), fmt_px(target));
                d.marks.push(Mark::Ref(s.nodes[rk].rect));
                let r = s.nodes[k].rect;
                let rr = s.nodes[rk].rect;
                let y = if (r.y - rr.y).abs() < 0.5 { r.bottom() } else { r.y };
                let y2 = if (r.y - rr.y).abs() < 0.5 { rr.bottom() } else { rr.y };
                let x = r.right() + 4.0;
                d.marks.push(Mark::Measure { from: (x, y), to: (x, y2), label: fmt_px((h - target).abs()) });
            }
        }
    }
}

fn structure(s: &Scene, i: usize) -> String {
    subtree(s, i)
        .into_iter()
        .filter(|&k| s.visible(k))
        .map(|k| {
            let n = &s.nodes[k];
            match &n.text {
                Some(t) if n.el.kind == Kind::Text => format!("t{}", t.lines.len()),
                _ => n.el.kind.as_str().chars().next().unwrap_or('?').to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join("")
}

fn height_cause(s: &Scene, a: usize, b: usize) -> Option<String> {
    let (ea, eb) = (&s.nodes[a].el, &s.nodes[b].el);
    if let (SizeSpec::Fixed(ha), SizeSpec::Fixed(hb)) = (ea.h, eb.h) {
        if (ha - hb).abs() > 0.5 {
            return Some(format!("set h={} on {} (now {})", fmt_px(ha), leaf_name(&s.nodes[b].path), fmt_px(hb)));
        }
    }
    let sa = subtree(s, a);
    let sb = subtree(s, b);
    for (&x, &y) in sa.iter().zip(sb.iter()).skip(1) {
        let (nx, ny) = (&s.nodes[x], &s.nodes[y]);
        if let (SizeSpec::Fixed(hx), SizeSpec::Fixed(hy)) = (nx.el.h, ny.el.h) {
            if (hx - hy).abs() > 0.5 {
                return Some(format!("set h={} on {} (now {})", fmt_px(hx), rel_path(&s.nodes[b].path, &ny.path).unwrap_or(&ny.path), fmt_px(hy)));
            }
        }
        if (nx.el.font_size - ny.el.font_size).abs() > 0.5 && nx.el.kind == Kind::Text {
            return Some(format!("set size={} on {} (now {})", fmt_px(nx.el.font_size), rel_path(&s.nodes[b].path, &ny.path).unwrap_or(&ny.path), fmt_px(ny.el.font_size)));
        }
        for (k, pi) in [("pt", 0usize), ("pb", 2usize)] {
            if (nx.el.pad[pi] - ny.el.pad[pi]).abs() > 0.5 {
                return Some(format!("set {}={} on {} (now {})", k, fmt_px(nx.el.pad[pi]), rel_path(&s.nodes[b].path, &ny.path).unwrap_or(&ny.path), fmt_px(ny.el.pad[pi])));
            }
        }
        if (nx.el.gap - ny.el.gap).abs() > 0.5 && nx.el.dir == Dir::Col {
            return Some(format!("set gap={} on {} (now {})", fmt_px(nx.el.gap), rel_path(&s.nodes[b].path, &ny.path).unwrap_or(&ny.path), fmt_px(ny.el.gap)));
        }
    }
    None
}

fn instance_heights(c: &mut Ctx) {
    let s = c.s;
    let mut by_comp: HashMap<String, Vec<usize>> = HashMap::new();
    for i in 0..s.nodes.len() {
        if let Some(name) = &s.nodes[i].el.component {
            if s.visible(i) && s.nodes[i].el.kind == Kind::Frame && s.nodes[i].parent.map(|p| s.nodes[p].el.dir != Dir::None).unwrap_or(true) {
                by_comp.entry(format!("{}\u{0}{}", name, s.nodes[i].parent.unwrap_or(0))).or_default().push(i);
            }
        }
    }
    let mut keys: Vec<String> = by_comp.keys().cloned().collect();
    keys.sort();
    for key in keys {
        let g = by_comp[&key].clone();
        let name = key.split('\u{0}').next().unwrap_or("").to_string();
        if g.len() < 3 {
            continue;
        }
        let hs: Vec<f32> = g.iter().map(|&k| s.nodes[k].rect.h).collect();
        let Some((mode, cnt)) = mode_of(&hs) else { continue };
        if cnt < 2 {
            continue;
        }
        let refs: Vec<usize> = g.iter().zip(hs.iter()).filter(|(_, h)| same(**h, mode)).map(|(k, _)| *k).collect();
        for (&k, &h) in g.iter().zip(hs.iter()) {
            if same(h, mode) || (h - mode).abs() <= 1.0 || (h - mode).abs() > 0.5 * mode || first_text(s, k).is_none() {
                continue;
            }
            if emphasised(s, k, &g) || subtree(s, k).iter().any(|&x| c.reported.contains(&(x, "spacing")) || c.reported.contains(&(x, "rhythm"))) {
                continue;
            }
            let st = structure(s, k);
            let Some(&rk) = refs.iter().find(|&&r| structure(s, r) == st) else { continue };
            let fix = height_cause(s, rk, k).unwrap_or_else(|| format!("make it {} px tall like the others", fmt_px(mode)));
            let msg = format!("{} is {} px tall where {} other {} instances are {} px", describe(s, k), fmt_px(h), cnt, name, fmt_px(mode));
            if let Some(d) = c.push(k, "rhythm", Severity::Warning, s.nodes[k].rect, msg, fix, Some((h - mode).abs())) {
                d.other = Some(s.nodes[rk].path.clone());
                d.tag = format!("height {} vs {}", fmt_px(h), fmt_px(mode));
                d.marks.push(Mark::Ref(s.nodes[rk].rect));
            }
        }
    }
}

fn kind_set(s: &Scene, k: usize) -> Vec<&'static str> {
    let mut v: Vec<&'static str> = flow_kids(s, k).into_iter().map(|c| s.nodes[c].el.kind.as_str()).collect();
    v.sort();
    v.dedup();
    v
}

fn row_heights(c: &mut Ctx) {
    let s = c.s;
    for p in 0..s.nodes.len() {
        let pn = &s.nodes[p];
        if !s.visible(p) || pn.el.dir != Dir::Row || pn.el.align == Align::Stretch || pn.el.wrap {
            continue;
        }
        let cards: Vec<usize> = flow_kids(s, p).into_iter().filter(|&k| is_card(s, k) && matches!(s.nodes[k].el.h, SizeSpec::Hug) && s.nodes[k].el.self_align.is_none()).collect();
        if cards.len() < 2 {
            continue;
        }
        let sig0 = super::spacing::signature_kinds(s, cards[0]);
        let set0 = kind_set(s, cards[0]);
        let w0 = s.nodes[cards[0]].rect.w;
        let same_kind = cards.iter().all(|&k| super::spacing::signature_kinds(s, k) == sig0)
            || cards.iter().all(|&k| s.nodes[k].el.component.is_some() && s.nodes[k].el.component == s.nodes[cards[0]].el.component)
            || cards.iter().all(|&k| (s.nodes[k].rect.w - w0).abs() <= 2.0 && flow_kids(s, k).len() >= 3 && kind_set(s, k) == set0);
        if !same_kind {
            continue;
        }
        let hs: Vec<f32> = cards.iter().map(|&k| s.nodes[k].rect.h).collect();
        let lo = hs.iter().copied().fold(f32::INFINITY, f32::min);
        let hi = hs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        if hi - lo <= 2.0 || hi - lo > 0.25 * hi {
            continue;
        }
        let odd: Vec<usize> = match mode_of(&hs) {
            Some((m, cnt)) if cnt >= 2 => cards.iter().zip(hs.iter()).filter(|(_, h)| !same(**h, m)).map(|(k, _)| *k).collect(),
            _ => vec![],
        };
        if odd.len() == 1 && emphasised(s, odd[0], &cards) {
            continue;
        }
        let list = hs.iter().map(|h| fmt_px(*h)).collect::<Vec<_>>().join(", ");
        let msg = format!("the cards in {} have different heights ({} px) because they hug their content", describe(s, p), list);
        let fix = format!("set align=stretch on {} so the cards share the tallest height ({} px)", name_of(s, p), fmt_px(hi));
        if cards.iter().any(|&k| c.reported.contains(&(k, "rhythm"))) {
            continue;
        }
        let short = cards[hs.iter().position(|h| same(*h, lo)).unwrap_or(0)];
        let marks: Vec<Mark> = cards.iter().map(|&k| Mark::Ref(s.nodes[k].rect)).collect();
        if let Some(d) = c.push(short, "rhythm", Severity::Warning, s.nodes[short].rect, msg, fix, Some(hi - lo)) {
            d.other = Some(s.nodes[p].path.clone());
            d.tag = format!("heights {}", list);
            d.marks = marks;
        }
    }
}

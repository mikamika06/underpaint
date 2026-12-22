use super::*;
use crate::model::{Align, Dir, Justify, TextAlign};
use crate::value::SizeSpec;
use std::collections::HashMap;

const NEAR_LO: f32 = 0.6;
const NEAR_HI: f32 = 3.5;

fn near(d: f32) -> bool {
    let a = d.abs();
    (NEAR_LO..=NEAR_HI).contains(&a)
}

fn align_word(a: Align) -> &'static str {
    match a {
        Align::Start => "start",
        Align::Center => "center",
        Align::End => "end",
        Align::Stretch => "stretch",
        Align::Baseline => "baseline",
    }
}

fn name_of(s: &Scene, i: usize) -> String {
    leaf_name(&s.nodes[i].path).to_string()
}

pub(crate) fn check_align(c: &mut Ctx) {
    cross_axis(c);
    baselines(c);
    control_centre(c);
    detached(c);
    columns(c);
    cousins(c);
}

fn glyph_box(s: &Scene, k: usize) -> Option<Rect> {
    let n = &s.nodes[k];
    if n.el.kind == Kind::Icon {
        return Some(n.rect);
    }
    if n.el.kind != Kind::Frame || n.rect.h > 56.0 || subtree_has_text(s, k) {
        return None;
    }
    let icons: Vec<usize> = subtree(s, k).into_iter().filter(|&d| s.nodes[d].el.kind == Kind::Icon).collect();
    if icons.len() != 1 || subtree(s, k).iter().any(|&d| d != k && matches!(s.nodes[d].el.kind, Kind::Image | Kind::Rect)) {
        return None;
    }
    if has_paint(s, k) {
        Some(n.rect)
    } else {
        Some(s.nodes[icons[0]].rect)
    }
}

fn cross_axis(c: &mut Ctx) {
    let s = c.s;
    for p in 0..s.nodes.len() {
        let pn = &s.nodes[p];
        if !s.visible(p) || pn.el.dir != Dir::Row || !matches!(pn.el.kind, Kind::Frame | Kind::Screen) || !matches!(pn.el.align, Align::Start | Align::End) {
            continue;
        }
        let kids = flow_kids(s, p);
        for &k in &kids {
            if s.nodes[k].el.self_align.is_some() {
                continue;
            }
            let Some(ir) = glyph_box(s, k) else { continue };
            let mut best: Option<(usize, f32)> = None;
            for &o in &kids {
                if o == k {
                    continue;
                }
                let t = if is_text(s, o) {
                    o
                } else if s.nodes[o].el.kind == Kind::Frame && !has_paint(s, o) {
                    match first_text(s, o) {
                        Some(t) => t,
                        None => continue,
                    }
                } else {
                    continue;
                };
                if best.map(|b| s.nodes[t].el.font_size > b.1).unwrap_or(true) {
                    best = Some((t, s.nodes[t].el.font_size));
                }
            }
            let Some((t, _)) = best else { continue };
            let Some(tc) = first_line_centre(s, t) else { continue };
            let ic = ir.y + ir.h / 2.0;
            let dy = ic - tc;
            if dy.abs() <= 3.0 {
                continue;
            }
            let lines = s.nodes[t].text.as_ref().map(|x| x.lines.len()).unwrap_or(1);
            let lh = s.nodes[t].text.as_ref().map(|x| x.line_height).unwrap_or(20.0);
            let msg = format!(
                "{} sits {} px {} the centre of {} (row {} uses align={})",
                describe(s, k),
                fmt_px(dy.abs()),
                if dy < 0.0 { "above" } else { "below" },
                describe(s, t),
                name_of(s, p),
                align_word(pn.el.align)
            );
            let fix = if lines <= 1 && kids.iter().all(|&o| o == k || s.nodes[o].rect.h <= s.nodes[t].rect.h + 0.5 || first_text(s, o) == Some(t)) {
                format!("set align=center on {}", name_of(s, p))
            } else {
                format!("centre the icon on the first line: wrap it in a row h={} align=center", fmt_px(lh))
            };
            let pr = pn.rect;
            if let Some(d) = c.push(k, "align", Severity::Warning, ir, msg, fix, Some(dy.abs())) {
                d.other = Some(s.nodes[t].path.clone());
                d.tag = format!("off-centre {}px", fmt_px(dy.abs()));
                d.marks.push(Mark::Guide { from: (pr.x, tc), to: (pr.right(), tc) });
                d.marks.push(Mark::Measure { from: (ir.right() + 3.0, tc), to: (ir.right() + 3.0, ic), label: fmt_px(dy.abs()) });
            }
        }
    }
}

fn baselines(c: &mut Ctx) {
    let s = c.s;
    for p in 0..s.nodes.len() {
        let pn = &s.nodes[p];
        if !s.visible(p) || pn.el.dir != Dir::Row || pn.el.align == Align::Baseline || !matches!(pn.el.kind, Kind::Frame | Kind::Screen) {
            continue;
        }
        let kids = flow_kids(s, p);
        for w in kids.windows(2) {
            let (a, b) = (w[0], w[1]);
            if !is_text(s, a) || !is_text(s, b) || s.nodes[a].el.self_align.is_some() || s.nodes[b].el.self_align.is_some() {
                continue;
            }
            let (fa, fb) = (s.nodes[a].el.font_size, s.nodes[b].el.font_size);
            if (fa - fb).abs() < 2.0 {
                continue;
            }
            let (Some(ia), Some(ib)) = (content_box(s, a), content_box(s, b)) else { continue };
            let gap = ib.x - ia.right();
            if gap > 16.0_f32.max(0.5 * fa.max(fb)) {
                continue;
            }
            let (Some(ba), Some(bb)) = (baseline(s, a), baseline(s, b)) else { continue };
            let d = bb - ba;
            if d.abs() <= 1.5 {
                continue;
            }
            let (small, big, bs, bg) = if fa < fb { (a, b, ba, bb) } else { (b, a, bb, ba) };
            let msg = format!(
                "{} sits {} px {} the baseline of {} (row {} uses align={}; mixed text sizes need align=baseline)",
                describe(s, small),
                fmt_px(d.abs()),
                if bs > bg { "below" } else { "above" },
                describe(s, big),
                name_of(s, p),
                align_word(pn.el.align)
            );
            let fix = format!("set align=baseline on {}", name_of(s, p));
            let r = content_box(s, small).unwrap_or(s.nodes[small].rect);
            let ra = s.nodes[a].rect.union(&s.nodes[b].rect);
            if let Some(df) = c.push(small, "align", Severity::Warning, r, msg, fix, Some(d.abs())) {
                df.other = Some(s.nodes[big].path.clone());
                df.tag = format!("baseline {}px", fmt_px(d.abs()));
                df.marks.push(Mark::Guide { from: (ra.x, bg), to: (ra.right(), bg) });
                df.marks.push(Mark::Measure { from: (r.right() + 3.0, bg), to: (r.right() + 3.0, bs), label: fmt_px(d.abs()) });
            }
        }
    }
}

fn control_centre(c: &mut Ctx) {
    let s = c.s;
    for i in 0..s.nodes.len() {
        let n = &s.nodes[i];
        if !s.visible(i) || !matches!(n.el.role.as_deref(), Some("button") | Some("icon-button")) || !has_fill_or_stroke(s, i) {
            continue;
        }
        if n.rect.h > 72.0 || n.rect.h < 8.0 {
            continue;
        }
        let sub = subtree(s, i);
        if sub.iter().skip(1).any(|&k| s.visible(k) && s.nodes[k].el.abs) {
            continue;
        }
        if sub.iter().skip(1).any(|&k| s.visible(k) && s.nodes[k].children.is_empty() && matches!(s.nodes[k].el.kind, Kind::Rect | Kind::Frame) && has_paint(s, k)) {
            continue;
        }
        let boxes: Vec<Rect> = sub.iter().skip(1).filter_map(|&k| content_box(s, k)).collect();
        let Some(u) = boxes.iter().copied().reduce(|a, b| a.union(&b)) else { continue };
        let r = n.rect;
        if !r.contains(&u, 0.5) {
            continue;
        }
        let dy = (u.y + u.h / 2.0) - (r.y + r.h / 2.0);
        let fills = sub.iter().skip(1).any(|&k| s.visible(k) && (matches!(s.nodes[k].el.w, SizeSpec::Fill) || s.nodes[k].el.grow.map(|g| g > 0.0).unwrap_or(false)));
        let texts = sub.iter().skip(1).filter(|&&k| s.visible(k) && is_text(s, k)).count();
        let compact = !fills && (matches!(n.el.w, SizeSpec::Hug) || n.el.justify == Justify::Center || (texts <= 1 && boxes.len() <= 2 && r.w <= 2.5 * u.w));
        let spread = n.el.justify == Justify::Between || n.el.justify == Justify::Around || n.el.justify == Justify::Evenly;
        let dx = (u.x + u.w / 2.0) - (r.x + r.w / 2.0);
        let vert = dy.abs() > 2.0;
        let horiz = compact && !spread && dx.abs() > 3.0;
        if !vert && !horiz {
            continue;
        }
        let what = if boxes.len() == 1 { first_text(s, i).map(|t| describe(s, t)).unwrap_or_else(|| "its content".into()) } else { "its content".into() };
        let mut parts = Vec::new();
        if vert {
            parts.push(format!("{} px {}", fmt_px(dy.abs()), if dy > 0.0 { "below" } else { "above" }));
        }
        if horiz {
            parts.push(format!("{} px {}", fmt_px(dx.abs()), if dx > 0.0 { "right of" } else { "left of" }));
        }
        let msg = format!("{} sits {} the centre of {}", what, parts.join(" and "), describe(s, i));
        let row = n.el.dir == Dir::Row;
        let mut fixes = Vec::new();
        let (pt, pb, pl, pr) = (n.el.pad[0], n.el.pad[2], n.el.pad[3], n.el.pad[1]);
        if vert {
            if (pt - pb).abs() > 0.5 && ((pt - pb) / 2.0 - dy).abs() < 1.0 {
                fixes.push(format!("pt={} pb={}", fmt_px((pt + pb) / 2.0), fmt_px((pt + pb) / 2.0)));
            } else if row || n.el.dir == Dir::Stack {
                fixes.push("align=center".to_string());
            } else {
                fixes.push("justify=center".to_string());
            }
        }
        if horiz {
            if (pl - pr).abs() > 0.5 && ((pl - pr) / 2.0 - dx).abs() < 1.0 {
                fixes.push(format!("pl={} pr={}", fmt_px((pl + pr) / 2.0), fmt_px((pl + pr) / 2.0)));
            } else if row || n.el.dir == Dir::Stack {
                fixes.push("justify=center".to_string());
            } else {
                fixes.push("align=center".to_string());
            }
        }
        let fix = format!("set {} on {}", fixes.join(" "), name_of(s, i));
        let cx0 = r.x + r.w / 2.0;
        let cy0 = r.y + r.h / 2.0;
        let amount = dy.abs().max(if horiz { dx.abs() } else { 0.0 });
        if let Some(d) = c.push(i, "align", Severity::Warning, r, msg, fix, Some(amount)) {
            d.tag = format!("off-centre {}px", fmt_px(amount));
            d.marks.push(Mark::Ref(u));
            if vert {
                d.marks.push(Mark::Guide { from: (r.x, cy0), to: (r.right(), cy0) });
                d.marks.push(Mark::Measure { from: (u.right() + 3.0, cy0), to: (u.right() + 3.0, cy0 + dy), label: fmt_px(dy.abs()) });
            }
            if horiz {
                d.marks.push(Mark::Guide { from: (cx0, r.y), to: (cx0, r.bottom()) });
            }
        }
    }
}

fn detached(c: &mut Ctx) {
    let s = c.s;
    for i in 1..s.nodes.len() {
        let n = &s.nodes[i];
        if !s.visible(i) || !n.el.abs || !has_fill_or_stroke(s, i) || n.rect.h > 48.0 || first_text(s, i).is_none() {
            continue;
        }
        let Some(p) = n.parent else { continue };
        if s.nodes[p].el.kind == Kind::Screen {
            continue;
        }
        let (r, pr) = (n.rect, s.nodes[p].rect);
        let hover = r.x < pr.right() && r.right() > pr.x;
        let vover = r.y < pr.bottom() && r.bottom() > pr.y;
        let (gap, side) = if hover && r.bottom() <= pr.y + 0.5 {
            (pr.y - r.bottom(), "above")
        } else if hover && r.y >= pr.bottom() - 0.5 {
            (r.y - pr.bottom(), "below")
        } else if vover && r.right() <= pr.x + 0.5 {
            (pr.x - r.right(), "left of")
        } else if vover && r.x >= pr.right() - 0.5 {
            (r.x - pr.right(), "right of")
        } else {
            continue;
        };
        if !(1.0..=40.0).contains(&gap) {
            continue;
        }
        let half = (if side == "above" || side == "below" { r.h } else { r.w } / 2.0).round();
        let fix = match side {
            "above" => format!("let it sit on the edge: set y=-{} on {}", fmt_px(half), name_of(s, i)),
            "below" => format!("let it sit on the edge: set y={} on {}", fmt_px(pr.h - half), name_of(s, i)),
            "left of" => format!("let it sit on the edge: set x=-{} on {}", fmt_px(half), name_of(s, i)),
            _ => format!("let it sit on the edge: set x={} on {}", fmt_px(pr.w - half), name_of(s, i)),
        };
        let msg = format!("{} floats {} px {} {}, detached from it", describe(s, i), fmt_px(gap), side, describe(s, p));
        if let Some(d) = c.push(i, "align", Severity::Warning, r, msg, fix, Some(gap)) {
            d.other = Some(s.nodes[p].path.clone());
            d.tag = format!("detached {}px", fmt_px(gap));
            d.marks.push(Mark::Ref(pr));
            let mid = (r.x.max(pr.x) + r.right().min(pr.right())) / 2.0;
            match side {
                "above" => d.marks.push(Mark::Measure { from: (mid, r.bottom()), to: (mid, pr.y), label: fmt_px(gap) }),
                "below" => d.marks.push(Mark::Measure { from: (mid, pr.bottom()), to: (mid, r.y), label: fmt_px(gap) }),
                _ => {}
            }
        }
    }
}

fn lead_x(s: &Scene, i: usize, depth: usize) -> Option<(f32, usize)> {
    if depth > 12 || !s.visible(i) {
        return None;
    }
    let n = &s.nodes[i];
    match n.el.kind {
        Kind::Text => {
            if !is_text(s, i) || n.el.text_align != TextAlign::Left {
                return None;
            }
            Some((n.rect.x, i))
        }
        Kind::Icon | Kind::Image => Some((n.rect.x, i)),
        Kind::Rect => {
            if has_paint(s, i) && n.rect.h > 2.0 && n.rect.w > 2.0 {
                Some((n.rect.x, i))
            } else {
                None
            }
        }
        Kind::Frame | Kind::Screen => {
            if has_paint(s, i) {
                return Some((n.rect.x, i));
            }
            if n.el.dir == Dir::Stack {
                return None;
            }
            if n.el.dir == Dir::Row && n.el.justify != Justify::Start && n.el.justify != Justify::Between {
                return None;
            }
            if n.el.dir == Dir::Col && !matches!(n.el.align, Align::Start | Align::Stretch) {
                return None;
            }
            let kids = flow_kids(s, i);
            let first = *kids.iter().find(|&&k| !is_spacer(s, k))?;
            lead_x(s, first, depth + 1)
        }
    }
}

fn chain_pad(s: &Scene, top: usize, leaf: usize) -> Option<(usize, f32)> {
    let mut cur = s.nodes[leaf].parent;
    let mut found: Option<(usize, f32)> = None;
    while let Some(p) = cur {
        if s.nodes[p].el.pad[3] > 0.0 && found.is_none() {
            found = Some((p, s.nodes[p].el.pad[3]));
        }
        if p == top {
            break;
        }
        cur = s.nodes[p].parent;
    }
    if leaf == top {
        return None;
    }
    found.filter(|(p, _)| *p == top || s.is_ancestor(top, *p))
}

fn columns(c: &mut Ctx) {
    let s = c.s;
    for p in 0..s.nodes.len() {
        let pn = &s.nodes[p];
        if !s.visible(p) || pn.el.dir != Dir::Col || !matches!(pn.el.kind, Kind::Frame | Kind::Screen) || !matches!(pn.el.align, Align::Start | Align::Stretch) {
            continue;
        }
        let kids: Vec<usize> = flow_kids(s, p).into_iter().filter(|&k| !is_spacer(s, k)).collect();
        let vals: Vec<(usize, f32, usize)> = kids.iter().filter_map(|&k| lead_x(s, k, 0).map(|(x, leaf)| (k, x, leaf))).collect();
        if vals.len() < 3 {
            continue;
        }
        let xs: Vec<f32> = vals.iter().map(|v| v.1).collect();
        let Some((mode, cnt)) = mode_of(&xs) else { continue };
        if cnt < 2 {
            continue;
        }
        let reference = vals.iter().find(|v| same(v.1, mode)).copied();
        for &(k, x, leaf) in &vals {
            let d = x - mode;
            if !near(d) {
                continue;
            }
            if c.reported.contains(&(k, "spacing")) || c.reported.contains(&(leaf, "spacing")) {
                continue;
            }
            let mut fix = format!("move it {} px {} to x={}", fmt_px(d.abs()), if d > 0.0 { "left" } else { "right" }, fmt_px(mode));
            if let Some((frame, pl)) = chain_pad(s, k, leaf) {
                let want = pl - d;
                if want >= 0.0 {
                    fix = format!("set pl={} on {} (now {})", fmt_px(want), name_of(s, frame), fmt_px(pl));
                }
            }
            let msg = format!(
                "{} starts at x={}, {} px {} the left edge the other {} items in {} share",
                describe(s, leaf),
                fmt_px(x),
                fmt_px(d.abs()),
                if d > 0.0 { "right of" } else { "left of" },
                cnt,
                name_of(s, p)
            );
            let lr = content_box(s, leaf).unwrap_or(s.nodes[leaf].rect);
            let top = s.nodes[p].rect.y;
            let bottom = s.nodes[p].rect.bottom();
            if let Some(df) = c.push(leaf, "align", Severity::Warning, lr, msg, fix, Some(d.abs())) {
                if let Some(rf) = reference {
                    df.other = Some(s.nodes[rf.2].path.clone());
                }
                df.tag = format!("edge {}px off", fmt_px(d.abs()));
                df.marks.push(Mark::Guide { from: (mode, top), to: (mode, bottom) });
                let y = lr.y + lr.h / 2.0;
                df.marks.push(Mark::Measure { from: (mode, y), to: (x, y), label: fmt_px(d.abs()) });
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Anchor {
    Start,
    Centre,
    End,
}

fn spread(v: &[f32]) -> f32 {
    let lo = v.iter().copied().fold(f32::INFINITY, f32::min);
    let hi = v.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    hi - lo
}

fn explain(s: &Scene, ref_member: usize, odd_member: usize, rel: &str, horizontal: bool) -> Option<String> {
    let segs: Vec<&str> = rel.split('/').collect();
    let mut a = ref_member;
    let mut b = odd_member;
    for seg in segs {
        let na = s.nodes[a].children.iter().copied().find(|&k| s.nodes[k].path.rsplit('/').next() == Some(seg))?;
        let nb = s.nodes[b].children.iter().copied().find(|&k| s.nodes[k].path.rsplit('/').next() == Some(seg))?;
        let off = |p: usize, k: usize| if horizontal { s.nodes[k].rect.x - s.nodes[p].rect.x } else { s.nodes[k].rect.y - s.nodes[p].rect.y };
        if (off(a, na) - off(b, nb)).abs() > 0.5 {
            let (ea, eb) = (&s.nodes[a].el, &s.nodes[b].el);
            let pi = if horizontal { 3 } else { 0 };
            if (ea.pad[pi] - eb.pad[pi]).abs() > 0.5 {
                let key = if horizontal { "pl" } else { "pt" };
                return Some(format!("set {}={} on {} (now {}), as in {}", key, fmt_px(ea.pad[pi]), leaf_or_path(s, b), fmt_px(eb.pad[pi]), leaf_or_path(s, a)));
            }
            let ka: Vec<usize> = flow_kids(s, a);
            let kb: Vec<usize> = flow_kids(s, b);
            let ia = ka.iter().position(|&k| k == na)?;
            let ib = kb.iter().position(|&k| k == nb)?;
            for (pa, pb) in ka[..ia].iter().zip(kb[..ib].iter()) {
                let (wa, wb) = if horizontal { (s.nodes[*pa].rect.w, s.nodes[*pb].rect.w) } else { (s.nodes[*pa].rect.h, s.nodes[*pb].rect.h) };
                if (wa - wb).abs() > 0.5 {
                    let key = if horizontal { "w" } else { "h" };
                    return Some(format!("set {}={} on {} (now {}), as in {}", key, fmt_px(wa), leaf_or_path(s, *pb), fmt_px(wb), leaf_or_path(s, *pa)));
                }
            }
            if (ea.gap - eb.gap).abs() > 0.5 {
                return Some(format!("set gap={} on {} (now {}), as in {}", fmt_px(ea.gap), leaf_or_path(s, b), fmt_px(eb.gap), leaf_or_path(s, a)));
            }
            return None;
        }
        a = na;
        b = nb;
    }
    None
}

fn leaf_or_path(s: &Scene, i: usize) -> String {
    let p = &s.nodes[i].path;
    let mut it = p.rsplitn(3, '/');
    let last = it.next().unwrap_or("");
    match it.next() {
        Some(parent) => format!("{}/{}", parent, last),
        None => last.to_string(),
    }
}

fn cousin_groups(s: &Scene) -> Vec<Vec<usize>> {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for p in 0..s.nodes.len() {
        if !s.visible(p) {
            continue;
        }
        let kids: Vec<usize> = s.nodes[p].children.iter().copied().filter(|&k| s.visible(k) && s.nodes[k].el.kind == Kind::Frame && !s.nodes[k].children.is_empty()).collect();
        let mut by: HashMap<String, Vec<usize>> = HashMap::new();
        for &k in &kids {
            by.entry(super::spacing::signature(s, k)).or_default().push(k);
        }
        let mut keys: Vec<String> = by.keys().cloned().collect();
        keys.sort();
        for key in keys {
            if by[&key].len() >= 3 {
                groups.push(by[&key].clone());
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
        if g.len() >= 3 && !groups.iter().any(|x| *x == g) {
            groups.push(g);
        }
    }
    groups
}

fn cousins(c: &mut Ctx) {
    let s = c.s;
    let mut flagged_members: Vec<usize> = Vec::new();
    for g in cousin_groups(s) {
        let mut rels: Vec<String> = Vec::new();
        let mut table: HashMap<String, Vec<(usize, usize)>> = HashMap::new();
        for &m in &g {
            for k in subtree(s, m).into_iter().skip(1) {
                if !s.visible(k) || s.nodes[k].el.abs {
                    continue;
                }
                if !(is_content(s, k) || (has_fill_or_stroke(s, k) && s.nodes[k].rect.w > 2.0 && s.nodes[k].rect.h > 2.0)) {
                    continue;
                }
                let Some(rel) = rel_path(&s.nodes[m].path, &s.nodes[k].path) else { continue };
                if !table.contains_key(rel) {
                    rels.push(rel.to_string());
                }
                table.entry(rel.to_string()).or_default().push((m, k));
            }
        }
        for rel in rels {
            let rows = &table[&rel];
            if rows.len() < 3 {
                continue;
            }
            for horizontal in [true, false] {
                let get = |m: usize, k: usize, a: Anchor| -> f32 {
                    let mr = s.nodes[m].rect;
                    let kr = content_box(s, k).unwrap_or(s.nodes[k].rect);
                    if horizontal {
                        match a {
                            Anchor::Start => kr.x - mr.x,
                            Anchor::Centre => kr.x + kr.w / 2.0 - (mr.x + mr.w / 2.0),
                            Anchor::End => mr.right() - kr.right(),
                        }
                    } else {
                        match a {
                            Anchor::Start => kr.y - mr.y,
                            Anchor::Centre => kr.y + kr.h / 2.0 - (mr.y + mr.h / 2.0),
                            Anchor::End => mr.bottom() - kr.bottom(),
                        }
                    }
                };
                let mut best: Option<(Anchor, Vec<f32>, f32)> = None;
                for a in [Anchor::Start, Anchor::Centre, Anchor::End] {
                    let v: Vec<f32> = rows.iter().map(|&(m, k)| get(m, k, a)).collect();
                    let sp = spread(&v);
                    if best.as_ref().map(|b| sp < b.2 - 0.01).unwrap_or(true) {
                        best = Some((a, v, sp));
                    }
                }
                let Some((anchor, vals, sp)) = best else { continue };
                if sp < NEAR_LO || sp > NEAR_HI + 0.01 {
                    continue;
                }
                let Some((mode, cnt)) = mode_of(&vals) else { continue };
                if cnt < 2 || cnt * 2 < rows.len() {
                    continue;
                }
                let reference = rows.iter().zip(vals.iter()).find(|(_, v)| same(**v, mode)).map(|(r, _)| *r);
                for (&(m, k), &v) in rows.iter().zip(vals.iter()) {
                    let d = v - mode;
                    if !near(d) || flagged_members.contains(&m) {
                        continue;
                    }
                    if c.reported.contains(&(m, "spacing")) || subtree(s, m).iter().any(|&x| c.reported.contains(&(x, "spacing"))) {
                        continue;
                    }
                    let dir = if horizontal { if (d > 0.0) == (anchor != Anchor::End) { "right" } else { "left" } } else if (d > 0.0) == (anchor != Anchor::End) {
                        "lower"
                    } else {
                        "higher"
                    };
                    let what = match (horizontal, anchor) {
                        (true, Anchor::Start) => "left edge",
                        (true, Anchor::End) => "right edge",
                        (false, Anchor::Start) => "top",
                        (false, Anchor::End) => "bottom",
                        _ => "centre",
                    };
                    let msg = format!("{} in {} is {} px {} than the same layer in {} other {}; its {} misses the shared line", describe(s, k), name_of(s, m), fmt_px(d.abs()), dir, cnt, if s.nodes[m].el.component.is_some() { "instances" } else { "rows" }, what);
                    let fix = reference
                        .and_then(|(rm, _)| explain(s, rm, m, &rel, horizontal))
                        .unwrap_or_else(|| format!("move it {} px {}", fmt_px(d.abs()), if horizontal { if dir == "right" { "left" } else { "right" } } else if dir == "lower" { "up" } else { "down" }));
                    let kr = content_box(s, k).unwrap_or(s.nodes[k].rect);
                    if let Some(df) = c.push(k, "align", Severity::Warning, kr, msg, fix, Some(d.abs())) {
                        if let Some((_, rk)) = reference {
                            df.other = Some(s.nodes[rk].path.clone());
                            let rr = content_box(s, rk).unwrap_or(s.nodes[rk].rect);
                            df.marks.push(Mark::Ref(rr));
                            if horizontal {
                                let lx = match anchor {
                                    Anchor::Start => kr.x - d,
                                    Anchor::End => kr.right() + d,
                                    Anchor::Centre => kr.x + kr.w / 2.0 - d,
                                };
                                let y0 = rr.y.min(kr.y);
                                let y1 = rr.bottom().max(kr.bottom());
                                df.marks.push(Mark::Guide { from: (lx, y0), to: (lx, y1) });
                            } else {
                                let ly = match anchor {
                                    Anchor::Start => kr.y - d,
                                    Anchor::End => kr.bottom() + d,
                                    Anchor::Centre => kr.y + kr.h / 2.0 - d,
                                };
                                df.marks.push(Mark::Guide { from: (kr.x - 8.0, ly), to: (kr.right() + 8.0, ly) });
                            }
                        }
                        df.tag = format!("{}px off", fmt_px(d.abs()));
                        flagged_members.push(m);
                    }
                }
            }
        }
    }
}

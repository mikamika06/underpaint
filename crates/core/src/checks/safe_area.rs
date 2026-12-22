use super::*;
use crate::value::SizeSpec;

pub(crate) fn insets(w: f32, h: f32) -> Option<(f32, f32)> {
    let (wi, hi) = (w.round() as i32, h.round() as i32);
    let known = match (wi, hi) {
        (375, 667) | (320, 568) | (414, 736) => Some((20.0, 0.0)),
        (375, 812) | (390, 844) | (428, 926) | (360, 780) => Some((47.0, 34.0)),
        (393, 852) | (430, 932) | (402, 874) | (440, 956) => Some((54.0, 34.0)),
        (360, 800) | (412, 915) | (412, 892) | (384, 854) | (360, 740) | (411, 891) | (412, 917) => Some((24.0, 16.0)),
        _ => None,
    };
    if known.is_some() {
        return known;
    }
    if !(320.0..=440.0).contains(&w) {
        return None;
    }
    let ratio = h / w;
    if ratio >= 2.0 && ratio <= 2.4 {
        Some((47.0, 34.0))
    } else if (1.6..2.0).contains(&ratio) {
        Some((20.0, 0.0))
    } else {
        None
    }
}

fn is_time(t: &str) -> bool {
    let t = t.trim();
    let Some((a, b)) = t.split_once(':') else { return false };
    !a.is_empty() && a.len() <= 2 && a.chars().all(|c| c.is_ascii_digit()) && b.len() >= 2 && b[..2].chars().all(|c| c.is_ascii_digit())
}

fn in_status_frame(s: &Scene, i: usize) -> bool {
    let mut cur = Some(i);
    while let Some(k) = cur {
        let n = leaf_name(&s.nodes[k].path).to_ascii_lowercase();
        if n.contains("status") || n == "statusbar" || n == "notch" || n == "island" || n.contains("homeindicator") || n.contains("home-indicator") {
            return true;
        }
        cur = s.nodes[k].parent;
    }
    false
}

fn glyph_rect(s: &Scene, i: usize) -> Option<Rect> {
    let n = &s.nodes[i];
    match n.el.kind {
        Kind::Text if is_text(s, i) => text_band(s, i).into_iter().reduce(|a, b| a.union(&b)),
        Kind::Icon => Some(n.rect),
        Kind::Image => {
            let screen_area = s.w * s.h;
            if n.rect.w >= 0.9 * s.w || n.rect.area() >= 0.25 * screen_area {
                None
            } else {
                Some(n.rect)
            }
        }
        _ if n.el.is_interactive() => Some(n.rect),
        _ => None,
    }
}

fn pad_owner(s: &Scene, i: usize, side: usize) -> Option<usize> {
    let mut cur = s.nodes[i].parent;
    while let Some(p) = cur {
        if s.nodes[p].el.pad[side] > 0.0 {
            return Some(p);
        }
        cur = s.nodes[p].parent;
    }
    None
}

pub(crate) fn check_safe_area(c: &mut Ctx) {
    let s = c.s;
    if !matches!(s.nodes[0].el.h, SizeSpec::Fixed(_)) {
        return;
    }
    let Some((top, bottom)) = insets(s.w, s.h) else { return };
    let items: Vec<(usize, Rect)> = (1..s.nodes.len()).filter(|&i| s.visible(i) && !in_status_frame(s, i)).filter_map(|i| glyph_rect(s, i).map(|r| (i, r))).collect();
    let status_drawn = items.iter().any(|&(i, r)| r.y < top && is_text(s, i) && is_time(s.nodes[i].el.text.as_deref().unwrap_or("")));
    let mut reported_ancestors: Vec<usize> = Vec::new();
    for (band, edge) in [("top", top), ("bottom", s.h - bottom)] {
        if (band == "top" && (status_drawn || top <= 0.0)) || (band == "bottom" && bottom <= 0.0) {
            continue;
        }
        let hits: Vec<(usize, Rect)> = items
            .iter()
            .copied()
            .filter(|&(_, r)| {
                if band == "top" {
                    r.y < edge - 0.5 && r.bottom() > 0.0
                } else {
                    r.bottom() > edge + 0.5 && r.y < s.h
                }
            })
            .filter(|&(i, _)| !items.iter().any(|&(a, _)| a != i && s.is_ancestor(a, i) && s.nodes[a].el.is_interactive()))
            .collect();
        let hits: Vec<(usize, Rect)> = hits.into_iter().filter(|&(_, r)| if band == "top" { edge - r.y >= 4.0 } else { r.bottom() - edge >= 4.0 }).collect();
        let Some(&(first, fr)) = hits.first() else { continue };
        if reported_ancestors.contains(&first) {
            continue;
        }
        reported_ancestors.push(first);
        let depth = if band == "top" { hits.iter().map(|h| edge - h.1.y).fold(0.0, f32::max) } else { hits.iter().map(|h| h.1.bottom() - edge).fold(0.0, f32::max) };
        let more = if hits.len() > 1 { format!(" and {} more", hits.len() - 1) } else { String::new() };
        let msg = if band == "top" {
            format!("{}{} sit{} under the {} px status bar of a {}x{} phone", describe(s, first), more, if hits.len() > 1 { "" } else { "s" }, fmt_px(top), fmt_px(s.w), fmt_px(s.h))
        } else {
            format!("{}{} sit{} in the {} px home-indicator area at the bottom of a {}x{} phone", describe(s, first), more, if hits.len() > 1 { "" } else { "s" }, fmt_px(bottom), fmt_px(s.w), fmt_px(s.h))
        };
        let side = if band == "top" { 0 } else { 2 };
        let shift = round_to(depth + 0.49, 1.0).max(1.0);
        let fix = match pad_owner(s, first, side) {
            Some(p) => {
                let cur = s.nodes[p].el.pad[side];
                let want = (cur + shift).max(if band == "top" { top + 8.0 } else { bottom + 8.0 });
                let want = (want / 4.0).ceil() * 4.0;
                if band == "top" {
                    format!("set pt={} on {} (now {}), or draw a status bar row (\"9:41\") in the top {} px", fmt_px(want), leaf_name(&s.nodes[p].path), fmt_px(cur), fmt_px(top))
                } else {
                    format!("set pb={} on {} (now {}) so it clears the home indicator", fmt_px(want), leaf_name(&s.nodes[p].path), fmt_px(cur))
                }
            }
            None => {
                if band == "top" {
                    format!("move the content down by {} px, or draw a status bar row (\"9:41\") in the top {} px", fmt_px(shift), fmt_px(top))
                } else {
                    format!("move it up by {} px so it clears the home indicator", fmt_px(shift))
                }
            }
        };
        let marks: Vec<Mark> = std::iter::once(Mark::Guide { from: (0.0, edge), to: (s.w, edge) }).chain(hits.iter().skip(1).map(|h| Mark::Ref(h.1))).collect();
        if let Some(d) = c.push(first, "safe-area", Severity::Warning, fr, msg, fix, Some(depth)) {
            d.tag = if band == "top" { format!("status bar {}px", fmt_px(depth)) } else { format!("home indicator {}px", fmt_px(depth)) };
            d.marks = marks;
        }
    }
}

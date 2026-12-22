use super::*;
use crate::model::Dir;
use crate::value::SizeSpec;

pub(crate) fn check_syntax(c: &mut Ctx) {
    for d in &c.s.diags {
        let idx = c.s.nodes.iter().position(|n| n.path == d.path).unwrap_or(0);
        let rect = if idx == 0 && d.path.is_empty() { Rect::default() } else { c.s.nodes[idx].rect };
        c.out.push(Defect {
            id: String::new(),
            check: "syntax",
            severity: if d.error { Severity::Error } else { Severity::Warning },
            path: if d.path.is_empty() { c.s.name.clone() } else { d.path.clone() },
            other: None,
            line: d.line,
            rect,
            message: d.msg.clone(),
            fix: String::new(),
            px: None,
            ratio: None,
            needed: None,
            tag: "syntax".into(),
            marks: Vec::new(),
        });
    }
}

pub(crate) fn check_glyphs(c: &mut Ctx, engine: &TextEngine) {
    let s = c.s;
    for i in 0..s.nodes.len() {
        let n = &s.nodes[i];
        if n.el.kind != Kind::Text || !s.visible(i) {
            continue;
        }
        let Some(t) = n.el.text.as_deref() else { continue };
        let missing = engine.missing_chars(t);
        if missing.is_empty() {
            continue;
        }
        let list: String = missing.iter().take(6).collect::<Vec<_>>().iter().map(|ch| ch.to_string()).collect::<Vec<_>>().join(" ");
        let msg = format!("{} uses characters the bundled Inter font cannot draw ({}); they render as empty boxes", describe(s, i), list);
        let fix = "use an icon (icon \"...\") instead of emoji or symbols, or remove the characters".to_string();
        let r = ink(s, i);
        if let Some(d) = c.push(i, "syntax", Severity::Error, r, msg, fix, None) {
            d.tag = "missing glyph".into();
        }
    }
}

pub(crate) fn check_overflow(c: &mut Ctx) {
    let s = c.s;
    let screen = Rect::new(0.0, 0.0, s.w, s.h);
    for i in 1..s.nodes.len() {
        if !s.visible(i) {
            continue;
        }
        let n = &s.nodes[i];
        let Some(p) = n.parent else { continue };
        let pn = &s.nodes[p];
        if n.el.kind == Kind::Text && !n.el.text.as_deref().unwrap_or("").is_empty() {
            if let Some(t) = &n.text {
                let own_over = t.width - n.rect.w;
                let lines_h = t.lines.len() as f32 * t.line_height;
                let own_v = lines_h - n.rect.h;
                if own_over > 0.5 && n.el.text_wraps() {
                    let fix = format!("give it more width (w={}) or allow it to break; the longest word does not fit", fmt_px(grid_up(t.width, s.grid)));
                    let msg = format!("{} is {} px wider than its own box ({} px of text in {} px)", describe(s, i), fmt_px(own_over), fmt_px(t.width), fmt_px(n.rect.w));
                    let r = ink(s, i);
                    if let Some(d) = c.push(i, "overflow", Severity::Error, r, msg, fix, Some(own_over)) {
                        d.tag = format!("overflow +{}px", fmt_px(own_over));
                    }
                    continue;
                }
                if own_v > 0.5 {
                    let msg = format!("{} needs {} px of height but its box is {} px", describe(s, i), fmt_px(lines_h), fmt_px(n.rect.h));
                    let fix = "remove the fixed height (h=hug) or set maxlines".to_string();
                    let r = ink(s, i);
                    if let Some(d) = c.push(i, "overflow", Severity::Error, r, msg, fix, Some(own_v)) {
                        d.tag = format!("overflow +{}px", fmt_px(own_v));
                    }
                    continue;
                }
            }
        }
        if n.el.abs {
            continue;
        }
        let pc = pn.rect.inset(pn.el.pad);
        let r = if n.el.kind == Kind::Text { ink(s, i) } else { n.rect };
        let left = pc.x - r.x;
        let right = r.right() - pc.right();
        let top = pc.y - r.y;
        let bottom = r.bottom() - pc.bottom();
        let hx = left.max(0.0) + right.max(0.0);
        let hy = top.max(0.0) + bottom.max(0.0);
        if hx <= 0.5 && hy <= 0.5 {
            continue;
        }
        let clipped_by_parent = pn.el.clip;
        let content_kind = matches!(n.el.kind, Kind::Text | Kind::Icon);
        if clipped_by_parent {
            if content_kind {
                let clip_r = pn.rect;
                let lost_x = (clip_r.x - r.x).max(0.0) + (r.right() - clip_r.right()).max(0.0);
                let lost_y = (clip_r.y - r.y).max(0.0) + (r.bottom() - clip_r.bottom()).max(0.0);
                let lost = lost_x.max(lost_y);
                if lost > 0.5 {
                    let msg = format!("{} is cut off by {} px: its clipping parent {} hides part of it", describe(s, i), fmt_px(lost), describe(s, p));
                    let fix = format!("make {} larger or the content smaller", describe(s, p));
                    if let Some(d) = c.push(i, "clipped", Severity::Error, r, msg, fix, Some(lost)) {
                        d.tag = format!("clipped {}px", fmt_px(lost));
                    }
                }
            }
            continue;
        }
        let amount = hx.max(hy);
        let axis = if hx >= hy { "horizontally" } else { "vertically" };
        let (need, mut have) = if hx >= hy { (r.w, pc.w) } else { (r.h, pc.h) };
        let main_axis = (pn.el.dir == Dir::Row && hx >= hy) || (pn.el.dir == Dir::Col && hy > hx);
        if main_axis && !pn.el.wrap {
            let flow: Vec<usize> = pn.children.iter().copied().filter(|&k| s.visible(k) && !s.nodes[k].el.abs).collect();
            let others: f32 = flow.iter().filter(|&&k| k != i).map(|&k| if pn.el.dir == Dir::Row { s.nodes[k].rect.w } else { s.nodes[k].rect.h }).sum();
            let gaps = pn.el.gap * (flow.len().saturating_sub(1)) as f32;
            have = (have - others - gaps).max(0.0);
        }
        let mut msg = format!(
            "{} overflows {} by {} px {} (needs {} px, has {} px)",
            describe(s, i),
            describe(s, p),
            fmt_px(amount),
            axis,
            fmt_px(need),
            fmt_px(have)
        );
        if !screen.contains(&r, 0.5) {
            let past = (r.right() - screen.right()).max(-r.x).max(r.bottom() - screen.bottom()).max(-r.y);
            if past > 0.5 {
                msg.push_str(&format!(" and runs {} px past the screen edge", fmt_px(past)));
                c.reported.insert((i, "outside"));
            }
        }
        let fix = if hx >= hy {
            match pn.el.w {
                SizeSpec::Fixed(w) => format!("set w={} on {} (now {}), or shorten the content", fmt_px(grid_up(w + hx, s.grid)), describe(s, p), fmt_px(w)),
                _ => "make the content narrower, let the text wrap (w=fill), or remove fixed widths inside".to_string(),
            }
        } else {
            match pn.el.h {
                SizeSpec::Fixed(h) => format!("set h={} on {} (now {}) or use h=hug", fmt_px(grid_up(h + hy, s.grid)), describe(s, p), fmt_px(h)),
                _ => "reduce the content height or let the parent grow (h=hug)".to_string(),
            }
        };
        let sev = Severity::Error;
        if let Some(d) = c.push(i, "overflow", sev, r, msg, fix, Some(amount)) {
            d.tag = format!("overflow +{}px", fmt_px(amount));
        }
    }
    for i in 1..s.nodes.len() {
        let n = &s.nodes[i];
        if !matches!(n.el.kind, Kind::Text | Kind::Icon) || !s.visible(i) || !has_content(s, i) {
            continue;
        }
        if c.reported.contains(&(i, "overflow")) || c.reported.contains(&(i, "clipped")) {
            continue;
        }
        let Some(cl) = n.clip else { continue };
        let r = if n.el.kind == Kind::Text { ink(s, i) } else { n.rect };
        let lost_x = (cl.x - r.x).max(0.0) + (r.right() - cl.right()).max(0.0);
        let lost_y = (cl.y - r.y).max(0.0) + (r.bottom() - cl.bottom()).max(0.0);
        let lost = lost_x.max(lost_y).min(if lost_x >= lost_y { r.w } else { r.h });
        if lost <= 0.5 {
            continue;
        }
        let by = s.ancestors(i).into_iter().find(|&a| s.nodes[a].el.clip && !s.nodes[a].rect.contains(&r, 0.5)).unwrap_or(n.parent.unwrap_or(0));
        let msg = format!("{} is cut off by {} px: {} clips it", describe(s, i), fmt_px(lost), describe(s, by));
        let fix = format!("make {} larger, the content smaller, or remove clip=true", describe(s, by));
        if let Some(d) = c.push(i, "clipped", Severity::Error, r, msg, fix, Some(lost)) {
            d.tag = format!("clipped {}px", fmt_px(lost));
        }
    }
}

pub(crate) fn check_truncated(c: &mut Ctx) {
    let s = c.s;
    for i in 0..s.nodes.len() {
        let n = &s.nodes[i];
        if n.el.kind != Kind::Text || !s.visible(i) {
            continue;
        }
        let Some(t) = &n.text else { continue };
        if t.truncated {
            let shown = t.lines.len();
            let msg = format!("{} is cut to {} line{} with an ellipsis; the full text needs {} lines", describe(s, i), shown, if shown == 1 { "" } else { "s" }, t.needed_lines);
            let fix = format!("shorten the text, widen it, or raise maxlines to {}", t.needed_lines);
            let extra = (t.needed_lines - shown) as f32 * t.line_height;
            if let Some(d) = c.push(i, "truncated", Severity::Warning, n.rect, msg, fix, Some(extra)) {
                d.tag = format!("truncated {}/{} lines", shown, t.needed_lines);
            }
        }
    }
}

pub(crate) fn check_outside(c: &mut Ctx) {
    let s = c.s;
    let screen = Rect::new(0.0, 0.0, s.w, s.h);
    let mut flagged: HashSet<usize> = HashSet::new();
    for i in 1..s.nodes.len() {
        if !s.visible(i) {
            continue;
        }
        if s.ancestors(i).iter().any(|a| flagged.contains(a)) {
            continue;
        }
        let n = &s.nodes[i];
        if is_spacer(s, i) {
            continue;
        }
        let r = if n.el.kind == Kind::Text { ink(s, i) } else { n.rect };
        let r = match n.clip {
            Some(cl) => match r.intersect(&cl) {
                Some(x) => x,
                None => continue,
            },
            None => r,
        };
        let left = -r.x;
        let right = r.right() - screen.right();
        let top = -r.y;
        let bottom = r.bottom() - screen.bottom();
        let worst = left.max(right).max(top).max(bottom);
        if worst <= 0.5 {
            continue;
        }
        flagged.insert(i);
        if c.reported.contains(&(i, "outside")) {
            continue;
        }
        let side = if worst == right {
            "right"
        } else if worst == left {
            "left"
        } else if worst == bottom {
            "bottom"
        } else {
            "top"
        };
        let msg = format!("{} extends {} px past the {} edge of the {}x{} screen", describe(s, i), fmt_px(worst), side, fmt_px(s.w), fmt_px(s.h));
        let fix = if n.el.abs {
            "move it inside the screen (x/y/right/bottom)".to_string()
        } else if side == "bottom" {
            "reduce content height, or use h=hug on the screen for a scrolling page".to_string()
        } else {
            "reduce its width or the widths of its contents".to_string()
        };
        let vis = r.intersect(&screen).map(|_| r).unwrap_or(r);
        if let Some(d) = c.push(i, "outside", Severity::Error, vis, msg, fix, Some(worst)) {
            d.tag = format!("outside +{}px", fmt_px(worst));
        }
    }
}

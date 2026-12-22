use super::*;
use crate::value::SizeSpec;

pub(crate) fn check_balance(c: &mut Ctx) {
    let s = c.s;
    if !matches!(s.nodes[0].el.h, SizeSpec::Fixed(_)) || s.h < 400.0 {
        return;
    }
    let screen_area = s.w * s.h;
    let mut spans: Vec<(f32, f32, usize)> = Vec::new();
    for i in 1..s.nodes.len() {
        if !s.visible(i) {
            continue;
        }
        let n = &s.nodes[i];
        let r = match n.el.kind {
            Kind::Text if is_text(s, i) => text_band(s, i).into_iter().reduce(|a, b| a.union(&b)),
            Kind::Icon | Kind::Image => Some(n.rect),
            Kind::Frame | Kind::Rect if has_paint(s, i) && n.rect.area() < 0.5 * screen_area && n.rect.h < 0.6 * s.h && n.rect.h > 1.5 => Some(n.rect),
            _ => None,
        };
        let Some(r) = r else { continue };
        let r = match n.clip {
            Some(cl) => match r.intersect(&cl) {
                Some(x) => x,
                None => continue,
            },
            None => r,
        };
        let (y0, y1) = (r.y.max(0.0), r.bottom().min(s.h));
        if y1 > y0 {
            spans.push((y0, y1, i));
        }
    }
    if spans.is_empty() {
        return;
    }
    spans.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let mut best = (0.0f32, 0.0f32, None::<usize>, None::<usize>);
    let mut cur_end = 0.0f32;
    let mut last: Option<usize> = None;
    for &(y0, y1, i) in &spans {
        if y0 - cur_end > best.1 - best.0 {
            best = (cur_end, y0, last, Some(i));
        }
        if y1 > cur_end {
            cur_end = y1;
            last = Some(i);
        }
    }
    if s.h - cur_end > best.1 - best.0 {
        best = (cur_end, s.h, last, None);
    }
    let (y0, y1, above, below) = best;
    let gap = y1 - y0;
    if gap <= 0.5 * s.h {
        return;
    }
    let pct = (gap / s.h * 100.0).round() as i32;
    let around = match (above, below) {
        (Some(a), Some(b)) => format!("between {} and {}", describe(s, a), describe(s, b)),
        (Some(a), None) => format!("below {}", describe(s, a)),
        (None, Some(b)) => format!("above {}", describe(s, b)),
        _ => String::new(),
    };
    let msg = format!("a {} px empty band ({}% of the screen height) {}; the content is bunched into the rest of the screen", fmt_px(gap), pct, around);
    let main = (0..s.nodes.len()).filter(|&i| s.nodes[i].el.kind == Kind::Frame && s.nodes[i].el.dir == crate::model::Dir::Col && s.nodes[i].rect.h >= 0.9 * s.h).last();
    let fix = match main {
        Some(m) => format!("spread the sections over the height (justify=between or a larger gap on {}), anchor the actions at the bottom, or use h=hug if this is a scrolling page", leaf_name(&s.nodes[m].path)),
        None => "spread the sections over the height, anchor the actions at the bottom, or use h=hug if this is a scrolling page".to_string(),
    };
    let r = Rect::new(0.0, y0, s.w, gap);
    if let Some(d) = c.push(0, "balance", Severity::Warning, r, msg, fix, Some(gap)) {
        d.tag = format!("empty {}%", pct);
        let x = s.w / 2.0;
        d.marks.push(Mark::Measure { from: (x, y0), to: (x, y1), label: format!("{} px", fmt_px(gap)) });
    }
}

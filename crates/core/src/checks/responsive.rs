use super::*;

fn base_defects(scene: &Scene) -> Vec<Defect> {
    let cx = Context::default();
    let mut c = Ctx { s: scene, cx: &cx, out: Vec::new(), reported: HashSet::new() };
    basic::check_overflow(&mut c);
    basic::check_truncated(&mut c);
    overlap::check_overlap(&mut c);
    basic::check_outside(&mut c);
    c.out
}

pub(crate) fn widths(s: &Scene, range: (f32, f32)) -> Vec<f32> {
    let (lo, hi) = range;
    let mut out = vec![lo, hi];
    if lo < 375.0 && hi > 375.0 && s.w <= 500.0 {
        out.push(375.0);
    }
    out.retain(|w| (w - s.w).abs() >= 0.5);
    out.sort_by(|a, b| a.partial_cmp(b).unwrap());
    out.dedup_by(|a, b| same(*a, *b));
    out
}

pub(crate) fn check_responsive(c: &mut Ctx) {
    let s = c.s;
    let (Some(range), Some(relayout)) = (c.cx.responsive, c.cx.relayout) else { return };
    let here: HashSet<(String, &'static str)> = base_defects(s).into_iter().map(|d| (d.path, d.check)).collect();
    let mut done: HashSet<String> = HashSet::new();
    for w in widths(s, range) {
        let Some(other) = relayout(w) else { continue };
        for d in base_defects(&other) {
            if here.contains(&(d.path.clone(), d.check)) || done.contains(&d.path) {
                continue;
            }
            let Some(i) = s.nodes.iter().position(|n| n.path == d.path) else { continue };
            let vertical = d.check == "outside" && d.message.contains("bottom edge");
            let sev = if d.check == "truncated" || vertical { Severity::Warning } else { Severity::Error };
            let msg = format!("at {} px wide (responsive={}..{}): {}", fmt_px(w), fmt_px(range.0), fmt_px(range.1), d.message);
            let fix = if d.check == "overflow" && d.fix.starts_with("set w=") {
                format!("{}; or let it shrink: w=fill with minw, or wrap the text", d.fix)
            } else {
                format!("at {} px: {}", fmt_px(w), d.fix)
            };
            let r = s.nodes[i].rect;
            let tag = format!("{} at {}", d.check, fmt_px(w));
            if let Some(nd) = c.push(i, "responsive", sev, r, msg, fix, d.px) {
                nd.tag = tag;
                nd.needed = Some(w);
                nd.other = d.other.clone();
            }
            done.insert(d.path.clone());
        }
    }
}

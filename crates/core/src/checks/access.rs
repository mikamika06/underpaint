use super::*;

pub(crate) fn check_targets(c: &mut Ctx) {
    let s = c.s;
    let t = if !c.cx.target_set && is_desktop(s) && (s.target - 44.0).abs() < 0.01 { 24.0 } else { s.target };
    for i in 0..s.nodes.len() {
        let n = &s.nodes[i];
        if !s.visible(i) || !n.el.is_interactive() {
            continue;
        }
        let r = n.rect;
        if r.w + 0.5 < t || r.h + 0.5 < t {
            let short = (t - r.w).max(t - r.h);
            let msg = format!("{} is {}x{} px; touch targets need at least {}x{} px", describe(s, i), fmt_px(r.w), fmt_px(r.h), fmt_px(t), fmt_px(t));
            let mut parts = Vec::new();
            if r.w + 0.5 < t {
                parts.push(format!("w={}", fmt_px(t)));
            }
            if r.h + 0.5 < t {
                parts.push(format!("h={}", fmt_px(t)));
            }
            let fix = format!("set {} (or minw/minh) on it", parts.join(" "));
            if let Some(d) = c.push(i, "touch-target", Severity::Error, r, msg, fix, Some(short)) {
                d.tag = format!("target {}x{} < {}", fmt_px(r.w), fmt_px(r.h), fmt_px(t));
            }
        }
    }
}

pub(crate) fn check_alt(c: &mut Ctx) {
    let s = c.s;
    for i in 0..s.nodes.len() {
        let n = &s.nodes[i];
        if !s.visible(i) {
            continue;
        }
        if n.el.kind == Kind::Image {
            if let Some(err) = &n.image_error {
                let msg = format!("{} could not be loaded: {}", describe(s, i), err);
                if let Some(d) = c.push(i, "missing-image", Severity::Error, n.rect, msg, "check the src path (relative to the .up file)".into(), None) {
                    d.tag = "image missing".into();
                }
            }
            if n.el.alt.is_none() && n.el.label.is_none() {
                let msg = format!("{} has no alt text", describe(s, i));
                if let Some(d) = c.push(i, "alt-text", Severity::Error, n.rect, msg, "add alt=\"what the image shows\", or alt=\"\" if it is decorative".into(), None) {
                    d.tag = "no alt".into();
                }
            }
        }
        if n.el.is_interactive() && n.el.label.is_none() && !subtree_has_text(s, i) {
            let msg = format!("{} has no text and no label, so screen readers announce nothing", describe(s, i));
            if let Some(d) = c.push(i, "alt-text", Severity::Error, n.rect, msg, "add label=\"what it does\"".into(), None) {
                d.tag = "no label".into();
            }
        }
    }
}

pub(crate) fn is_desktop(s: &Scene) -> bool {
    let hug = !matches!(s.nodes[0].el.h, crate::value::SizeSpec::Fixed(_));
    s.w >= 1280.0 || (s.w >= 1024.0 && (hug || s.w / s.h.max(1.0) >= 1.5))
}

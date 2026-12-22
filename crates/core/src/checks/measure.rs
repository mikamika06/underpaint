use super::*;

pub(crate) fn check_measure(c: &mut Ctx) {
    let s = c.s;
    for i in 0..s.nodes.len() {
        let n = &s.nodes[i];
        if !s.visible(i) || !is_text(s, i) || !n.el.text_wraps() || n.el.font_size > 24.0 {
            continue;
        }
        let Some(t) = &n.text else { continue };
        if t.lines.len() < 2 || t.truncated {
            continue;
        }
        let full = &t.lines[..t.lines.len() - 1];
        let chars: Vec<f32> = full.iter().map(|l| l.text.trim().chars().count() as f32).collect();
        let widths: f32 = full.iter().map(|l| l.width).sum();
        let total: f32 = chars.iter().sum();
        if total <= 0.0 {
            continue;
        }
        let avg = total / chars.len() as f32;
        let per = widths / total;
        let name = leaf_name(&n.path).to_string();
        let r = content_box(s, i).unwrap_or(n.rect);
        if avg > 80.0 {
            let want = round_to(66.0 * per, 4.0);
            let msg = format!("{} runs {} characters per line; long lines are hard to read (aim for 45 to 75)", describe(s, i), avg.round() as i32);
            let fix = format!("set maxw={} on {} (about 66 characters)", fmt_px(want), name);
            if let Some(d) = c.push(i, "measure", Severity::Warning, r, msg, fix, Some(avg)) {
                d.tag = format!("{} chars/line", avg.round() as i32);
                d.marks.push(Mark::Measure { from: (r.x, r.y - 4.0), to: (r.x + full[0].width, r.y - 4.0), label: format!("{} ch", chars[0] as i32) });
            }
        } else if t.lines.len() >= 3 && avg < 20.0 {
            let want = round_to(45.0 * per, 4.0);
            let msg = format!("{} breaks into {} lines of about {} characters; lines this short read in fragments (aim for 45 to 75)", describe(s, i), t.lines.len(), avg.round() as i32);
            let fix = format!("give it more width: w={} (about 45 characters) or a smaller size", fmt_px(want));
            if let Some(d) = c.push(i, "measure", Severity::Warning, r, msg, fix, Some(avg)) {
                d.tag = format!("{} chars/line", avg.round() as i32);
            }
        }
    }
}

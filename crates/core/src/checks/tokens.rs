use super::{Defect, Severity};
use crate::ast::Tokens;
use crate::brand::{fix_op, pair_issues};
use crate::layout::Rect;
use std::collections::HashSet;

fn fmt_ratio(v: f32) -> String {
    let s = format!("{:.2}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub fn token_defects(t: &Tokens, used: &HashSet<String>, w: f32, h: f32) -> Vec<Defect> {
    let mut out = Vec::new();
    for p in pair_issues(t) {
        if !used.contains(&p.fg) && !used.contains(&p.bg) {
            continue;
        }
        let other = if p.token == p.fg { &p.bg } else { &p.fg };
        out.push(Defect {
            id: String::new(),
            check: "token-contrast",
            severity: Severity::Warning,
            path: format!("tokens/{}", p.token),
            other: Some(format!("tokens/{}", other)),
            line: p.line,
            rect: Rect::new(0.0, 0.0, w, h),
            message: format!(
                "${} {} on ${} {} is {}:1 in {} mode, under {}:1{}",
                p.fg,
                p.fg_color.hex(),
                p.bg,
                p.bg_color.hex(),
                fmt_ratio(p.ratio),
                p.mode,
                fmt_ratio(p.need),
                if p.derived { " (a derived value)" } else { "" }
            ),
            fix: format!("{} {} in {} mode gives {}:1: {}", p.token, p.fix.hex(), p.mode, fmt_ratio(p.fix_ratio), fix_op(&p)),
            px: None,
            ratio: Some(p.ratio),
            needed: Some(p.need),
            tag: "token-contrast".into(),
            marks: Vec::new(),
        });
    }
    out
}

use super::*;

pub(crate) const UNKNOWN_ICON: &str = "unknown icon `";

pub(crate) fn check_icons(c: &mut Ctx) {
    let s = c.s;
    for i in 0..s.nodes.len() {
        let n = &s.nodes[i];
        if n.el.kind != Kind::Icon || !s.visible(i) {
            continue;
        }
        let name = n.el.icon.clone().unwrap_or_default();
        if crate::icons::lookup(&name).is_some() || crate::icons::waits_for_pack(&name) {
            continue;
        }
        let drew = crate::icons::substitute(&name);
        let near = crate::icons::closest(&name, 3, drew.as_deref());
        let (sev, msg, fix, tag) = match &drew {
            Some(d) => (
                Severity::Warning,
                format!("icon \"{}\" does not exist; \"{}\" was drawn instead", name, d),
                format!("write icon \"{}\" if that is what you meant, or pick another of: {}", d, near.join(", ")),
                format!("icon {} -> {}", name, d),
            ),
            None => (
                Severity::Error,
                format!("icon \"{}\" does not exist and nothing was drawn", name),
                format!("use one of the closest names: {}", near.join(", ")),
                format!("no icon {}", name),
            ),
        };
        if let Some(d) = c.push(i, "missing-icon", sev, n.rect, msg, fix, None) {
            d.tag = tag;
        }
    }
}

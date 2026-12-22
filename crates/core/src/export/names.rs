use crate::layout::Scene;
use crate::model::Kind;
use std::collections::HashMap;

pub fn slug(s: &str) -> String {
    let mut out = String::new();
    let mut prev_lower = false;
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            if c.is_ascii_uppercase() && prev_lower {
                out.push('-');
            }
            out.push(c.to_ascii_lowercase());
            prev_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
        } else {
            if !out.ends_with('-') && !out.is_empty() {
                out.push('-');
            }
            prev_lower = false;
        }
    }
    let t = out.trim_matches('-').to_string();
    let mut capped = String::new();
    for part in t.split('-') {
        if !capped.is_empty() && capped.len() + part.len() + 1 > 40 {
            break;
        }
        if !capped.is_empty() {
            capped.push('-');
        }
        capped.push_str(part);
    }
    capped
}

pub fn pascal(s: &str) -> String {
    let mut out = String::new();
    for part in slug(s).split('-').filter(|p| !p.is_empty()) {
        let mut cs = part.chars();
        if let Some(f) = cs.next() {
            out.push(f.to_ascii_uppercase());
            out.extend(cs);
        }
    }
    if out.is_empty() || out.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
        out.insert_str(0, "Screen");
    }
    out
}

pub fn camel(s: &str) -> String {
    let p = pascal(s);
    let mut cs = p.chars();
    match cs.next() {
        Some(f) => f.to_ascii_lowercase().to_string() + cs.as_str(),
        None => String::new(),
    }
}

fn text_slug(t: &str) -> String {
    let words: Vec<String> = t.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).take(3).map(|w| w.to_ascii_lowercase()).collect();
    slug(&words.join("-"))
}

fn ident(base: String, kind: &str) -> String {
    if base.is_empty() {
        return kind.to_string();
    }
    if base.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
        return format!("{}-{}", kind, base);
    }
    base
}

pub fn base_name(s: &Scene, i: usize, parent_class: Option<&str>) -> String {
    let n = &s.nodes[i];
    let e = &n.el;
    if i == 0 {
        return ident(slug(&s.name), "screen");
    }
    if let Some(name) = &e.name {
        let b = slug(name);
        if !b.is_empty() {
            return ident(b, e.kind.as_str());
        }
    }
    if let Some(c) = &e.component {
        return ident(slug(c), "component");
    }
    let within = |k: &str| match parent_class {
        Some(p) => format!("{}-{}", p, k),
        None => k.to_string(),
    };
    match e.kind {
        Kind::Text => {
            let t = text_slug(e.text.as_deref().unwrap_or(""));
            if t.is_empty() {
                within("text")
            } else {
                ident(t, "text")
            }
        }
        Kind::Icon => ident(format!("icon-{}", slug(e.icon.as_deref().unwrap_or(""))), "icon").trim_end_matches('-').to_string(),
        Kind::Image => within("image"),
        _ => {
            let k = slug(&e.src_kind);
            within(if k.is_empty() { "box" } else { &k })
        }
    }
}

pub fn assign_classes(s: &Scene, keys: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec![String::new(); s.nodes.len()];
    let mut taken: HashMap<String, String> = HashMap::new();
    for i in 0..s.nodes.len() {
        let parent_class = s.nodes[i].parent.map(|p| out[p].clone());
        let base = base_name(s, i, parent_class.as_deref());
        let key = &keys[i];
        let mut candidates = vec![base.clone()];
        if let Some(p) = &parent_class {
            if !base.starts_with(&format!("{}-", p)) {
                candidates.push(format!("{}-{}", p, base));
            }
        }
        let mut chosen = None;
        for c in &candidates {
            match taken.get(c) {
                Some(k) if k == key => {
                    chosen = Some(c.clone());
                    break;
                }
                Some(_) => continue,
                None => {
                    chosen = Some(c.clone());
                    break;
                }
            }
        }
        let name = match chosen {
            Some(c) => c,
            None => {
                let mut n = 2;
                loop {
                    let c = format!("{}-{}", base, n);
                    match taken.get(&c) {
                        Some(k) if k == key => break c,
                        Some(_) => n += 1,
                        None => break c,
                    }
                }
            }
        };
        taken.insert(name.clone(), key.clone());
        out[i] = name;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs() {
        assert_eq!(slug("cardTitle"), "card-title");
        assert_eq!(slug("Plan Card"), "plan-card");
        assert_eq!(slug("space.4"), "space-4");
        assert_eq!(slug("onAccent"), "on-accent");
        assert_eq!(pascal("plan card"), "PlanCard");
        assert_eq!(pascal("01-login"), "Screen01Login");
        assert_eq!(camel("Show password"), "showPassword");
        assert_eq!(text_slug("Welcome back, Maria!"), "welcome-back-maria");
    }
}

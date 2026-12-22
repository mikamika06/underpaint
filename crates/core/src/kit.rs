static KIT: &str = include_str!("../../../kit/kit.up");

static THEMES: &[(&str, &str, &str)] = &[
    ("graphite", "neutral, precise, monochrome accent; Inter", include_str!("../../../kit/themes/graphite.up")),
    ("linen", "warm editorial paper, terracotta accent; Instrument Serif titles, Inter text", include_str!("../../../kit/themes/linen.up")),
    ("onyx", "dark premium fintech, lime accent, pill controls; Geist", include_str!("../../../kit/themes/onyx.up")),
    ("pop", "playful bright, ink outlines and hard shadows; Space Grotesk and Plus Jakarta Sans", include_str!("../../../kit/themes/pop.up")),
    ("sage", "calm green wellness, soft shadows, round corners; Fraunces and DM Sans", include_str!("../../../kit/themes/sage.up")),
    ("coral", "bright consumer and travel, coral accent; Manrope", include_str!("../../../kit/themes/coral.up")),
];

pub fn is_kit(path: &str) -> bool {
    path.trim().starts_with("underpaint:")
}

pub fn sources(path: &str) -> Result<Vec<(String, &'static str)>, String> {
    let p = path.trim();
    let rest = p.strip_prefix("underpaint:").unwrap_or(p);
    let (base, theme) = match rest.split_once('/') {
        Some((b, t)) => (b, Some(t)),
        None => (rest, None),
    };
    if base != "kit" {
        return Err(format!("unknown built-in `{}`; use \"underpaint:kit\" or \"underpaint:kit/THEME\" ({})", p, theme_names().join(", ")));
    }
    let mut out = vec![("underpaint:kit".to_string(), KIT)];
    if let Some(t) = theme {
        let t = t.trim().to_ascii_lowercase();
        let Some((name, _, text)) = THEMES.iter().find(|(n, _, _)| *n == t) else {
            return Err(format!("unknown kit theme `{}`; themes: {}", t, theme_names().join(", ")));
        };
        out.push((format!("underpaint:kit/{}", name), text));
    }
    Ok(out)
}

pub fn theme_names() -> Vec<&'static str> {
    THEMES.iter().map(|(n, _, _)| *n).collect()
}

pub fn text() -> &'static str {
    KIT
}

pub fn theme(name: &str) -> Option<&'static str> {
    THEMES.iter().find(|(n, _, _)| *n == name).map(|(_, _, t)| *t)
}

pub fn themes() -> Vec<(&'static str, &'static str)> {
    THEMES.iter().map(|(n, d, _)| (*n, *d)).collect()
}

pub fn components() -> Vec<String> {
    let mut out = Vec::new();
    for line in KIT.lines() {
        if let Some(rest) = line.strip_prefix("component ") {
            out.push(rest.trim().to_string());
        }
    }
    out
}

pub fn listing() -> String {
    let mut s = String::from("use \"underpaint:kit\" (graphite) or use \"underpaint:kit/THEME\"; themes:\n");
    for (n, d, _) in THEMES {
        s.push_str(&format!("  {:<9} {}\n", n, d));
    }
    s.push_str("Components (instance: Name \"first text\" key=value; variants after |, first is the default):\n");
    for c in components() {
        s.push_str(&format!("  {}\n", c));
    }
    s.push_str("Tokens: bg surface surface2 surface3 ink muted subtle line line2 accent accent.soft accent.ink onAccent link success warning danger (+ .soft) focus scrim glass, palettes red..pink, chart.1..5, space.0..24, radius.xs..2xl radius.control radius.card radius.sheet, font.xs..7xl, shadow.1..4.\n");
    s.push_str("Styles: display title1 title2 title3 headline body bodyStrong footnote label caption overline button numeral mono card panel (style=title2).\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kit_and_themes_parse() {
        let kit = crate::ast::parse(KIT).unwrap();
        assert!(kit.components.len() >= 30, "{}", kit.components.len());
        for (n, _, t) in THEMES {
            crate::ast::parse(t).unwrap_or_else(|e| panic!("{}: line {}: {}", n, e.line, e.msg));
        }
    }

    #[test]
    fn sources_resolve() {
        assert_eq!(sources("underpaint:kit").unwrap().len(), 1);
        assert_eq!(sources("underpaint:kit/onyx").unwrap().len(), 2);
        assert!(sources("underpaint:kit/nope").is_err());
        assert!(sources("underpaint:other").is_err());
    }
}

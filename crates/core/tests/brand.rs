use serde_json::json;
use underpaint_core::ast::{self, Doc};
use underpaint_core::brand::{color_in, lch, pair_issues, PAIRS};
use underpaint_core::export::{self, Input, Options, Target};
use underpaint_core::model::{self, El};
use underpaint_core::value::{parse_color, Paint};
use underpaint_core::{ops, Engine};

fn apply(src: &str, ops_v: serde_json::Value) -> (Doc, Vec<String>) {
    let mut d = ast::parse(src).unwrap();
    let a = ops::apply(&mut d, ops_v.as_array().unwrap()).unwrap_or_else(|e| panic!("{:?}", e));
    (d, a.notes)
}

fn loaded(src: &str) -> underpaint_core::Loaded {
    Engine::new().parse(src, None).unwrap()
}

fn find<'a>(e: &'a El, name: &str) -> Option<&'a El> {
    if e.name.as_deref() == Some(name) {
        return Some(e);
    }
    e.children.iter().find_map(|c| find(c, name))
}

fn fill_hex(e: &El) -> String {
    match &e.fill {
        Some(Paint::Solid(c)) => c.hex(),
        other => format!("{:?}", other),
    }
}

fn token_line<'a>(text: &'a str, name: &str) -> &'a str {
    text.lines().find(|l| l.trim_start().starts_with(&format!("{} ", name))).unwrap_or_else(|| panic!("no token {} in\n{}", name, text))
}

const TABLE: &str = "use \"underpaint:kit/sage\"\n\ntokens modes=light,dark\n  wash   #F8E9DD  #231A15\n  accent #2D6A4F  #7CC6A0\n  hero.r 32\n\nscreen A w=390 h=300 fill=$bg\n  text t \"Hi\" color=$accent\n";

#[test]
fn token_op_keeps_a_modes_table_in_columns_and_fills_dark() {
    let (d, notes) = apply(TABLE, json!([{"op":"token","name":"accent","value":"#C2410C"}]));
    let text = ast::print_doc(&d);
    assert_eq!(ast::print_doc(&ast::parse(&text).unwrap()), text);
    assert!(text.contains("tokens modes=light,dark\n"), "{}", text);
    let line = token_line(&text, "accent");
    let cells: Vec<&str> = line.split_whitespace().collect();
    assert_eq!(cells.len(), 3, "{}", line);
    assert_eq!(cells[1], "#C2410C");
    let wash = token_line(&text, "wash");
    assert_eq!(line.find(cells[1]), wash.find("#F8E9DD"), "columns:\n{}", text);
    assert_eq!(line.find(cells[2]), wash.find("#231A15"), "columns:\n{}", text);
    let dark = parse_color(cells[2]).unwrap();
    assert!(lch(dark).l > lch(parse_color("#C2410C").unwrap()).l, "dark accent {} is not lighter", cells[2]);
    assert!(notes[0].contains("light #C2410C") && notes[0].contains(&format!("dark {}", cells[2])), "{:?}", notes);
    let l = loaded(&text);
    let bg = color_in(&l.doc.tokens, "bg", 1).unwrap();
    assert!(dark.contrast(bg) >= 3.0, "{} on {} is {}", cells[2], bg.hex(), dark.contrast(bg));

    let (d, _) = apply(TABLE, json!([{"op":"token","name":"accent","value":"#C2410C","values":{"dark":"#F97316"}}]));
    let text = ast::print_doc(&d);
    assert_eq!(token_line(&text, "accent").split_whitespace().collect::<Vec<_>>(), vec!["accent", "#C2410C", "#F97316"]);

    let mut d = ast::parse(TABLE).unwrap();
    let err = ops::apply(&mut d, &[json!({"op":"token","name":"accent","value":"#C2410C","values":{"dusk":"#000"}})]).unwrap_err();
    assert!(err[0].msg.contains("unknown mode `dusk`") && err[0].msg.contains("light, dark"), "{:?}", err);
}

#[test]
fn token_op_with_only_values_keeps_the_first_value_and_never_drops_the_token() {
    let src = "use \"underpaint:kit/sage\"\n\ntokens modes=light,dark\n  tile.sage   #E3ECDD\n  leaf.mid    #4A7C59\n  accent      #C2410C    #FF7B50\n\nscreen A w=390 h=300 fill=$bg\n  row hero w=fill h=80 fill=$tile.sage\n    rect leaf w=20 h=20 fill=$leaf.mid\n";
    let (d, notes) = apply(src, json!([{"op":"token","name":"tile.sage","values":{"dark":"#25342A"}}, {"op":"token","name":"leaf.mid","values":{"light":"#4A7C59","dark":"#659E76"}}]));
    let text = ast::print_doc(&d);
    assert_eq!(token_line(&text, "tile.sage").split_whitespace().collect::<Vec<_>>(), vec!["tile.sage", "#E3ECDD", "#25342A"], "{}", text);
    assert_eq!(token_line(&text, "leaf.mid").split_whitespace().collect::<Vec<_>>(), vec!["leaf.mid", "#4A7C59", "#659E76"], "{}", text);
    assert!(notes.iter().any(|n| n.contains("tile.sage: light #E3ECDD, dark #25342A")), "{:?}", notes);
    let eng = Engine::new();
    let l = eng.parse(&text, None).unwrap();
    let scenes = eng.scenes(&l);
    assert!(eng.check_loaded(&l, &scenes[0], None).defects.iter().all(|x| !x.message.contains("unknown token")), "{}", text);

    let mut d = ast::parse(src).unwrap();
    let err = ops::apply(&mut d, &[json!({"op":"token","name":"tile.sage"})]).unwrap_err();
    assert!(err[0].msg.contains("needs \"value\"") && err[0].msg.contains("null"), "{:?}", err);
    let err = ops::apply(&mut d, &[json!({"op":"token","name":"tile.sage","values":{"light":"#000000"},"value":"#FFFFFF"})]).unwrap_err();
    assert!(err[0].msg.contains("is the light value"), "{:?}", err);
    let err = ops::apply(&mut d, &[json!({"op":"token","name":"brand.new","values":{"dark":"#000000"}})]).unwrap_err();
    assert!(err[0].msg.contains("has no value yet"), "{:?}", err);
    let (d, _) = apply(src, json!([{"op":"token","name":"tile.sage","value":null}]));
    assert!(!ast::print_doc(&d).contains("tile.sage   #"), "an explicit null removes the token");
}

#[test]
fn token_op_adopts_the_kit_modes_and_works_without_a_tokens_block() {
    let src = "use \"underpaint:kit/coral\"\n\nscreen A w=390 h=300 fill=$bg\n  row card w=fill h=80 fill=$accent.soft\n";
    let (d, notes) = apply(src, json!([{"op":"token","name":"accent.soft","value":"#FCEADF"}]));
    let text = ast::print_doc(&d);
    assert!(text.contains("tokens modes=light,dark\n"), "{}", text);
    let cells: Vec<String> = token_line(&text, "accent.soft").split_whitespace().map(String::from).collect();
    assert_eq!(cells.len(), 3, "{}", text);
    assert!(notes[0].contains("derived from the kit"), "{:?}", notes);
    let l = loaded(src.replace("screen A", "tokens\n  accent.soft #FCEADF\n\nscreen A").as_str());
    assert_eq!(l.doc.tokens.get("accent.soft").unwrap().values[1], cells[2], "the op writes what resolution derives");

    let (d, _) = apply(src, json!([{"op":"token","name":"accent","value":"#F97316","mode":"dark"}]));
    let text = ast::print_doc(&d);
    assert!(text.contains("tokens modes=light,dark\n"), "{}", text);
    let kit_light = loaded(src).doc.tokens.get("accent").unwrap().values[0].clone();
    assert_eq!(token_line(&text, "accent").split_whitespace().collect::<Vec<_>>(), vec!["accent", kit_light.as_str(), "#F97316"]);

    let (d, notes) = apply("screen A w=100 h=100\n", json!([{"op":"token","name":"brand","value":"#123456"}]));
    assert!(ast::print_doc(&d).starts_with("tokens\n  brand #123456\n"), "{}", ast::print_doc(&d));
    assert_eq!(notes, vec!["token brand = #123456".to_string()]);
}

const FERN: &str = r#"use "underpaint:kit/sage"

component Fact label=Light
  col fact w=fill pad=12 gap=4 radius=$radius.card fill=$surface2
    text label "{label}" style=footnote color=$muted

screen home w=390 h=600 fill=$bg
  col page w=fill pad=20 gap=12
    text title "Morning" style=title1 color=$ink
    text tag "Plants" font="DM Sans" size=13 color=$muted
    row care w=fill pad=12 radius=$radius.card fill=$accent.soft
      text name "Water Monty" style=bodyStrong color=$ink
      text more "Today" style=footnote color=$accent.ink
    Button go "Shop"
    Fact
    TabBar
      TabItem icon=house label=Home active=true
"#;

#[test]
fn theme_op_rebrands_accent_font_and_radius_in_one_call() {
    let (d, notes) = apply(FERN, json!([{"op":"theme","accent":"#C2410C","font":"Manrope","radius":12}]));
    let text = ast::print_doc(&d);
    assert_eq!(ast::print_doc(&ast::parse(&text).unwrap()), text);
    for name in ["accent", "accent.soft", "accent.ink", "onAccent", "focus", "link", "chart.1"] {
        let cells: Vec<&str> = token_line(&text, name).split_whitespace().collect();
        assert_eq!(cells.len(), 3, "{} is not written for both modes:\n{}", name, text);
    }
    assert_eq!(token_line(&text, "accent").split_whitespace().nth(1), Some("#C2410C"));
    assert_eq!(token_line(&text, "radius.card").split_whitespace().nth(1), Some("12"));
    assert_eq!(token_line(&text, "radius.control").split_whitespace().nth(1), Some("7"));
    assert_eq!(token_line(&text, "radius.sheet").split_whitespace().nth(1), Some("16"));
    assert!(text.contains("tag \"Plants\" font=Manrope"), "{}", text);
    for st in ["display", "title1", "body", "footnote", "label", "button", "numeral", "overline"] {
        let line = text.lines().find(|l| l.starts_with(&format!("  {} ", st))).unwrap_or_else(|| panic!("no style {}:\n{}", st, text));
        assert!(line.contains("font=Manrope"), "{}", line);
    }
    assert!(notes.iter().any(|n| n.starts_with("theme accent #C2410C (was #2D6A4F)")), "{:?}", notes);
    assert!(notes.iter().any(|n| n.starts_with("  contrast dark:")), "{:?}", notes);
    assert!(notes.iter().any(|n| n.contains("radius.card 24→12")), "{:?}", notes);

    let l = loaded(&text);
    assert!(pair_issues(&l.doc.tokens).is_empty(), "{:?}", pair_issues(&l.doc.tokens).iter().map(|p| format!("{}/{} {} {}", p.fg, p.bg, p.mode, p.ratio)).collect::<Vec<_>>());
    for m in 0..2 {
        for (fg, bg, need) in PAIRS {
            if let (Some(f), Some(b)) = (color_in(&l.doc.tokens, fg, m), color_in(&l.doc.tokens, bg, m)) {
                if f.a > 0.99 && b.a > 0.99 && (fg.starts_with("accent") || fg.starts_with("onAccent") || *fg == "link") {
                    assert!(f.contrast(b) >= *need, "{}/{} in mode {} is {}", fg, bg, m, f.contrast(b));
                }
            }
        }
    }
    let frames: Vec<&ast::Node> = l.doc.screens().collect();
    for (mode, m) in [("light", 0), ("dark", 1)] {
        let s = model::resolve_frames(&l.doc, &frames, Some(mode));
        let root = &s[0].root;
        let title = find(root, "title").unwrap();
        assert_eq!(title.font_family.as_deref(), Some("Manrope"));
        assert_eq!(find(root, "care").unwrap().radius, [12.0; 4]);
        assert_eq!(fill_hex(find(root, "go").unwrap()), color_in(&l.doc.tokens, "accent", m).unwrap().hex());
    }
}

#[test]
fn theme_op_moves_neutrals_tinted_with_the_old_accent_to_the_new_hue() {
    let before = loaded(FERN);
    let (d, notes) = apply(FERN, json!([{"op":"theme","accent":"#C2410C"}]));
    let text = ast::print_doc(&d);
    let l = loaded(&text);
    let hue = lch(parse_color("#C2410C").unwrap()).h;
    let gap = |a: f64, b: f64| {
        let d = (a - b).rem_euclid(std::f64::consts::TAU);
        d.min(std::f64::consts::TAU - d).to_degrees()
    };
    for name in ["bg", "surface2", "surface3", "line", "line2", "ink", "muted", "subtle"] {
        for m in 0..2 {
            let (was, now) = (lch(color_in(&before.doc.tokens, name, m).unwrap()), lch(color_in(&l.doc.tokens, name, m).unwrap()));
            assert!(gap(now.h, hue) < 12.0, "{} mode {} hue {:.0} vs accent {:.0}", name, m, now.h.to_degrees(), hue.to_degrees());
            assert!((now.l - was.l).abs() < 0.04, "{} mode {} lightness {:.3} -> {:.3}", name, m, was.l, now.l);
            assert!((now.c - was.c).abs() < 0.012, "{} mode {} chroma {:.3} -> {:.3}", name, m, was.c, now.c);
        }
    }
    assert_eq!(color_in(&l.doc.tokens, "surface", 0).unwrap().hex(), "#FFFFFF");
    assert!(notes.iter().any(|n| n.contains("neutrals were tinted with the old accent")), "{:?}", notes);
    assert!(pair_issues(&l.doc.tokens).is_empty(), "{:?}", pair_issues(&l.doc.tokens).iter().map(|p| format!("{}/{} {} {}", p.fg, p.bg, p.mode, p.ratio)).collect::<Vec<_>>());
    for m in 0..2 {
        for (fg, bg, need) in PAIRS {
            if let (Some(f), Some(b)) = (color_in(&l.doc.tokens, fg, m), color_in(&l.doc.tokens, bg, m)) {
                if f.a > 0.99 && b.a > 0.99 && ["ink", "muted", "subtle"].contains(fg) {
                    assert!(f.contrast(b) >= *need, "{}/{} in mode {} is {}", fg, bg, m, f.contrast(b));
                }
            }
        }
    }

    for theme in ["coral", "graphite"] {
        let src = format!("use \"underpaint:kit/{}\"\n\nscreen A w=100 h=100 fill=$bg\n", theme);
        let (d, notes) = apply(&src, json!([{"op":"theme","accent":"#0E7490"}]));
        let text = ast::print_doc(&d);
        for name in ["bg", "surface2", "ink", "muted", "line"] {
            assert!(!text.lines().any(|x| x.trim_start().starts_with(&format!("{} ", name))), "{}: {} written\n{}", theme, name, text);
        }
        assert!(!notes.iter().any(|n| n.contains("neutrals were tinted")), "{:?}", notes);
    }
    let (d, _) = apply(FERN, json!([{"op":"theme","accent":"#2F6E52"}]));
    assert!(!ast::print_doc(&d).lines().any(|x| x.trim_start().starts_with("bg ")), "a hue within 10 degrees leaves the neutrals alone");
}

#[test]
fn theme_op_is_all_or_none_and_names_bad_keys() {
    let mut d = ast::parse(FERN).unwrap();
    let before = ast::print_doc(&d);
    let mut s = underpaint_core::doc::Session::new(d.clone());
    assert!(s.apply(&[json!({"op":"theme","accent":"#C2410C"}), json!({"op":"theme","font":"Comic Sans"})], None).is_err());
    assert_eq!(ast::print_doc(&s.doc), before);
    let err = ops::apply(&mut d, &[json!({"op":"theme","colour":"#C2410C"})]).unwrap_err();
    assert!(err[0].msg.contains("accent, font, title_font and radius"), "{:?}", err);
    let err = ops::apply(&mut d, &[json!({"op":"theme","font":"Manrop"})]).unwrap_err();
    assert!(err[0].msg.contains("Manrope"), "{:?}", err);
}

#[test]
fn title_font_keeps_titles_apart_from_text() {
    let (d, _) = apply(FERN, json!([{"op":"theme","font":"Manrope","title_font":"Instrument Serif"}]));
    let text = ast::print_doc(&d);
    for st in ["display", "title1", "title2", "title3", "numeral"] {
        let line = text.lines().find(|l| l.starts_with(&format!("  {} ", st))).unwrap();
        assert!(line.contains("font=\"Instrument Serif\""), "{}", line);
    }
    for st in ["body", "headline", "overline"] {
        let line = text.lines().find(|l| l.starts_with(&format!("  {} ", st))).unwrap();
        assert!(line.contains("font=Manrope"), "{}", line);
    }
}

const SOFT: &str = "use \"underpaint:kit/coral\"\n\ntokens\n  accent.soft #FCEADF\n  brand #2E6F6A\n\nscreen A w=390 h=300 fill=$bg\n  row card w=fill h=80 fill=$accent.soft\n    text t \"Saved\" color=$accent.ink\n  row other w=fill h=40 fill=$brand\n";

#[test]
fn a_single_light_value_gets_a_dark_value_derived_from_the_kit() {
    assert_eq!(ast::print_doc(&ast::parse(SOFT).unwrap()), SOFT);
    let l = loaded(SOFT);
    let t = &l.doc.tokens;
    let soft = t.get("accent.soft").unwrap();
    assert_eq!(soft.values.len(), 2);
    assert_eq!(soft.values[0], "#FCEADF");
    let dark = parse_color(&soft.values[1]).unwrap();
    assert!(lch(dark).l < 0.35, "derived dark accent.soft {} is not dark", dark.hex());
    let light = parse_color("#FCEADF").unwrap();
    assert!((lch(dark).h - lch(light).h).abs() < 0.35, "hue moved: {} -> {}", light.hex(), dark.hex());
    for other in ["accent.ink", "ink", "muted"] {
        let f = color_in(t, other, 1).unwrap();
        assert!(f.contrast(dark) >= 4.5, "{} on derived accent.soft {} is {}", other, dark.hex(), f.contrast(dark));
    }
    assert_eq!(t.get("brand").unwrap().values, vec!["#2E6F6A".to_string()]);
    assert!(t.derived.contains(&("accent.soft".to_string(), 1)));
    let frames: Vec<&ast::Node> = l.doc.screens().collect();
    let s = model::resolve_frames(&l.doc, &frames, Some("dark"));
    assert_eq!(fill_hex(find(&s[0].root, "card").unwrap()), dark.hex());
    assert_eq!(fill_hex(find(&s[0].root, "other").unwrap()), "#2E6F6A");
    let eng = Engine::new();
    let scenes = eng.scenes(&l);
    let r = eng.check_loaded(&l, &scenes[0], Some(&["token-contrast".to_string()]));
    assert!(r.defects.iter().all(|d| !d.message.contains("dark mode")), "{}", r.to_text());
    assert!(r.defects.iter().any(|d| d.message.contains("$accent.ink #D70466 on $accent.soft #FCEADF") && d.message.contains("light mode")), "{}", r.to_text());
}

#[test]
fn derived_values_pass_their_pairs_for_every_theme() {
    for theme in ["graphite", "onyx", "coral", "linen", "sage", "pop"] {
        for accent in ["#C2410C", "#2563EB", "#FACC15", "#16A34A", "#111111", "#F5F5F5"] {
            let src = format!("use \"underpaint:kit/{}\"\n\ntokens\n  accent {}\n  accent.soft #EEF2FF\n  accent.ink #3730A3\n\nscreen A w=100 h=100\n", theme, accent);
            let l = loaded(&src);
            for p in pair_issues(&l.doc.tokens) {
                assert!(!p.derived, "{} {}: derived {} fails {}/{} in {} ({})", theme, accent, p.token, p.fg, p.bg, p.mode, p.ratio);
            }
        }
    }
}

#[test]
fn pair_check_reports_a_failing_pair_with_a_value_that_passes() {
    let src = "use \"underpaint:kit/coral\"\n\ntokens modes=light,dark\n  accent.ink #9A3412  #9A3412\n\nscreen A w=390 h=300 fill=$bg\n  row card w=fill h=80 fill=$accent.soft\n    text t \"Saved\" color=$accent.ink\n";
    let l = loaded(src);
    let eng = Engine::new();
    let scenes = eng.scenes(&l);
    let r = eng.check_loaded(&l, &scenes[0], None);
    let d: Vec<_> = r.defects.iter().filter(|d| d.check == "token-contrast").collect();
    assert!(!d.is_empty(), "{}", r.to_text());
    let soft_dark = color_in(&l.doc.tokens, "accent.soft", 1).unwrap();
    let hit = d.iter().find(|x| x.other.as_deref() == Some("tokens/accent.soft")).unwrap_or_else(|| panic!("{}", r.to_text()));
    assert!(hit.message.contains("in dark mode"), "{}", hit.message);
    assert_eq!(hit.line, 4);
    assert_eq!(hit.path, "tokens/accent.ink");
    let fix = hit.fix.split_whitespace().nth(1).unwrap();
    let fc = parse_color(fix).unwrap();
    assert!(fc.contrast(soft_dark) >= 4.5, "fix {} gives {}", fix, fc.contrast(soft_dark));
    assert!(hit.fix.contains("\"values\":{\"dark\""), "{}", hit.fix);
    let only = eng.check_loaded(&l, &scenes[0], Some(&["contrast".to_string()]));
    assert!(only.defects.iter().all(|d| d.check != "token-contrast"));
    let plain = loaded("use \"underpaint:kit/onyx\"\n\nscreen A w=100 h=100 fill=$accent\n");
    assert!(pair_issues(&plain.doc.tokens).is_empty(), "kit pairs the document does not write are not reported");
}

#[test]
fn export_carries_derived_dark_values_and_follows_the_system_scheme() {
    let eng = Engine::new();
    let l = loaded(SOFT);
    let derived = l.doc.tokens.get("accent.soft").unwrap().values[1].clone();
    let scenes = eng.scenes(&l);
    for target in [Target::Html, Target::React] {
        let input = Input { engine: &eng, loaded: &l, scenes: scenes.iter().collect(), load: None };
        let files = export::export(&input, target, &Options::default()).unwrap();
        let css: String = files.iter().filter_map(|f| f.as_text()).filter(|t| t.contains("prefers-color-scheme")).collect();
        let at = css.find("@media (prefers-color-scheme: dark)").unwrap_or_else(|| panic!("{:?}: no dark media query", target.as_str()));
        let block = &css[at..];
        let block = &block[..block.find("\n}\n").or_else(|| block.find("\n  }\n}")).unwrap_or(block.len())];
        assert!(block.contains(":root {"), "{}", block);
        assert!(block.contains(&format!("--color-accent-soft: {};", derived)), "{:?}: {}", target.as_str(), block);
        assert!(css.contains(&format!(".mode-dark {{")), "{}", css);
    }
    let light_only = loaded("tokens\n  accent #2457D6\n\nscreen A w=100 h=100 fill=$accent\n");
    let scenes = eng.scenes(&light_only);
    let input = Input { engine: &eng, loaded: &light_only, scenes: scenes.iter().collect(), load: None };
    let files = export::export(&input, Target::Html, &Options::default()).unwrap();
    assert!(files.iter().filter_map(|f| f.as_text()).all(|t| !t.contains("prefers-color-scheme")));
}

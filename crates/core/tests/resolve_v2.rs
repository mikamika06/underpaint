use underpaint_core::layout::Scene;
use underpaint_core::value::{Color, Paint};
use underpaint_core::Engine;

fn scenes(src: &str) -> Vec<Scene> {
    let eng = Engine::new();
    let loaded = eng.parse(src, None).unwrap_or_else(|e| panic!("parse: {}", e));
    eng.scenes(&loaded)
}

fn one(src: &str) -> Scene {
    scenes(src).remove(0)
}

fn node<'a>(s: &'a Scene, path: &str) -> &'a underpaint_core::layout::SNode {
    s.nodes.iter().find(|n| n.path == path).unwrap_or_else(|| panic!("no node {}; have {:?}", path, s.nodes.iter().map(|n| n.path.clone()).collect::<Vec<_>>()))
}

fn fill_hex(s: &Scene, path: &str) -> String {
    match &node(s, path).el.fill {
        Some(Paint::Solid(c)) => c.hex(),
        Some(_) => "gradient".into(),
        None => "none".into(),
    }
}

fn errors(s: &Scene) -> Vec<String> {
    s.diags.iter().filter(|d| d.error).map(|d| format!("{}: {}", d.line, d.msg)).collect()
}

fn hex(c: Color) -> String {
    c.hex()
}

const STYLES: &str = r#"tokens
  surface #FFFFFF
  ink #111111
  muted #777777
  h1 32/40/700

styles
  card fill=$surface radius=20 pad=16
  title size=24 weight=700 color=$ink
  quiet color=$muted
  big style=title size=40

screen S w=390 h=600 fill=#EEEEEE
  col box style=card
    text a "A" style=title
    text b "B" style=title,quiet
    text c "C" style=quiet color=#FF0000
    text d "D" style=$h1
    text e "E" style=h1
    text f "F" style=big
  col over style=card radius=4 fill=#000000
"#;

#[test]
fn style_bundles_apply_in_order_and_own_props_win() {
    let s = one(STYLES);
    assert!(errors(&s).is_empty(), "{:?}", errors(&s));
    assert_eq!(fill_hex(&s, "S/box"), "#FFFFFF");
    assert_eq!(node(&s, "S/box").el.radius, [20.0; 4]);
    assert_eq!(node(&s, "S/box").el.pad, [16.0; 4]);
    let a = &node(&s, "S/box/a").el;
    assert_eq!((a.font_size, a.weight, hex(a.color)), (24.0, 700.0, "#111111".to_string()));
    assert_eq!(hex(node(&s, "S/box/b").el.color), "#777777");
    assert_eq!(node(&s, "S/box/b").el.font_size, 24.0);
    assert_eq!(hex(node(&s, "S/box/c").el.color), "#FF0000");
    let d = &node(&s, "S/box/d").el;
    assert_eq!((d.font_size, d.line_height, d.weight), (32.0, Some(40.0), 700.0));
    let e = &node(&s, "S/box/e").el;
    assert_eq!((e.font_size, e.weight), (32.0, 700.0));
    let f = &node(&s, "S/box/f").el;
    assert_eq!((f.font_size, f.weight), (40.0, 700.0));
    assert_eq!(fill_hex(&s, "S/over"), "#000000");
    assert_eq!(node(&s, "S/over").el.radius, [4.0; 4]);
}

#[test]
fn unknown_style_reports_close_names() {
    let s = one("styles\n  title size=24\n  card fill=#FFF\nscreen S w=100 h=100\n  text t \"x\" style=titel\n");
    let e = errors(&s);
    assert_eq!(e.len(), 1, "{:?}", e);
    assert!(e[0].contains("unknown style `titel`") && e[0].contains("did you mean title"), "{}", e[0]);
}

const MODES: &str = r#"tokens modes=light,dark
  bg      #FFFFFF  #0B0B0C
  ink     #111111  #F4F4F5
  accent  #5B5BD6
  pad     16

screen L w=200 h=200 fill=$bg
  text t "x" color=$ink
  col panel mode=dark fill=$bg pad=$pad
    text t "y" color=$ink
    col back mode=light fill=$bg
      text t "z" color=$accent

screen D w=200 h=200 fill=$bg mode=dark
  text t "x" color=$ink
"#;

#[test]
fn modes_switch_tokens_for_a_subtree() {
    let all = scenes(MODES);
    let l = &all[0];
    assert!(errors(l).is_empty(), "{:?}", errors(l));
    assert_eq!(fill_hex(l, "L"), "#FFFFFF");
    assert_eq!(hex(node(l, "L/t").el.color), "#111111");
    assert_eq!(fill_hex(l, "L/panel"), "#0B0B0C");
    assert_eq!(node(l, "L/panel").el.pad, [16.0; 4]);
    assert_eq!(hex(node(l, "L/panel/t").el.color), "#F4F4F5");
    assert_eq!(fill_hex(l, "L/panel/back"), "#FFFFFF");
    assert_eq!(hex(node(l, "L/panel/back/t").el.color), "#5B5BD6");
    let d = &all[1];
    assert_eq!(fill_hex(d, "D"), "#0B0B0C");
    assert_eq!(hex(node(d, "D/t").el.color), "#F4F4F5");
}

#[test]
fn page_mode_and_unknown_mode() {
    let doc = underpaint_core::ast::parse(MODES).unwrap();
    let frames: Vec<&underpaint_core::ast::Node> = doc.screens().collect();
    let dark = underpaint_core::model::resolve_frames(&doc, &frames, Some("dark"));
    assert!(matches!(dark[0].root.fill, Some(Paint::Solid(c)) if c.hex() == "#0B0B0C"));
    let s = one("tokens modes=light,dark\n  bg #FFF #000\nscreen S w=100 h=100 mode=drak fill=$bg\n");
    let e = errors(&s);
    assert!(e.iter().any(|m| m.contains("unknown mode `drak`") && m.contains("did you mean dark")), "{:?}", e);
    let s = one("tokens\n  bg #FFF\nscreen S w=100 h=100 mode=dark fill=$bg\n");
    assert!(errors(&s).iter().any(|m| m.contains("declares no modes")), "{:?}", errors(&s));
}

const BUTTON: &str = r#"tokens
  accent #5B5BD6
  surface2 #EEEEEE
  ink #111111
  onAccent #FFFFFF
  muted #888888

component Button label="Button" variant=primary|secondary|ghost size=md|sm|lg icon=none active=false
  row root h=44 px=18 gap=8 radius=12 fill=$accent align=center justify=center role=button
    icon lead "{icon}" size=18 color=$onAccent visible={icon!=none}
    text label "{label}" size=15 weight=600 color={active ? $ink : $onAccent}
  when variant=secondary
    root.fill=$surface2 label.color=$ink lead.color=$ink
  when variant=ghost
    root.fill=transparent label.color=$accent
  when size=sm
    root.h=32 root.px=12 label.size=13
  when variant=secondary|ghost size=lg
    root.h=56
  when active
    root.stroke=2,$ink

screen S w=400 h=600
  col list w=fill gap=8 pad=16
    Button a "Pay"
    Button b "Back" variant=secondary size=sm
    Button c "Skip" variant=ghost size=lg
    Button d "Add" icon=plus
    Button e "On" active=true
    Button f "Over" label.color=#FF0000 root.radius=4 w=fill
"#;

#[test]
fn variants_when_blocks_and_expressions() {
    let s = one(BUTTON);
    assert!(errors(&s).is_empty(), "{:?}", errors(&s));
    assert_eq!(fill_hex(&s, "S/list/a"), "#5B5BD6");
    assert_eq!(node(&s, "S/list/a").rect.h, 44.0);
    assert_eq!(node(&s, "S/list/a/label").el.text.as_deref(), Some("Pay"));
    assert_eq!(hex(node(&s, "S/list/a/label").el.color), "#FFFFFF");
    assert!(!node(&s, "S/list/a/lead").el.visible);
    assert_eq!(node(&s, "S/list/a/lead").rect.w, 0.0);
    assert_eq!(fill_hex(&s, "S/list/b"), "#EEEEEE");
    assert_eq!(hex(node(&s, "S/list/b/label").el.color), "#111111");
    assert_eq!(node(&s, "S/list/b").rect.h, 32.0);
    assert_eq!(node(&s, "S/list/b/label").el.font_size, 13.0);
    assert_eq!(fill_hex(&s, "S/list/c"), "none");
    assert_eq!(node(&s, "S/list/c").rect.h, 56.0);
    assert!(node(&s, "S/list/d/lead").el.visible);
    assert_eq!(node(&s, "S/list/d/lead").el.icon.as_deref(), Some("plus"));
    let a = node(&s, "S/list/a");
    let d = node(&s, "S/list/d");
    assert!(d.rect.w > a.rect.w + 20.0, "icon adds width: {} vs {}", d.rect.w, a.rect.w);
    assert_eq!(hex(node(&s, "S/list/e/label").el.color), "#111111");
    assert!(node(&s, "S/list/e").el.stroke.is_some());
    assert!(node(&s, "S/list/a").el.stroke.is_none());
    assert_eq!(hex(node(&s, "S/list/f/label").el.color), "#FF0000");
    assert_eq!(node(&s, "S/list/f").el.radius, [4.0; 4]);
    assert_eq!(node(&s, "S/list/f").rect.w, 368.0);
}

#[test]
fn component_mistakes_are_reported_with_choices() {
    let src = BUTTON.replace("    Button a \"Pay\"\n", "    Button a \"Pay\" variant=ghots tone=red\n").replace("{label}\" size=15", "{lable}\" size=15").replace("when size=sm", "when sise=sm");
    let s = one(&src);
    let e = errors(&s);
    assert!(e.iter().any(|m| m.contains("variant=ghots") && m.contains("primary, secondary, ghost") && m.contains("did you mean ghost")), "{:?}", e);
    assert!(e.iter().any(|m| m.contains("tone=red") && m.contains("no parameter `tone`")), "{:?}", e);
    assert!(e.iter().any(|m| m.contains("{lable}") && m.contains("did you mean label")), "{:?}", e);
    assert!(e.iter().any(|m| m.contains("when sise=sm") && m.contains("did you mean size")), "{:?}", e);
    let src = BUTTON.replace("root.h=32 root.px=12 label.size=13", "root.h=32 lable.size=13");
    let e = errors(&one(&src));
    assert!(e.iter().any(|m| m.contains("no layer named `lable`") && m.contains("did you mean label")), "{:?}", e);
}

#[test]
fn nested_instance_overrides_pass_through() {
    let src = format!("{}\ncomponent Card title=\"T\"\n  col root pad=12\n    text head \"{{title}}\"\n    Button cta \"Go\"\n  when title=Sale\n    cta.variant=ghost cta.label.color=#00FF00\n\nscreen S2 w=300 h=300\n  Card one title=Sale\n  Card two cta.label.color=#0000FF\n", BUTTON.split("screen S").next().unwrap());
    let s = one(&src);
    assert!(errors(&s).is_empty(), "{:?}", errors(&s));
    assert_eq!(fill_hex(&s, "S2/one/cta"), "none");
    assert_eq!(hex(node(&s, "S2/one/cta/label").el.color), "#00FF00");
    assert_eq!(hex(node(&s, "S2/two/cta/label").el.color), "#0000FF");
    assert_eq!(node(&s, "S2/one/head").el.text.as_deref(), Some("Sale"));
}

#[test]
fn version_1_components_keep_their_meaning() {
    let src = "component Pill label=\"Active\" bg=#DCFCE7 ink=#166534\n  row pill px=8 py=2 radius=full fill={bg}\n    text \"{label}\" color={ink}\nscreen S w=200 h=100\n  Pill \"Churned\" bg=#FEE2E2\n";
    let s = one(src);
    assert!(errors(&s).is_empty(), "{:?}", errors(&s));
    assert_eq!(fill_hex(&s, "S/Pill"), "#FEE2E2");
    assert_eq!(node(&s, "S/Pill/text").el.text.as_deref(), Some("Churned"));
}

#[test]
fn a_ternary_picks_between_prefixed_icon_names() {
    let s = one("component Tab on=false|true\n  row root w=44 h=44\n    icon glyph \"{on ? ph:house-fill : ph:house}\" size=24\n\nscreen S w=200 h=100 fill=#FFFFFF\n  row r gap=8\n    Tab a on=true\n    Tab b\n");
    assert!(errors(&s).is_empty(), "{:?}", errors(&s));
    assert_eq!(node(&s, "S/r/a/glyph").el.icon.as_deref(), Some("ph:house-fill"));
    assert_eq!(node(&s, "S/r/b/glyph").el.icon.as_deref(), Some("ph:house"));
    assert!(s.diags.iter().all(|d| !d.msg.contains("does not exist")), "{:?}", s.diags.iter().map(|d| d.msg.clone()).collect::<Vec<_>>());
}

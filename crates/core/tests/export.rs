use underpaint_core::export::{self, Input, Options, Target};
use underpaint_core::Engine;

fn files(src: &str, target: Target) -> Vec<export::File> {
    let eng = Engine::new();
    let loaded = eng.parse(src, None).unwrap();
    let scenes = eng.scenes(&loaded);
    let input = Input { engine: &eng, loaded: &loaded, scenes: scenes.iter().collect(), load: None };
    export::export(&input, target, &Options::default()).unwrap()
}

fn text<'a>(f: &'a [export::File], path: &str) -> &'a str {
    f.iter().find(|x| x.path == path).unwrap_or_else(|| panic!("{} missing", path)).as_text().unwrap()
}

#[test]
fn library_photos_keep_their_bytes_and_relative_paths_inside_components() {
    let src = "component Card title=Name\n  col root gap=4\n    image cover \"lib:album-08\" w=44 h=44 alt=\"\"\n    text t \"{title}\"\n\nscreen S w=200 h=200\n  Card \"One\"\n  Card \"Two\"\n";
    let f = files(src, Target::React);
    assert!(text(&f, "src/components/Card.tsx").contains("src=\"images/album-08.jpg\""));
    assert!(text(&f, "vite.config.ts").contains("base: \"./\""));
    let jpg = f.iter().find(|x| x.path == "public/images/album-08.jpg").unwrap();
    assert_eq!(jpg.as_bytes(), underpaint_core::library::bytes("lib:album-08").unwrap());
}

#[test]
fn component_text_spans_become_props() {
    let src = "component Row title=Title feat=\"\"\n  row root\n    text t \"{title}\"\n      span \"{feat}\" color=#6B7280\n\nscreen S w=300 h=200\n  Row title=A\n  Row title=B feat=\" with C\"\n";
    let f = files(src, Target::React);
    let row = text(&f, "src/components/Row.tsx");
    assert!(row.contains("{feat}</span>"), "{}", row);
}

#[test]
fn grid_and_free_frames_export_css_grid_and_constraints() {
    let src = "screen S w=400 h=400\n  grid g w=fill cols=\"100,1fr\" gap=8\n    rect a w=fill h=20 span=2\n  free f w=300 h=100\n    rect r x=250 y=10 w=40 h=20 ch=right\n    rect c x=130 y=40 w=40 h=20 ch=center\n    rect s x=30 y=70 w=60 h=20 ch=scale\n";
    let f = files(src, Target::Html);
    let css = text(&f, "S/s.css");
    assert!(css.contains("grid-template-columns: 100px minmax(0, 1fr)"), "{}", css);
    assert!(css.contains("grid-column: span 2"));
    assert!(css.contains("right: 10px"));
    assert!(css.contains("left: calc(50% - 20px)"));
    assert!(css.contains("left: 10%") && css.contains("width: 20%"));
}

#[test]
fn phosphor_icons_keep_their_viewbox_and_fill() {
    let src = "screen S w=100 h=100\n  icon p \"ph:pause-fill\" size=32\n";
    let react = files(src, Target::React);
    assert!(text(&react, "src/icons.tsx").contains("viewBox=\"0 0 256 256\" fill=\"currentColor\""));
    let html = files(src, Target::Html);
    assert!(text(&html, "S/index.html").contains("viewBox=\"0 0 256 256\" fill=\"currentColor\""));
}

#[test]
fn hidden_clamped_text_stays_hidden() {
    let src = "screen S w=300 h=200\n  col c w=fill\n    text t \"none\" w=fill maxlines=1 visible=false\n    text u \"mid\" w=fill h=40 valign=center visible=false\n";
    let f = files(src, Target::Html);
    let css = text(&f, "S/s.css");
    for rule in css.split('}').filter(|r| r.contains("display: none")) {
        assert!(!rule.contains("-webkit-box") && !rule.contains("display: flex"), "{}", css);
    }
    assert_eq!(css.matches("display: none").count(), 2, "{}", css);
}

#[test]
fn an_icon_parameter_left_empty_everywhere_still_type_checks() {
    let src = "use \"underpaint:kit\"\n\nscreen A w=390 h=200\n  row chips gap=8\n    Chip \"All\" selected=true\n    Chip \"Easy care\"\n  TabBar\n    TabItem icon=house label=Home active=true\n    TabItem icon=user label=Profile\n";
    let f = files(src, Target::React);
    let chip = text(&f, "src/components/Chip.tsx");
    assert!(chip.contains("import type { ComponentType, SVGProps } from \"react\";"), "{}", chip);
    assert!(chip.contains("const IconIcon = iconIcons[icon] as ComponentType<SVGProps<SVGSVGElement>> | null;"), "{}", chip);
    assert!(chip.contains("{IconIcon && <IconIcon"), "{}", chip);
    let tab = text(&f, "src/components/TabItem.tsx");
    assert!(!tab.contains("| null;") && !tab.contains("ComponentType"), "{}", tab);
}

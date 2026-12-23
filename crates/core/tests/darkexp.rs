use std::collections::HashMap;
use std::path::{Path, PathBuf};
use underpaint_core::export::{self, Input, Options, Target};
use underpaint_core::layout::{self, LayoutCtx, Scene};
use underpaint_core::model::{self, Kind};
use underpaint_core::value::{parse_color, Color, Paint};
use underpaint_core::{Engine, Loaded};

const KIT: &str = "tokens modes=light,dark\n  bg #FFFFFF #101010\n  surface #FFFFFF #202020\n  onInverse #FFFFFF #F4F4F4\n  text #111111 #EEEEEE\n\nscreen S w=300 h=200 fill=$bg\n  col card w=fill pad=8 fill=$surface stroke=1,$bg\n    text a \"card\" color=$text\n    text b \"inverse\" color=$onInverse\n    text c \"plain\" color=#FFFFFF\n    text d \"surface\" color=$surface\n  rect r w=20 h=20 fill=$onInverse\n  rect lit w=20 h=20 fill=#FFFFFF\n";

fn export_all(eng: &Engine, loaded: &Loaded, target: Target) -> (Vec<export::File>, Vec<Scene>) {
    let scenes = eng.scenes(loaded);
    let input = Input { engine: eng, loaded, scenes: scenes.iter().collect(), load: None };
    let files = export::export(&input, target, &Options { annotate: true, ..Default::default() }).unwrap();
    (files, scenes)
}

fn text<'a>(f: &'a [export::File], path: &str) -> &'a str {
    f.iter().find(|x| x.path == path).unwrap_or_else(|| panic!("{} missing", path)).as_text().unwrap()
}

fn rule<'a>(css: &'a str, class: &str) -> &'a str {
    let at = css.find(&format!("\n.{} {{", class)).map(|i| i + 1).or_else(|| css.starts_with(&format!(".{} {{", class)).then_some(0)).unwrap_or_else(|| panic!("no rule {}\n{}", class, css));
    &css[at..at + css[at..].find('}').unwrap()]
}

#[test]
fn shared_light_values_keep_their_own_tokens_in_html() {
    let eng = Engine::new();
    let loaded = eng.parse(KIT, None).unwrap();
    let (f, _) = export_all(&eng, &loaded, Target::Html);
    let css = text(&f, "S/s.css");
    assert!(rule(css, "card").contains("background: var(--color-surface)"), "{}", css);
    assert!(rule(css, "card").contains("solid var(--color-bg)"), "{}", css);
    assert!(rule(css, "s").contains("color: var(--color-text)"), "{}", css);
    assert!(rule(css, "b").contains("color: var(--color-on-inverse)"), "{}", css);
    assert!(rule(css, "c").contains("color: #FFFFFF"), "{}", css);
    assert!(rule(css, "d").contains("color: var(--color-surface)"), "{}", css);
    assert!(rule(css, "r").contains("background: var(--color-on-inverse)"), "{}", css);
    assert!(rule(css, "lit").contains("background: #FFFFFF"), "{}", css);
}

#[test]
fn shared_light_values_keep_their_own_tokens_in_tailwind_and_react() {
    let eng = Engine::new();
    let loaded = eng.parse(KIT, None).unwrap();
    for target in [Target::Tailwind, Target::React] {
        let (f, _) = export_all(&eng, &loaded, target);
        let code: String = f.iter().filter(|x| x.path.ends_with(".tsx")).filter_map(|x| x.as_text()).collect();
        for want in ["bg-surface", "outline-bg", "text-text", "text-on-inverse", "text-white", "text-surface", "bg-on-inverse", "bg-white"] {
            assert!(code.split(|c: char| c.is_whitespace() || c == '"').any(|w| w == want), "{:?} lacks {}\n{}", target, want, code);
        }
    }
}

fn scenes_in(eng: &Engine, loaded: &Loaded, mode: &str) -> Vec<Scene> {
    let base = loaded.base.clone();
    let loader = move |src: &str| -> Result<Vec<u8>, String> {
        let p = match &base {
            Some(b) => b.join(src),
            None => PathBuf::from(src),
        };
        std::fs::read(&p).map_err(|e| e.to_string())
    };
    let ctx = LayoutCtx { text: &eng.text, loader: &loader };
    let frames: Vec<_> = loaded.doc.screens().collect();
    model::resolve_frames(&loaded.doc, &frames, Some(mode)).iter().map(|s| layout::build_scene(s, &ctx)).collect()
}

type Rules = HashMap<String, Vec<(String, String)>>;

fn parse_css(css: &str) -> Rules {
    let mut out: Rules = HashMap::new();
    let mut depth_media = false;
    let mut current: Option<String> = None;
    for line in css.lines() {
        let t = line.trim();
        if t.starts_with("@media") {
            depth_media = true;
        } else if depth_media {
            if line == "}" {
                depth_media = false;
            }
        } else if let Some(sel) = t.strip_suffix(" {") {
            current = Some(sel.to_string());
        } else if t == "}" {
            current = None;
        } else if let (Some(sel), Some((k, v))) = (&current, t.split_once(':')) {
            out.entry(sel.clone()).or_default().push((k.trim().to_string(), v.trim().trim_end_matches(';').to_string()));
        }
    }
    out
}

fn prop<'a>(rules: &'a Rules, selector: &str, name: &str) -> Option<&'a str> {
    rules.get(selector)?.iter().rev().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
}

fn colors_in(v: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let b = v.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if v[i..].starts_with("var(--color-") {
            let end = i + v[i..].find(')').unwrap() + 1;
            out.push(&v[i..end]);
            i = end;
        } else if b[i] == b'#' {
            let mut j = i + 1;
            while j < b.len() && b[j].is_ascii_hexdigit() {
                j += 1;
            }
            out.push(&v[i..j]);
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

struct Page {
    rules: Rules,
    classes: HashMap<String, Vec<String>>,
}

fn attr<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let at = line.find(&format!(" {}=\"", name))? + name.len() + 3;
    Some(&line[at..at + line[at..].find('"')?])
}

#[derive(Default)]
struct Tally {
    checked: usize,
    variable: usize,
    literal: usize,
    first: Vec<String>,
}

fn check_doc(name: &str, src: &str, base: &Path, tally: &mut Tally) -> bool {
    let eng = Engine::new();
    let loaded = eng.parse(src, Some(base)).unwrap_or_else(|e| panic!("{}: {:?}", name, e));
    let modes = loaded.doc.tokens.modes.clone();
    if modes.len() < 2 {
        return false;
    }
    let (files, base_scenes) = export_all(&eng, &loaded, Target::Html);
    let pages: Vec<Page> = files
        .iter()
        .filter(|f| f.path.ends_with("/index.html"))
        .map(|f| {
            let dir = f.path.trim_end_matches("index.html");
            let css: String = files.iter().filter(|x| x.path.starts_with(dir) && x.path.ends_with(".css")).filter_map(|x| x.as_text()).collect::<Vec<_>>().join("\n");
            let mut classes = HashMap::new();
            for line in f.as_text().unwrap().lines() {
                if let (Some(c), Some(p)) = (attr(line, "class"), attr(line, "data-p")) {
                    classes.insert(p.to_string(), c.split(' ').map(str::to_string).collect::<Vec<_>>());
                }
            }
            Page { rules: parse_css(&css), classes }
        })
        .collect();
    assert_eq!(pages.len(), base_scenes.len());
    for mode in &modes {
        let core = scenes_in(&eng, &loaded, mode);
        for (scene, page) in core.iter().zip(&pages) {
            let mut vars: Vec<String> = Vec::new();
            let mut ink: Vec<Option<(String, String)>> = Vec::new();
            for (i, n) in scene.nodes.iter().enumerate() {
                let e = &n.el;
                let cls = page.classes.get(&n.path);
                let own = cls.and_then(|c| c.iter().skip(1).find_map(|x| x.strip_prefix("mode-"))).map(str::to_string);
                let here = own.unwrap_or_else(|| n.parent.map(|p| vars[p].clone()).unwrap_or_else(|| mode.clone()));
                vars.push(here.clone());
                let selector = cls.map(|c| format!(".{}", c[0])).unwrap_or_default();
                let declared = prop(&page.rules, &selector, "color").map(|v| (v.to_string(), here.clone()));
                ink.push(declared.or_else(|| n.parent.and_then(|p| ink[p].clone())));
                if cls.is_none() || !e.visible {
                    continue;
                }
                let shape = e.shape.is_some() || e.chart.is_some();
                let mut test = |what: &str, got: Option<&str>, table: &str, want: Vec<Color>| {
                    let got = got.map(colors_in).unwrap_or_default();
                    for (k, w) in want.iter().enumerate() {
                        tally.checked += 1;
                        let value = got.get(k).copied();
                        let resolved = value.and_then(|v| match v.strip_prefix("var(--color-") {
                            Some(var) => prop(&page.rules, &format!(".mode-{}", table), &format!("--color-{}", var.trim_end_matches(')'))).and_then(|h| parse_color(h).ok()),
                            None => parse_color(v).ok(),
                        });
                        if resolved.map(|c| c.hex()) != Some(w.hex()) {
                            if value.map(|v| v.starts_with("var")).unwrap_or(false) {
                                tally.variable += 1;
                            } else {
                                tally.literal += 1;
                            }
                            if tally.first.len() < 12 {
                                tally.first.push(format!("{} {} {} {} {}: got {:?} want {}", name, mode, scene.name, n.path, what, value, w.hex()));
                            }
                        }
                    }
                };
                if !shape {
                    let paints = e.paint_list();
                    let clear = e.kind == Kind::Text && paints.len() == 1 && matches!(paints[0], Paint::Solid(c) if c.a == 0.0);
                    let mut want = Vec::new();
                    for (p, paint) in paints.iter().enumerate() {
                        match paint {
                            Paint::Solid(c) if p + 1 < paints.len() => want.extend([*c, *c]),
                            Paint::Solid(c) => want.push(*c),
                            Paint::Linear { stops, .. } | Paint::Radial { stops, .. } => want.extend(stops.iter().map(|(_, c)| *c)),
                            Paint::Image { .. } => {}
                        }
                    }
                    if !clear {
                        test("background", prop(&page.rules, &selector, "background"), &here, want);
                    }
                    if let Some((_, c)) = e.stroke {
                        let line = prop(&page.rules, &selector, "outline").or_else(|| prop(&page.rules, &format!("{}::after", selector), "border"));
                        test("border", line, &here, vec![c]);
                    }
                }
                if matches!(e.kind, Kind::Text | Kind::Icon) {
                    let (value, at) = ink[i].clone().map(|(v, m)| (Some(v), m)).unwrap_or((None, here.clone()));
                    test("color", value.as_deref(), &at, vec![e.color]);
                }
            }
        }
    }
    true
}

#[test]
fn every_exported_colour_matches_the_core_in_every_mode() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut docs = vec![root.join("crates/core/tests/fixtures/fern.up")];
    for dir in ["kit/showcase", "gallery/docs"] {
        let mut list: Vec<PathBuf> = std::fs::read_dir(root.join(dir)).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().map(|x| x == "up").unwrap_or(false)).collect();
        list.sort();
        docs.extend(list);
    }
    let mut tally = Tally::default();
    let mut moded = 0;
    for path in &docs {
        let src = std::fs::read_to_string(path).unwrap();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if check_doc(&name, &src, path.parent().unwrap(), &mut tally) {
            moded += 1;
        }
    }
    println!("docs with modes {} checked {} variable mismatches {} literal mismatches {}", moded, tally.checked, tally.variable, tally.literal);
    for line in &tally.first {
        println!("{}", line);
    }
    assert!(moded >= 1 && tally.checked > 500);
    assert_eq!((tally.variable, tally.literal), (0, 0));
}

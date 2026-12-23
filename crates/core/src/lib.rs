pub mod advise;
pub mod art;
pub mod ast;
pub mod brand;
pub mod chart;
pub mod checks;
pub mod diff;
pub mod doc;
pub mod effects;
pub mod export;
pub mod fonts;
pub mod hints;
pub mod html;
pub mod icons;
pub mod image;
pub mod import;
pub mod kit;
pub mod layout;
pub mod library;
pub mod model;
pub mod ops;
pub mod paint;
pub mod patch;
pub mod render;
pub mod rtree;
pub mod shapes;
pub mod svg;
pub mod text;
pub mod value;

use std::path::{Path, PathBuf};

pub use checks::{Defect, Report, Severity};
pub use layout::{Rect, Scene};
pub use text::TextEngine;
pub use tiny_skia;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const EMBED_FONTS: bool = cfg!(feature = "embed-fonts");
pub const EMBED_ICONS: bool = cfg!(feature = "embed-icons");

pub struct Engine {
    pub text: TextEngine,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

fn merge_kit(doc: &mut ast::Doc, use_line: &ast::Use, seen: &mut Vec<PathBuf>, errs: &mut Vec<ast::ParseError>) {
    let list = match kit::sources(&use_line.path) {
        Ok(list) => list,
        Err(msg) => {
            errs.push(ast::ParseError { line: use_line.line, msg });
            return;
        }
    };
    let mut layered: Option<ast::Doc> = None;
    for (name, text) in list {
        let p = PathBuf::from(&name);
        if seen.contains(&p) {
            continue;
        }
        seen.push(p);
        let (mut other, inner) = ast::parse_all(text);
        for e in inner {
            errs.push(ast::ParseError { line: use_line.line, msg: format!("in {} line {}: {}", name, e.line, e.msg) });
        }
        if let Some(below) = layered.take() {
            model::merge_docs(&mut other, below);
        }
        layered = Some(other);
    }
    if let Some(kit_doc) = layered {
        model::merge_docs(doc, kit_doc);
    }
}

pub fn expand_kit(doc: &ast::Doc) -> (std::borrow::Cow<'_, ast::Doc>, Vec<ast::ParseError>) {
    if !doc.uses.iter().any(|u| !u.font && kit::is_kit(&u.path)) {
        return (std::borrow::Cow::Borrowed(doc), Vec::new());
    }
    let mut out = doc.clone();
    let mut errs = Vec::new();
    let mut seen = Vec::new();
    for use_line in doc.uses.iter().filter(|u| !u.font && kit::is_kit(&u.path)) {
        merge_kit(&mut out, use_line, &mut seen, &mut errs);
    }
    (std::borrow::Cow::Owned(out), errs)
}

pub struct Loaded {
    pub doc: ast::Doc,
    pub base: Option<PathBuf>,
}

impl Engine {
    pub fn new() -> Engine {
        Engine { text: TextEngine::new() }
    }

    pub fn parse(&self, src: &str, base: Option<&Path>) -> Result<Loaded, ast::ParseError> {
        self.parse_with(src, base, &|p: &Path| std::fs::read_to_string(p).map_err(|e| e.to_string()))
    }

    pub fn parse_with(&self, src: &str, base: Option<&Path>, read: &dyn Fn(&Path) -> Result<String, String>) -> Result<Loaded, ast::ParseError> {
        let (loaded, errs) = self.parse_with_all(src, base, read);
        match errs.into_iter().next() {
            Some(e) => Err(e),
            None => Ok(loaded),
        }
    }

    pub fn parse_all(&self, src: &str, base: Option<&Path>) -> (Loaded, Vec<ast::ParseError>) {
        self.parse_with_all(src, base, &|p: &Path| std::fs::read_to_string(p).map_err(|e| e.to_string()))
    }

    pub fn parse_with_all(&self, src: &str, base: Option<&Path>, read: &dyn Fn(&Path) -> Result<String, String>) -> (Loaded, Vec<ast::ParseError>) {
        let (mut doc, mut errs) = ast::parse_all(src);
        let mut seen: Vec<PathBuf> = Vec::new();
        let uses = std::mem::take(&mut doc.uses);
        for use_line in uses.iter().filter(|u| !u.font) {
            let u = &use_line.path;
            if kit::is_kit(u) {
                merge_kit(&mut doc, use_line, &mut seen, &mut errs);
                continue;
            }
            let p = match base {
                Some(b) => b.join(u),
                None => PathBuf::from(u),
            };
            if seen.contains(&p) {
                continue;
            }
            seen.push(p.clone());
            let text = match read(&p) {
                Ok(t) => t,
                Err(e) => {
                    errs.push(ast::ParseError { line: use_line.line, msg: format!("use \"{}\": {}", u, e) });
                    continue;
                }
            };
            let (other, inner) = ast::parse_all(&text);
            for e in inner {
                errs.push(ast::ParseError { line: use_line.line, msg: format!("in {} line {}: {}", u, e.line, e.msg) });
            }
            model::merge_docs(&mut doc, other);
        }
        doc.uses = uses;
        errs.sort_by_key(|e| e.line);
        (Loaded { doc, base: base.map(|b| b.to_path_buf()) }, errs)
    }

    pub fn scenes(&self, loaded: &Loaded) -> Vec<Scene> {
        let base = loaded.base.clone();
        let loader = move |src: &str| -> Result<Vec<u8>, String> {
            let p = match &base {
                Some(b) => b.join(src),
                None => PathBuf::from(src),
            };
            std::fs::read(&p).map_err(|e| format!("{}: {}", src, e))
        };
        self.scenes_with(loaded, &loader)
    }

    pub fn scenes_with(&self, loaded: &Loaded, loader: &image::Loader) -> Vec<Scene> {
        let ctx = layout::LayoutCtx { text: &self.text, loader };
        model::resolve(&loaded.doc).iter().map(|s| layout::build_scene(s, &ctx)).collect()
    }

    pub fn check(&self, scene: &Scene) -> Report {
        checks::run(scene, &self.text, None)
    }

    pub fn check_loaded(&self, loaded: &Loaded, scene: &Scene, only: Option<&[String]>) -> Report {
        self.check_in_mode(loaded, scene, only, None)
    }

    pub fn check_in_mode(&self, loaded: &Loaded, scene: &Scene, only: Option<&[String]>, mode: Option<&str>) -> Report {
        let frames: Vec<&ast::Node> = loaded.doc.screens().collect();
        let screens = model::resolve_frames(&loaded.doc, &frames, mode);
        let screen = screens.iter().find(|s| s.name == scene.name);
        let props: Vec<(String, String)> = loaded.doc.screens().find(|n| n.name.as_deref() == Some(scene.name.as_str())).map(|n| n.props.clone()).unwrap_or_default();
        let index = loaded.doc.tokens.mode_index(mode);
        let tokens: Vec<(String, String)> = loaded.doc.tokens.items.iter().filter_map(|t| t.values.get(index).or(t.values.first()).map(|v| (t.name.clone(), v.clone()))).collect();
        let base = loaded.base.clone();
        let loader = move |src: &str| -> Result<Vec<u8>, String> {
            let p = match &base {
                Some(b) => b.join(src),
                None => PathBuf::from(src),
            };
            std::fs::read(&p).map_err(|e| format!("{}: {}", src, e))
        };
        let ctx = layout::LayoutCtx { text: &self.text, loader: &loader };
        let relayout = |w: f32| screen.map(|s| layout::layout_at_width(s, &ctx, w));
        let used = loaded.doc.screens().find(|n| n.name.as_deref() == Some(scene.name.as_str())).map(|n| model::tokens_used(&loaded.doc, n)).unwrap_or_default();
        let mut cx = checks::Context::new(&tokens, &props).with_relayout(&relayout);
        cx.token_defects = checks::token_defects(&loaded.doc.tokens, &used, scene.w, scene.h);
        checks::run_with(scene, &self.text, only, &cx)
    }

    pub fn fit_scale(&self, scene: &Scene, scale: f32) -> f32 {
        render::fit_scale(scene.w, scene.h, scale)
    }

    pub fn render(&self, scene: &Scene, scale: f32, overlay: Option<&Report>) -> tiny_skia::Pixmap {
        let scale = self.fit_scale(scene, scale);
        let mut pm = render::render(scene, &self.text, render::RenderOpts { scale, ..Default::default() });
        if let Some(r) = overlay {
            checks::draw_overlay(&mut pm, r, &self.text, scale, &checks::content_rects(scene));
        }
        pm
    }

    pub fn render_node(&self, scene: &Scene, node: usize, scale: f32) -> Option<tiny_skia::Pixmap> {
        let scale = self.fit_scale(scene, scale);
        render::render_subtree(scene, &self.text, node, scale)
    }

    pub fn render_png(&self, scene: &Scene, scale: f32, overlay: Option<&Report>) -> Vec<u8> {
        image::encode_png(&self.render(scene, scale, overlay))
    }
}

pub fn layout_json(scene: &Scene) -> serde_json::Value {
    let nodes: Vec<serde_json::Value> = scene
        .nodes
        .iter()
        .map(|n| {
            let mut v = serde_json::json!({
                "path": n.path,
                "kind": n.el.kind.as_str(),
                "x": round2(n.rect.x),
                "y": round2(n.rect.y),
                "w": round2(n.rect.w),
                "h": round2(n.rect.h),
            });
            if let Some(t) = &n.text {
                v["text"] = serde_json::json!(n.el.text.clone().unwrap_or_default());
                v["lines"] = serde_json::json!(t.lines.len());
                v["text_w"] = serde_json::json!(round2(t.width));
            }
            v
        })
        .collect();
    serde_json::json!({"screen": scene.name, "w": scene.w, "h": scene.h, "nodes": nodes})
}

fn round2(v: f32) -> f64 {
    ((v as f64) * 100.0).round() / 100.0
}

pub fn pick_scene<'a>(scenes: &'a [Scene], name: Option<&str>) -> Result<&'a Scene, String> {
    if scenes.is_empty() {
        return Err("the file has no screen; add one: screen Main w=390 h=844".into());
    }
    match name {
        None => Ok(&scenes[0]),
        Some(n) => scenes
            .iter()
            .find(|s| s.name == n)
            .ok_or_else(|| format!("no screen named {}; screens: {}", n, scenes.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(", "))),
    }
}

#[cfg(test)]
mod node_png_tests {
    use super::*;

    #[test]
    fn expand_kit_draws_like_the_native_parser_and_leaves_the_text_alone() {
        let eng = Engine::new();
        let none = |_: &str| Err("none".to_string());
        for file in ["01-wallet", "06-sleep", "07-landing", "09-welcome"] {
            let src = std::fs::read_to_string(format!("{}/../../kit/showcase/{}.up", env!("CARGO_MANIFEST_DIR"), file)).unwrap();
            let (doc, errs) = ast::parse_all(&src);
            assert!(errs.is_empty());
            let before = ast::print_doc(&doc);
            let (full, errs) = expand_kit(&doc);
            assert!(errs.is_empty(), "{:?}", errs);
            assert_eq!(ast::print_doc(&doc), before);
            let native = eng.parse(&src, None).unwrap();
            let png = |d: &ast::Doc| {
                let scenes = rtree::frame_scenes(&eng, d, 0, Some(0), None, &none);
                eng.render(&scenes[0].scene, 1.0, None)
            };
            assert!(png(&full).data() == png(&native.doc).data(), "{}", file);
            assert!(png(&doc).data() != png(&native.doc).data(), "{}", file);
        }
    }

    #[test]
    fn expand_kit_reports_an_unknown_theme_and_skips_documents_without_it() {
        let doc = ast::parse("use \"underpaint:kit/nope\"\nscreen A w=10 h=10\n").unwrap();
        assert_eq!(expand_kit(&doc).1.len(), 1);
        let plain = ast::parse("screen A w=10 h=10\n").unwrap();
        assert!(matches!(expand_kit(&plain).0, std::borrow::Cow::Borrowed(_)));
    }

    #[test]
    fn art_used_as_a_fill_is_drawn_at_device_size() {
        let eng = Engine::new();
        let none = |_: &str| Err("none".to_string());
        let png = |src: &str| {
            let doc = ast::parse(src).unwrap();
            let scenes = rtree::frame_scenes(&eng, &doc, 0, Some(0), None, &none);
            eng.render(&scenes[0].scene, 1.0, None)
        };
        let fill = png("screen A w=600 h=400 fill=image(art:grid/3)\n");
        let node = png("screen A w=600 h=400\n  image \"art:grid/3\" w=600 h=400\n");
        assert_eq!(fill.data(), node.data());
    }

    #[test]
    fn a_node_that_is_not_a_frame_renders_on_transparency() {
        let eng = Engine::new();
        let doc = ast::parse("screen A w=100 h=100\n  row box w=40 h=20 radius=10 fill=#FF0000 opacity=0.5\n  row turned w=40 h=10 rotate=90 fill=#00FF00\n").unwrap();
        let none = |_: &str| Err("none".to_string());
        let scenes = rtree::frame_scenes(&eng, &doc, 0, Some(0), None, &none);
        let scene = &scenes[0].scene;
        let k = scene.nodes.iter().position(|n| n.el.name.as_deref() == Some("box")).unwrap();
        let pm = eng.render_node(scene, k, 1.0).unwrap();
        assert_eq!((pm.width(), pm.height()), (40, 20));
        assert_eq!(pm.pixel(0, 0).unwrap().alpha(), 0);
        let mid = pm.pixel(20, 10).unwrap();
        assert!((126..=129).contains(&mid.alpha()), "{:?}", mid);
        let t = scene.nodes.iter().position(|n| n.el.name.as_deref() == Some("turned")).unwrap();
        let pm = eng.render_node(scene, t, 2.0).unwrap();
        assert_eq!((pm.width(), pm.height()), (20, 80));
        assert_eq!(pm.pixel(10, 40).unwrap().alpha(), 255);
    }
}

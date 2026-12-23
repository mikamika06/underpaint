use super::style;
use super::theme::Theme;
use super::Input;
use crate::layout::{self, Scene};
use crate::model::{self, El};
use crate::value::{Color, Paint};
use crate::Loaded;

fn paint_colors<'a>(p: &'a mut Paint, out: &mut Vec<&'a mut Color>) {
    match p {
        Paint::Solid(c) => out.push(c),
        Paint::Linear { stops, .. } | Paint::Radial { stops, .. } => out.extend(stops.iter_mut().map(|(_, c)| c)),
        Paint::Image { .. } => {}
    }
}

pub fn colors(e: &mut El) -> Vec<&mut Color> {
    let mut out = Vec::new();
    if let Some(p) = &mut e.fill {
        paint_colors(p, &mut out);
    }
    for p in &mut e.fills {
        paint_colors(p, &mut out);
    }
    if let Some((_, c)) = &mut e.stroke {
        out.push(c);
    }
    out.push(&mut e.color);
    out.extend(e.colors.iter_mut());
    out.extend(e.shadows.iter_mut().map(|s| &mut s.color));
    out.extend(e.spans.iter_mut().filter_map(|s| s.color.as_mut()));
    out
}

pub fn mode_scenes(input: &Input, loaded: &Loaded, like: &Scene, mode: &str) -> Option<Scene> {
    let base = loaded.base.clone();
    let file = move |src: &str| -> Result<Vec<u8>, String> {
        let p = match &base {
            Some(b) => b.join(src),
            None => std::path::PathBuf::from(src),
        };
        std::fs::read(&p).map_err(|e| format!("{}: {}", src, e))
    };
    let loader: &crate::image::Loader = match input.load {
        Some(l) => l,
        None => &file,
    };
    let id = like.nodes.first()?.el.id;
    let frames: Vec<_> = loaded.doc.pages.iter().flat_map(|p| p.children.iter()).collect();
    let mut screens = model::resolve_frames(&loaded.doc, &frames, Some(mode));
    let at = screens.iter().position(|s| s.id == id && s.name == like.name).or_else(|| screens.iter().position(|s| s.name == like.name))?;
    let mut screen = screens.swap_remove(at);
    screen.w = like.w;
    screen.root.w = crate::value::SizeSpec::Fixed(like.w);
    let ctx = layout::LayoutCtx { text: &input.engine.text, loader };
    Some(layout::build_scene(&screen, &ctx))
}

pub fn pin(input: &Input, loaded: &Loaded, scene: &Scene, theme: &mut Theme, synth: bool) -> Scene {
    let mut out = scene.clone();
    let modes = loaded.doc.tokens.modes.clone();
    if modes.len() < 2 {
        return out;
    }
    let mut others: Vec<Scene> = Vec::new();
    for m in &modes {
        match mode_scenes(input, loaded, scene, m) {
            Some(s) if s.nodes.len() == scene.nodes.len() => others.push(s),
            _ => return out,
        }
    }
    let mut eff: Vec<Option<usize>> = style::node_modes(scene, &loaded.doc);
    for i in 0..scene.nodes.len() {
        eff[i] = eff[i].or_else(|| scene.nodes[i].parent.and_then(|p| eff[p]));
    }
    for i in 0..out.nodes.len() {
        let per: Vec<Vec<Color>> = others.iter_mut().map(|s| colors(&mut s.nodes[i].el).iter().map(|c| **c).collect()).collect();
        for (j, c) in colors(&mut out.nodes[i].el).into_iter().enumerate() {
            let values: Vec<Color> = per.iter().filter_map(|v| v.get(j).copied()).collect();
            if values.len() != modes.len() || (eff[i].is_none() && *c != values[0]) {
                continue;
            }
            if let Some(tagged) = theme.pin(&values, eff[i], synth) {
                *c = tagged;
            }
        }
    }
    out
}

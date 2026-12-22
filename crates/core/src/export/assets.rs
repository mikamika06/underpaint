use super::names::slug;
use super::{File, Input};
use crate::image::b64_encode;
use crate::layout::Scene;
use crate::model::Kind;
use crate::value::Paint;

pub struct Image {
    pub src: String,
    pub path: String,
    pub bytes: Vec<u8>,
}

#[derive(Default)]
pub struct Assets {
    pub images: Vec<Image>,
    pub fonts: Vec<Font>,
}

pub fn mime(bytes: &[u8]) -> (&'static str, &'static str) {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        ("image/png", "png")
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        ("image/jpeg", "jpg")
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        ("image/webp", "webp")
    } else {
        ("application/octet-stream", "bin")
    }
}

fn source_bytes(input: &Input, s: &Scene, i: usize, src: &str) -> Option<Vec<u8>> {
    let n = &s.nodes[i];
    if let Some(rest) = src.strip_prefix("data:") {
        return rest.find(',').and_then(|k| crate::image::b64_decode(&rest[k + 1..]).ok());
    }
    if src.starts_with("art:") {
        let w = (n.rect.w.max(1.0) * 2.0).ceil().min(4096.0) as u32;
        let h = (n.rect.h.max(1.0) * 2.0).ceil().min(4096.0) as u32;
        if let Ok(png) = crate::art::render_src(src, w, h, 2.0).and_then(|pm| pm.encode_png().map_err(|e| e.to_string())) {
            return Some(png);
        }
    }
    if src.starts_with("lib:") {
        if let Some(b) = crate::library::bytes(src) {
            return Some(b.to_vec());
        }
    }
    if let Some(Ok(b)) = input.load.map(|f| f(src)) {
        return Some(b);
    }
    if let Some(base) = &input.loaded.base {
        if let Ok(b) = std::fs::read(base.join(src)) {
            return Some(b);
        }
    }
    if let Ok(b) = std::fs::read(src) {
        return Some(b);
    }
    if n.el.src.as_deref() == Some(src) {
        if let Some(png) = n.image.as_ref().and_then(|im| im.png.clone()) {
            return Some(png);
        }
    }
    n.paint_images.iter().find(|(s2, _)| s2 == src).and_then(|(_, im)| im.png.clone())
}

fn file_stem(src: &str) -> String {
    if src.starts_with("data:") {
        return "image".into();
    }
    let last = src.rsplit(['/', '\\', ':']).next().unwrap_or(src);
    let stem = match last.rfind('.') {
        Some(i) if i > 0 => &last[..i],
        _ => last,
    };
    let s = slug(stem);
    if s.is_empty() {
        "image".into()
    } else {
        s
    }
}

pub struct Font {
    pub family: String,
    pub file: String,
    pub bytes: &'static [u8],
    pub wmin: f32,
    pub wmax: f32,
    pub italic: bool,
}

fn image_srcs(s: &Scene, i: usize) -> Vec<String> {
    let n = &s.nodes[i];
    let mut out = Vec::new();
    if n.el.kind == Kind::Image && n.image.is_some() {
        if let Some(src) = &n.el.src {
            out.push(src.clone());
        }
    }
    for p in n.el.paint_list() {
        if let Paint::Image { src, .. } = p {
            out.push(src);
        }
    }
    out
}

pub fn pending(input: &Input) -> (Vec<String>, Vec<String>) {
    let mut fonts: Vec<String> = Vec::new();
    let mut photos: Vec<String> = Vec::new();
    let reg = &input.engine.text.fonts;
    for s in &input.scenes {
        for (i, n) in s.nodes.iter().enumerate() {
            let e = &n.el;
            if e.kind == Kind::Text {
                let mut used = vec![(e.font_family.as_deref(), e.italic)];
                used.extend(e.spans.iter().map(|sp| (sp.family.as_deref().or(e.font_family.as_deref()), sp.italic.unwrap_or(e.italic))));
                for (family, italic) in used {
                    let Some(name) = family.and_then(|f| reg.find_family(f)) else { continue };
                    for f in reg.faces() {
                        if f.family == name && f.italic == italic && f.data().is_none() && !fonts.contains(&f.file) {
                            fonts.push(f.file.clone());
                        }
                    }
                }
            }
            for src in image_srcs(s, i) {
                if src.starts_with("lib:") && crate::library::bytes(&src).is_none() && !photos.contains(&src) {
                    photos.push(src);
                }
            }
            if let Some(src) = &n.el.src {
                if src.starts_with("lib:") && crate::library::bytes(src).is_none() && !photos.contains(src) {
                    photos.push(src.clone());
                }
            }
        }
    }
    for def in &input.loaded.doc.components {
        for p in crate::model::comp_params(def) {
            if p.default.starts_with("lib:") && crate::library::bytes(&p.default).is_none() && !photos.contains(&p.default) {
                photos.push(p.default.clone());
            }
        }
    }
    (fonts, photos)
}

pub fn collect(input: &Input) -> Assets {
    let mut a = Assets::default();
    for s in &input.scenes {
        for i in 0..s.nodes.len() {
            for src in image_srcs(s, i) {
                if a.images.iter().any(|im| im.src == src) {
                    continue;
                }
                let Some(bytes) = source_bytes(input, s, i, &src) else { continue };
                let ext = mime(&bytes).1;
                let stem = file_stem(&src);
                let mut path = format!("images/{}.{}", stem, ext);
                let mut k = 2;
                while a.images.iter().any(|im| im.path == path) {
                    path = format!("images/{}-{}.{}", stem, k, ext);
                    k += 1;
                }
                a.images.push(Image { src, path, bytes });
            }
        }
    }
    a.fonts = fonts_for(&input.engine.text.fonts, &input.scenes);
    a
}

pub fn fonts_for(reg: &crate::fonts::FontRegistry, scenes: &[&Scene]) -> Vec<Font> {
    let mut want: Vec<(String, bool)> = vec![(crate::fonts::DEFAULT_FAMILY.to_string(), false)];
    let mut add = |fam: Option<&str>, italic: bool| {
        let name = fam.filter(|f| !f.is_empty()).and_then(|f| reg.find_family(f)).unwrap_or_else(|| crate::fonts::DEFAULT_FAMILY.to_string());
        if !want.contains(&(name.clone(), italic)) {
            want.push((name, italic));
        }
    };
    for s in scenes {
        for n in &s.nodes {
            let e = &n.el;
            if e.kind != Kind::Text {
                continue;
            }
            add(e.font_family.as_deref(), e.italic);
            for sp in &e.spans {
                add(sp.family.as_deref().or(e.font_family.as_deref()), sp.italic.unwrap_or(e.italic));
            }
        }
    }
    let mut out: Vec<Font> = Vec::new();
    for f in reg.faces() {
        if !want.contains(&(f.family.clone(), f.italic)) {
            continue;
        }
        let Some(bytes) = f.data() else { continue };
        if out.iter().any(|o| o.file == f.file) {
            continue;
        }
        out.push(Font { family: f.family.clone(), file: f.file.clone(), bytes, wmin: f.wmin, wmax: f.wmax, italic: f.italic });
    }
    out
}

impl Assets {
    pub fn path_for(&self, s: &Scene, i: usize) -> Option<String> {
        let src = s.nodes[i].el.src.as_deref()?;
        self.images.iter().find(|im| im.src == src).map(|im| im.path.clone())
    }

    pub fn data_url_for(&self, s: &Scene, i: usize) -> Option<String> {
        let src = s.nodes[i].el.src.as_deref()?;
        self.data_url(src)
    }

    pub fn data_url(&self, src: &str) -> Option<String> {
        let im = self.images.iter().find(|im| im.src == src)?;
        Some(format!("data:{};base64,{}", mime(&im.bytes).0, b64_encode(&im.bytes)))
    }

    pub fn urls(&self, prefix: &str) -> Vec<(String, String)> {
        self.images.iter().map(|im| (im.src.clone(), format!("{}{}", prefix, im.path))).collect()
    }

    pub fn data_urls(&self) -> Vec<(String, String)> {
        self.images.iter().filter_map(|im| self.data_url(&im.src).map(|u| (im.src.clone(), u))).collect()
    }

    pub fn font_faces(&self, url: &dyn Fn(&Font) -> String) -> String {
        let mut out = String::new();
        for f in &self.fonts {
            out.push_str(&format!(
                "@font-face {{\n  font-family: \"{}\";\n  src: url(\"{}\") format(\"truetype\");\n  font-weight: {} {};\n  font-style: {};\n  font-display: block;\n}}\n\n",
                f.family,
                url(f),
                crate::fonts::fmt_num(f.wmin),
                crate::fonts::fmt_num(f.wmax),
                if f.italic { "italic" } else { "normal" }
            ));
        }
        out
    }

    pub fn font_files(&self, prefix: &str) -> Vec<File> {
        self.fonts.iter().map(|f| File::bytes(format!("{}{}", prefix, f.file), f.bytes.to_vec())).collect()
    }

    pub fn image_files(&self, prefix: &str) -> Vec<File> {
        self.images.iter().map(|im| File::bytes(format!("{}{}", prefix, im.path), im.bytes.clone())).collect()
    }
}

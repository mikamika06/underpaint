use super::names::slug;
use super::{File, Input};
use crate::image::b64_encode;
use crate::layout::Scene;
use crate::model::Kind;

pub const FONT_PATH: &str = "fonts/InterVariable.ttf";

pub struct Image {
    pub src: String,
    pub path: String,
    pub bytes: Vec<u8>,
}

#[derive(Default)]
pub struct Assets {
    pub images: Vec<Image>,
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

fn source_bytes(input: &Input, s: &Scene, i: usize) -> Option<Vec<u8>> {
    let n = &s.nodes[i];
    let src = n.el.src.as_deref()?;
    if !src.starts_with("data:") {
        if let Some(base) = &input.loaded.base {
            if let Ok(b) = std::fs::read(base.join(src)) {
                return Some(b);
            }
        }
    }
    n.image.as_ref().and_then(|im| im.png.clone())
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

pub fn collect(input: &Input) -> Assets {
    let mut a = Assets::default();
    for s in &input.scenes {
        for (i, n) in s.nodes.iter().enumerate() {
            if n.el.kind != Kind::Image || n.image.is_none() {
                continue;
            }
            let Some(src) = n.el.src.clone() else { continue };
            if a.images.iter().any(|im| im.src == src) {
                continue;
            }
            let Some(bytes) = source_bytes(input, s, i) else { continue };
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
    a
}

impl Assets {
    pub fn path_for(&self, s: &Scene, i: usize) -> Option<String> {
        let src = s.nodes[i].el.src.as_deref()?;
        self.images.iter().find(|im| im.src == src).map(|im| im.path.clone())
    }

    pub fn data_url_for(&self, s: &Scene, i: usize) -> Option<String> {
        let src = s.nodes[i].el.src.as_deref()?;
        let im = self.images.iter().find(|im| im.src == src)?;
        Some(format!("data:{};base64,{}", mime(&im.bytes).0, b64_encode(&im.bytes)))
    }

    pub fn files(&self) -> Vec<File> {
        let mut out = vec![File::bytes(FONT_PATH, crate::text::FONT_DATA.to_vec())];
        for im in &self.images {
            out.push(File::bytes(im.path.clone(), im.bytes.clone()));
        }
        out
    }

    pub fn files_under(&self, prefix: &str) -> Vec<File> {
        self.files().into_iter().map(|f| File { path: format!("{}{}", prefix, f.path), data: f.data }).collect()
    }
}

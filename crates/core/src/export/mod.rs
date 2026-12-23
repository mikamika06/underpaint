pub mod assets;
pub mod components;
pub mod html;
pub mod modes;
pub mod names;
pub mod react;
pub mod shape;
pub mod style;
pub mod theme;
pub mod tw;

use crate::layout::Scene;
use crate::{Engine, Loaded};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Html,
    React,
    Css,
    Tailwind,
}

impl Target {
    pub fn parse(s: &str) -> Option<Target> {
        match s.trim().to_ascii_lowercase().as_str() {
            "html" | "html-css" | "web" => Some(Target::Html),
            "react" | "react-tailwind" | "vite" => Some(Target::React),
            "css" => Some(Target::Css),
            "tailwind" | "jsx" | "tsx" => Some(Target::Tailwind),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Target::Html => "html",
            Target::React => "react",
            Target::Css => "css",
            Target::Tailwind => "tailwind",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Data {
    Text(String),
    Bytes(Vec<u8>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub path: String,
    pub data: Data,
}

impl File {
    pub fn text(path: impl Into<String>, text: impl Into<String>) -> File {
        File { path: path.into(), data: Data::Text(text.into()) }
    }

    pub fn bytes(path: impl Into<String>, bytes: Vec<u8>) -> File {
        File { path: path.into(), data: Data::Bytes(bytes) }
    }

    pub fn as_text(&self) -> Option<&str> {
        match &self.data {
            Data::Text(t) => Some(t),
            Data::Bytes(_) => None,
        }
    }

    pub fn as_bytes(&self) -> &[u8] {
        match &self.data {
            Data::Text(t) => t.as_bytes(),
            Data::Bytes(b) => b,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Options {
    pub annotate: bool,
    pub inline_assets: bool,
}

pub struct Input<'a> {
    pub engine: &'a Engine,
    pub loaded: &'a Loaded,
    pub scenes: Vec<&'a Scene>,
    pub load: Option<&'a crate::image::Loader<'a>>,
}

pub fn export(input: &Input, target: Target, opts: &Options) -> Result<Vec<File>, String> {
    if input.scenes.is_empty() {
        return Err("nothing to export: the document has no screen".into());
    }
    let mut theme = theme::Theme::from_doc(&input.loaded.doc);
    let pinned: Vec<Scene> = input.scenes.iter().map(|s| modes::pin(input, input.loaded, s, &mut theme, true)).collect();
    let input = &Input { engine: input.engine, loaded: input.loaded, scenes: pinned.iter().collect(), load: input.load };
    match target {
        Target::Html => Ok(html::files(input, theme, opts)),
        Target::Css => Ok(html::css_files(input, theme)),
        Target::React => Ok(react::project(input, theme, opts)),
        Target::Tailwind => Ok(react::snippets(input, theme)),
    }
}

pub fn files_json(files: &[File]) -> serde_json::Value {
    let list: Vec<serde_json::Value> = files
        .iter()
        .map(|f| match &f.data {
            Data::Text(t) => serde_json::json!({"path": f.path, "text": t}),
            Data::Bytes(b) => serde_json::json!({"path": f.path, "base64": crate::image::b64_encode(b), "bytes": b.len()}),
        })
        .collect();
    serde_json::json!({ "files": list })
}

pub fn write_files(dir: &std::path::Path, files: &[File]) -> Result<Vec<std::path::PathBuf>, String> {
    let mut out = Vec::new();
    for f in files {
        let p = dir.join(&f.path);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {}", parent.display(), e))?;
        }
        std::fs::write(&p, f.as_bytes()).map_err(|e| format!("{}: {}", p.display(), e))?;
        out.push(p);
    }
    Ok(out)
}

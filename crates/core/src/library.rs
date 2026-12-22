use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

static MANIFEST: &str = include_str!("../../../assets/library/manifest.json");

#[cfg(feature = "embed-library")]
static FILES: &[(&str, &[u8])] = &[
    ("portrait-01", include_bytes!("../../../assets/library/portrait-01.jpg")),
    ("portrait-02", include_bytes!("../../../assets/library/portrait-02.jpg")),
    ("portrait-03", include_bytes!("../../../assets/library/portrait-03.jpg")),
    ("portrait-04", include_bytes!("../../../assets/library/portrait-04.jpg")),
    ("portrait-05", include_bytes!("../../../assets/library/portrait-05.jpg")),
    ("portrait-06", include_bytes!("../../../assets/library/portrait-06.jpg")),
    ("portrait-07", include_bytes!("../../../assets/library/portrait-07.jpg")),
    ("portrait-08", include_bytes!("../../../assets/library/portrait-08.jpg")),
    ("portrait-09", include_bytes!("../../../assets/library/portrait-09.jpg")),
    ("portrait-10", include_bytes!("../../../assets/library/portrait-10.jpg")),
    ("portrait-11", include_bytes!("../../../assets/library/portrait-11.jpg")),
    ("portrait-12", include_bytes!("../../../assets/library/portrait-12.jpg")),
    ("album-01", include_bytes!("../../../assets/library/album-01.jpg")),
    ("album-02", include_bytes!("../../../assets/library/album-02.jpg")),
    ("album-03", include_bytes!("../../../assets/library/album-03.jpg")),
    ("album-04", include_bytes!("../../../assets/library/album-04.jpg")),
    ("album-05", include_bytes!("../../../assets/library/album-05.jpg")),
    ("album-06", include_bytes!("../../../assets/library/album-06.jpg")),
    ("album-07", include_bytes!("../../../assets/library/album-07.jpg")),
    ("album-08", include_bytes!("../../../assets/library/album-08.jpg")),
    ("album-09", include_bytes!("../../../assets/library/album-09.jpg")),
    ("album-10", include_bytes!("../../../assets/library/album-10.jpg")),
    ("product-01", include_bytes!("../../../assets/library/product-01.jpg")),
    ("product-02", include_bytes!("../../../assets/library/product-02.jpg")),
    ("product-03", include_bytes!("../../../assets/library/product-03.jpg")),
    ("product-04", include_bytes!("../../../assets/library/product-04.jpg")),
    ("product-05", include_bytes!("../../../assets/library/product-05.jpg")),
    ("product-06", include_bytes!("../../../assets/library/product-06.jpg")),
    ("place-01", include_bytes!("../../../assets/library/place-01.jpg")),
    ("place-02", include_bytes!("../../../assets/library/place-02.jpg")),
    ("place-03", include_bytes!("../../../assets/library/place-03.jpg")),
    ("place-04", include_bytes!("../../../assets/library/place-04.jpg")),
    ("place-05", include_bytes!("../../../assets/library/place-05.jpg")),
    ("place-06", include_bytes!("../../../assets/library/place-06.jpg")),
    ("food-01", include_bytes!("../../../assets/library/food-01.jpg")),
    ("food-02", include_bytes!("../../../assets/library/food-02.jpg")),
    ("food-03", include_bytes!("../../../assets/library/food-03.jpg")),
    ("food-04", include_bytes!("../../../assets/library/food-04.jpg")),
    ("texture-01", include_bytes!("../../../assets/library/texture-01.jpg")),
    ("texture-02", include_bytes!("../../../assets/library/texture-02.jpg")),
    ("texture-03", include_bytes!("../../../assets/library/texture-03.jpg")),
    ("texture-04", include_bytes!("../../../assets/library/texture-04.jpg")),
];

#[cfg(not(feature = "embed-library"))]
static FILES: &[(&str, &[u8])] = &[];

#[derive(Clone, Debug)]
pub struct Item {
    pub name: String,
    pub kind: String,
    pub w: u32,
    pub h: u32,
    pub bytes: usize,
    pub tags: Vec<String>,
    pub alt: String,
}

fn items() -> &'static Vec<Item> {
    static I: OnceLock<Vec<Item>> = OnceLock::new();
    I.get_or_init(|| {
        let v: serde_json::Value = serde_json::from_str(MANIFEST).unwrap_or(serde_json::Value::Null);
        let mut out = Vec::new();
        for it in v.as_array().into_iter().flatten() {
            let s = |k: &str| it.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
            let n = |k: &str| it.get(k).and_then(|x| x.as_u64()).unwrap_or(0);
            out.push(Item {
                name: s("name"),
                kind: s("kind"),
                w: n("w") as u32,
                h: n("h") as u32,
                bytes: n("bytes") as usize,
                tags: it.get("tags").and_then(|t| t.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()).unwrap_or_default(),
                alt: s("alt"),
            });
        }
        out
    })
}

fn extra() -> &'static Mutex<HashMap<String, &'static [u8]>> {
    static E: OnceLock<Mutex<HashMap<String, &'static [u8]>>> = OnceLock::new();
    E.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn register(name: &str, bytes: Vec<u8>) {
    if let Ok(mut m) = extra().lock() {
        m.insert(name.to_string(), Box::leak(bytes.into_boxed_slice()));
    }
}

fn key(name: &str) -> String {
    let n = name.trim().to_ascii_lowercase();
    let n = n.strip_prefix("lib:").unwrap_or(&n);
    n.trim_end_matches(".jpg").to_string()
}

pub fn bytes(name: &str) -> Option<&'static [u8]> {
    let k = key(name);
    if let Some((_, b)) = FILES.iter().find(|(n, _)| *n == k) {
        return Some(b);
    }
    extra().lock().ok()?.get(&k).copied()
}

pub fn list() -> &'static [Item] {
    items()
}

pub fn get(name: &str) -> Option<&'static Item> {
    let k = key(name);
    items().iter().find(|i| i.name == k)
}

pub fn embedded() -> bool {
    !FILES.is_empty()
}

pub fn search(query: &str) -> Vec<&'static Item> {
    let words: Vec<String> = query.to_ascii_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).map(|w| w.to_string()).collect();
    if words.is_empty() {
        return items().iter().collect();
    }
    let mut scored: Vec<(f32, &Item)> = items()
        .iter()
        .filter_map(|it| {
            let mut s = 0.0;
            for w in &words {
                let stem = w.trim_end_matches('s');
                if it.name.contains(w.as_str()) || it.kind == *w || it.kind.trim_end_matches('s') == stem {
                    s += 3.0;
                } else if it.tags.iter().any(|t| t == w || t.trim_end_matches('s') == stem) {
                    s += 2.0;
                } else if stem.len() >= 3 && (it.tags.iter().any(|t| t.starts_with(stem)) || it.alt.to_ascii_lowercase().contains(stem)) {
                    s += 1.0;
                }
            }
            (s > 0.0).then_some((s, it))
        })
        .collect();
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.name.cmp(&b.1.name)));
    scored.into_iter().map(|(_, i)| i).collect()
}

pub fn listing(query: &str) -> String {
    let hits = search(query);
    if hits.is_empty() {
        return format!("no library image matches `{}`; kinds: portrait, album, product, place, food, texture. Procedural art: image \"art:aura/7\" (aura, grain, blobs, waves, rings, grid, noise; any seed; colors=\"$bg,$accent,...\")", query.trim());
    }
    let mut out: Vec<String> = hits.iter().map(|i| format!("lib:{}  {}x{}  {}  ({})", i.name, i.w, i.h, i.alt, i.tags.join(", "))).collect();
    if query.trim().is_empty() {
        out.push("Procedural art at any size: image \"art:aura/7\" (aura, grain, blobs, waves, rings, grid, noise; any seed number; colors=\"$bg,$accent,...\", first colour is the ground)".into());
    }
    out.join("\n")
}

pub fn hint(name: &str) -> String {
    let k = key(name);
    let kind = k.split('-').next().unwrap_or("");
    let same: Vec<String> = items().iter().filter(|i| i.kind == kind || i.name.starts_with(kind)).take(6).map(|i| format!("lib:{}", i.name)).collect();
    if same.is_empty() {
        "run `underpaint images` for the list".into()
    } else {
        format!("try {} or run `underpaint images {}`", same.join(", "), kind)
    }
}

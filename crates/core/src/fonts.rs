use rustybuzz::ttf_parser::{GlyphId, OutlineBuilder, Tag};
use rustybuzz::Variation;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::rc::Rc;

pub static INTER_DATA: &[u8] = include_bytes!("../../../assets/fonts/InterVariable.ttf");
pub static MANIFEST: &str = include_str!("../../../assets/fonts/manifest.json");

#[cfg(feature = "embed-fonts")]
static EMBEDDED: &[(&str, &[u8])] = &[
    ("InterVariable-Italic.ttf", include_bytes!("../../../assets/fonts/InterVariable-Italic.ttf")),
    ("Geist-Variable.ttf", include_bytes!("../../../assets/fonts/Geist-Variable.ttf")),
    ("Geist-Italic-Variable.ttf", include_bytes!("../../../assets/fonts/Geist-Italic-Variable.ttf")),
    ("Manrope-Variable.ttf", include_bytes!("../../../assets/fonts/Manrope-Variable.ttf")),
    ("PlusJakartaSans-Variable.ttf", include_bytes!("../../../assets/fonts/PlusJakartaSans-Variable.ttf")),
    ("PlusJakartaSans-Italic-Variable.ttf", include_bytes!("../../../assets/fonts/PlusJakartaSans-Italic-Variable.ttf")),
    ("DMSans-Variable.ttf", include_bytes!("../../../assets/fonts/DMSans-Variable.ttf")),
    ("DMSans-Italic-Variable.ttf", include_bytes!("../../../assets/fonts/DMSans-Italic-Variable.ttf")),
    ("SpaceGrotesk-Variable.ttf", include_bytes!("../../../assets/fonts/SpaceGrotesk-Variable.ttf")),
    ("InstrumentSerif-Regular.ttf", include_bytes!("../../../assets/fonts/InstrumentSerif-Regular.ttf")),
    ("InstrumentSerif-Italic.ttf", include_bytes!("../../../assets/fonts/InstrumentSerif-Italic.ttf")),
    ("Fraunces-Variable.ttf", include_bytes!("../../../assets/fonts/Fraunces-Variable.ttf")),
    ("Fraunces-Italic-Variable.ttf", include_bytes!("../../../assets/fonts/Fraunces-Italic-Variable.ttf")),
    ("Newsreader-Variable.ttf", include_bytes!("../../../assets/fonts/Newsreader-Variable.ttf")),
    ("Newsreader-Italic-Variable.ttf", include_bytes!("../../../assets/fonts/Newsreader-Italic-Variable.ttf")),
    ("JetBrainsMono-Variable.ttf", include_bytes!("../../../assets/fonts/JetBrainsMono-Variable.ttf")),
    ("JetBrainsMono-Italic-Variable.ttf", include_bytes!("../../../assets/fonts/JetBrainsMono-Italic-Variable.ttf")),
    ("GeistMono-Variable.ttf", include_bytes!("../../../assets/fonts/GeistMono-Variable.ttf")),
    ("GeistMono-Italic-Variable.ttf", include_bytes!("../../../assets/fonts/GeistMono-Italic-Variable.ttf")),
    ("NotoSansSymbols2-Regular.ttf", include_bytes!("../../../assets/fonts/NotoSansSymbols2-Regular.ttf")),
];

#[cfg(not(feature = "embed-fonts"))]
static EMBEDDED: &[(&str, &[u8])] = &[];

pub const DEFAULT_FAMILY: &str = "Inter";
pub const SYMBOL_FAMILY: &str = "Noto Sans Symbols 2";
pub const SYNTH_OBLIQUE: f32 = 0.25;
pub const SYNTH_BOLD_EM: f32 = 1.0 / 24.0;

#[derive(Clone, Debug, PartialEq)]
pub struct AxisInfo {
    pub tag: String,
    pub min: f32,
    pub default: f32,
    pub max: f32,
}

#[derive(Debug)]
pub struct FaceEntry {
    pub family: String,
    pub family_slug: String,
    pub face: String,
    pub file: String,
    pub category: String,
    pub italic: bool,
    pub wmin: f32,
    pub wmax: f32,
    pub axes: Vec<AxisInfo>,
    pub bytes: usize,
    pub builtin: bool,
    data: RefCell<Option<&'static [u8]>>,
}

impl FaceEntry {
    pub fn loaded(&self) -> bool {
        self.data.borrow().is_some()
    }
    pub fn data(&self) -> Option<&'static [u8]> {
        *self.data.borrow()
    }
    pub fn has_axis(&self, tag: &str) -> Option<&AxisInfo> {
        self.axes.iter().find(|a| a.tag == tag)
    }
    pub fn variable(&self) -> bool {
        self.has_axis("wght").is_some()
    }
}

pub struct Inst {
    pub id: u32,
    pub key: String,
    pub face: Rc<FaceEntry>,
    pub hb: rustybuzz::Face<'static>,
    pub wght: f32,
    pub opsz: Option<f32>,
    pub synth_bold: bool,
    pub synth_italic: bool,
    pub upem: f32,
    pub ascender: f32,
    pub descender: f32,
    pub underline_pos: f32,
    pub underline_thick: f32,
    pub strike_pos: f32,
    pub strike_thick: f32,
    pub x_height: f32,
    pub cap_height: f32,
}

impl std::fmt::Debug for Inst {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Inst({})", self.key)
    }
}

impl Inst {
    pub fn has_char(&self, ch: char) -> bool {
        self.hb.glyph_index(ch).is_some()
    }
    pub fn scale(&self, size: f32) -> f32 {
        size / self.upem
    }
    pub fn line_metrics(&self, size: f32) -> (f32, f32) {
        let k = size / self.upem;
        let fa = self.ascender * k;
        let fd = self.descender * k;
        let mut a = fa.round();
        let mut d = fd.round();
        if fa < 3.0 || fa + fd < 2.0 {
            a = fa;
            d = fd;
        } else if LINUX_DESCENT_HACK && d < fd && a >= 1.0 {
            d += 1.0;
            a -= 1.0;
        }
        (a, d)
    }
}

pub const LINUX_DESCENT_HACK: bool = false;

struct PathSink {
    pb: tiny_skia::PathBuilder,
    skew: f32,
}

impl OutlineBuilder for PathSink {
    fn move_to(&mut self, x: f32, y: f32) {
        self.pb.move_to(x + self.skew * y, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.pb.line_to(x + self.skew * y, y);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.pb.quad_to(x1 + self.skew * y1, y1, x + self.skew * y, y);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.pb.cubic_to(x1 + self.skew * y1, y1, x2 + self.skew * y2, y2, x + self.skew * y, y);
    }
    fn close(&mut self) {
        self.pb.close();
    }
}

pub fn slug(s: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            if dash && !out.is_empty() {
                out.push('-');
            }
            dash = false;
            out.push(c.to_ascii_lowercase());
        } else {
            dash = true;
        }
    }
    out
}

fn family_norm(s: &str) -> String {
    let t = s.trim().trim_matches('"').trim_matches('\'');
    let t = t.strip_suffix(" Variable").unwrap_or(t);
    t.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

thread_local! {
    static USER_FAMILIES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

pub fn bundled_families() -> Vec<String> {
    let v: serde_json::Value = serde_json::from_str(MANIFEST).unwrap_or(serde_json::Value::Null);
    v["families"].as_array().map(|a| a.iter().filter(|f| f["category"] != "symbols").filter_map(|f| f["family"].as_str().map(|s| s.to_string())).collect()).unwrap_or_default()
}

pub fn is_known_family(name: &str) -> bool {
    let n = family_norm(name);
    if n.is_empty() {
        return true;
    }
    let v: serde_json::Value = serde_json::from_str(MANIFEST).unwrap_or(serde_json::Value::Null);
    let in_manifest = v["families"].as_array().map(|a| a.iter().any(|f| f["family"].as_str().map(family_norm).as_deref() == Some(n.as_str()) || f["slug"].as_str().map(family_norm).as_deref() == Some(n.as_str()))).unwrap_or(false);
    in_manifest || USER_FAMILIES.with(|u| u.borrow().iter().any(|f| family_norm(f) == n))
}

pub fn suggest_family(name: &str) -> String {
    let n = family_norm(name);
    let mut best: Option<(usize, String)> = None;
    for fam in bundled_families() {
        let d = edit_distance(&n, &family_norm(&fam));
        if best.as_ref().map(|b| d < b.0).unwrap_or(true) {
            best = Some((d, fam));
        }
    }
    match best {
        Some((d, f)) if d <= 3 => format!(" (did you mean \"{}\"?)", f),
        _ => String::new(),
    }
}

pub fn fmt_num(v: f32) -> String {
    let r = (v * 100.0).round() / 100.0;
    if (r - r.round()).abs() < 1e-4 {
        format!("{}", r.round() as i64)
    } else {
        let s = format!("{:.2}", r);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FontInfo {
    pub family: String,
    pub faces: Vec<String>,
}

pub struct FontRegistry {
    faces: RefCell<Vec<Rc<FaceEntry>>>,
    insts: RefCell<HashMap<String, Rc<Inst>>>,
    outlines: RefCell<HashMap<(u32, u16), Option<Rc<tiny_skia::Path>>>>,
    missing: RefCell<BTreeSet<String>>,
    next_id: Cell<u32>,
    generation: Cell<u32>,
}

impl Default for FontRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl FontRegistry {
    pub fn new() -> FontRegistry {
        let reg = FontRegistry {
            faces: RefCell::new(Vec::new()),
            insts: RefCell::new(HashMap::new()),
            outlines: RefCell::new(HashMap::new()),
            missing: RefCell::new(BTreeSet::new()),
            next_id: Cell::new(1),
            generation: Cell::new(0),
        };
        reg.load_manifest();
        reg
    }

    fn load_manifest(&self) {
        let v: serde_json::Value = serde_json::from_str(MANIFEST).unwrap_or(serde_json::Value::Null);
        let mut out = Vec::new();
        for fam in v["families"].as_array().cloned().unwrap_or_default() {
            let family = fam["family"].as_str().unwrap_or("").to_string();
            let fslug = fam["slug"].as_str().unwrap_or("").to_string();
            let category = fam["category"].as_str().unwrap_or("sans-serif").to_string();
            for f in fam["faces"].as_array().cloned().unwrap_or_default() {
                let file = f["file"].as_str().unwrap_or("").to_string();
                let w = f["weight"].as_array().cloned().unwrap_or_default();
                let axes = f["axes"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .map(|a| AxisInfo {
                        tag: a["tag"].as_str().unwrap_or("").to_string(),
                        min: a["min"].as_f64().unwrap_or(0.0) as f32,
                        default: a["default"].as_f64().unwrap_or(0.0) as f32,
                        max: a["max"].as_f64().unwrap_or(0.0) as f32,
                    })
                    .collect();
                let data: Option<&'static [u8]> = if file == "InterVariable.ttf" {
                    Some(INTER_DATA)
                } else {
                    EMBEDDED.iter().find(|(n, _)| *n == file).map(|(_, d)| *d)
                };
                out.push(Rc::new(FaceEntry {
                    family: family.clone(),
                    family_slug: fslug.clone(),
                    face: f["face"].as_str().unwrap_or("").to_string(),
                    file,
                    category: category.clone(),
                    italic: f["italic"].as_bool().unwrap_or(false),
                    wmin: w.first().and_then(|x| x.as_f64()).unwrap_or(400.0) as f32,
                    wmax: w.get(1).and_then(|x| x.as_f64()).unwrap_or(400.0) as f32,
                    axes,
                    bytes: f["bytes"].as_u64().unwrap_or(0) as usize,
                    builtin: true,
                    data: RefCell::new(data),
                }));
            }
        }
        *self.faces.borrow_mut() = out;
    }

    pub fn generation(&self) -> u32 {
        self.generation.get()
    }

    pub fn faces(&self) -> Vec<Rc<FaceEntry>> {
        self.faces.borrow().clone()
    }

    pub fn family_names(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for f in self.faces.borrow().iter() {
            if !out.contains(&f.family) {
                out.push(f.family.clone());
            }
        }
        out
    }

    pub fn find_family(&self, name: &str) -> Option<String> {
        let n = family_norm(name);
        if n.is_empty() {
            return None;
        }
        self.faces.borrow().iter().find(|f| family_norm(&f.family) == n || family_norm(&f.family_slug) == n).map(|f| f.family.clone())
    }

    pub fn suggest(&self, name: &str) -> String {
        let n = family_norm(name);
        let mut best: Option<(usize, String)> = None;
        for fam in self.family_names() {
            let d = edit_distance(&n, &family_norm(&fam));
            if best.as_ref().map(|b| d < b.0).unwrap_or(true) {
                best = Some((d, fam));
            }
        }
        match best {
            Some((d, f)) if d <= 3 => format!("; did you mean \"{}\"?", f),
            _ => String::new(),
        }
    }

    pub fn missing_files(&self) -> Vec<String> {
        self.missing.borrow().iter().cloned().collect()
    }

    pub fn add_font(&self, bytes: Vec<u8>) -> Result<FontInfo, String> {
        let data: &'static [u8] = Box::leak(bytes.into_boxed_slice());
        let face = rustybuzz::ttf_parser::Face::parse(data, 0).map_err(|e| format!("not a font file: {}", e))?;
        let mut family = None;
        let mut sub = None;
        for nm in face.names() {
            if !nm.is_unicode() {
                continue;
            }
            match nm.name_id {
                16 => family = nm.to_string().or(family),
                1 if family.is_none() => family = nm.to_string(),
                17 => sub = nm.to_string().or(sub),
                2 if sub.is_none() => sub = nm.to_string(),
                _ => {}
            }
        }
        let raw_family = family.ok_or("the font has no family name")?;
        let italic = face.is_italic() || face.is_oblique() || sub.as_deref().map(|s| s.to_ascii_lowercase().contains("italic")).unwrap_or(false);
        let axes: Vec<AxisInfo> = face
            .variation_axes()
            .into_iter()
            .map(|a| AxisInfo { tag: String::from_utf8_lossy(&a.tag.to_bytes()).to_string(), min: a.min_value, default: a.def_value, max: a.max_value })
            .collect();
        let (wmin, wmax) = match axes.iter().find(|a| a.tag == "wght") {
            Some(a) => (a.min, a.max),
            None => {
                let w = face.weight().to_number() as f32;
                (w, w)
            }
        };
        let norm = family_norm(&raw_family);
        let mut faces = self.faces.borrow_mut();
        if let Some(existing) = faces.iter().find(|f| family_norm(&f.family) == norm && f.italic == italic && !f.loaded() && (f.wmin - wmin).abs() < 1.0 && (f.wmax - wmax).abs() < 1.0) {
            *existing.data.borrow_mut() = Some(data);
            let fam = existing.family.clone();
            let faces_of: Vec<String> = faces.iter().filter(|f| f.family == fam && f.loaded()).map(|f| f.face.clone()).collect();
            drop(faces);
            self.bump();
            return Ok(FontInfo { family: fam, faces: faces_of });
        }
        let family_name = faces.iter().find(|f| family_norm(&f.family) == norm).map(|f| f.family.clone()).unwrap_or_else(|| raw_family.trim_end_matches(" Variable").to_string());
        let fslug = slug(&family_name);
        let mut fname = fslug.clone();
        if italic {
            fname.push_str("-italic");
        }
        if axes.iter().all(|a| a.tag != "wght") && (wmin - 400.0).abs() > 0.5 {
            let _ = write!(fname, "-{}", wmin.round() as i32);
        }
        faces.retain(|f| f.face != fname || f.builtin);
        if faces.iter().any(|f| f.face == fname) {
            fname.push_str("-user");
        }
        USER_FAMILIES.with(|u| {
            let mut u = u.borrow_mut();
            if !u.contains(&family_name) {
                u.push(family_name.clone());
            }
        });
        faces.push(Rc::new(FaceEntry {
            family: family_name.clone(),
            family_slug: fslug,
            face: fname,
            file: String::new(),
            category: "sans-serif".into(),
            italic,
            wmin,
            wmax,
            axes,
            bytes: data.len(),
            builtin: false,
            data: RefCell::new(Some(data)),
        }));
        let faces_of: Vec<String> = faces.iter().filter(|f| f.family == family_name && f.loaded()).map(|f| f.face.clone()).collect();
        drop(faces);
        self.bump();
        Ok(FontInfo { family: family_name, faces: faces_of })
    }

    fn bump(&self) {
        self.generation.set(self.generation.get() + 1);
        self.insts.borrow_mut().clear();
        self.outlines.borrow_mut().clear();
    }

    fn candidates(&self, family: &str, loaded_only: bool) -> Vec<Rc<FaceEntry>> {
        let n = family_norm(family);
        self.faces.borrow().iter().filter(|f| (family_norm(&f.family) == n || family_norm(&f.family_slug) == n) && (!loaded_only || f.loaded())).cloned().collect()
    }

    pub fn select(&self, family: &str, weight: f32, italic: bool, size: f32) -> Rc<Inst> {
        let fam = if family.trim().is_empty() { DEFAULT_FAMILY } else { family };
        if let Some(i) = self.select_in(fam, weight, italic, size) {
            return i;
        }
        if let Some(i) = self.select_in(DEFAULT_FAMILY, weight, italic, size) {
            return i;
        }
        self.inter_regular(weight, size)
    }

    fn inter_regular(&self, weight: f32, size: f32) -> Rc<Inst> {
        let face = self.faces.borrow().iter().find(|f| f.file == "InterVariable.ttf").cloned().expect("bundled Inter");
        self.instance(&face, weight, size, false, false)
    }

    pub fn select_in(&self, family: &str, weight: f32, italic: bool, size: f32) -> Option<Rc<Inst>> {
        let all = self.candidates(family, false);
        if all.is_empty() {
            return None;
        }
        let styled: Vec<Rc<FaceEntry>> = {
            let same: Vec<Rc<FaceEntry>> = all.iter().filter(|f| f.italic == italic).cloned().collect();
            if same.is_empty() {
                all.clone()
            } else {
                same
            }
        };
        let pick = pick_weight(&styled, weight)?;
        let face = styled[pick].clone();
        if !face.loaded() {
            if !face.file.is_empty() {
                self.missing.borrow_mut().insert(face.file.clone());
            }
            let loaded: Vec<Rc<FaceEntry>> = self.candidates(family, true);
            let loaded_styled: Vec<Rc<FaceEntry>> = {
                let same: Vec<Rc<FaceEntry>> = loaded.iter().filter(|f| f.italic == italic).cloned().collect();
                if same.is_empty() {
                    loaded.clone()
                } else {
                    same
                }
            };
            let p = pick_weight(&loaded_styled, weight)?;
            let f2 = loaded_styled[p].clone();
            let synth_i = italic && !f2.italic;
            let synth_b = weight >= 600.0 && f2.wmax < 600.0;
            return Some(self.instance(&f2, weight, size, synth_b, synth_i));
        }
        let synth_i = italic && !face.italic;
        let synth_b = weight >= 600.0 && face.wmax < 600.0;
        Some(self.instance(&face, weight, size, synth_b, synth_i))
    }

    pub fn chain(&self, primary: &Rc<Inst>, weight: f32, italic: bool, size: f32) -> Vec<Rc<Inst>> {
        let mut out = vec![primary.clone()];
        if family_norm(&primary.face.family) != family_norm(DEFAULT_FAMILY) {
            if let Some(i) = self.select_in(DEFAULT_FAMILY, weight, italic, size) {
                out.push(i);
            }
        }
        if let Some(i) = self.select_in(SYMBOL_FAMILY, weight, italic, size) {
            if i.face.family == SYMBOL_FAMILY {
                out.push(i);
            }
        }
        out
    }

    pub fn instance(&self, face: &Rc<FaceEntry>, weight: f32, size: f32, synth_bold: bool, synth_italic: bool) -> Rc<Inst> {
        let wght = match face.has_axis("wght") {
            Some(a) => weight.clamp(a.min, a.max),
            None => face.wmin,
        };
        let opsz = face.has_axis("opsz").map(|a| size.clamp(a.min, a.max));
        let mut key = face.face.clone();
        let mut coords: Vec<String> = Vec::new();
        if face.has_axis("wght").is_some() {
            coords.push(format!("wght={}", fmt_num(wght)));
        }
        if let Some(o) = opsz {
            coords.push(format!("opsz={}", fmt_num(o)));
        }
        if synth_bold {
            coords.push("synb=1".into());
        }
        if synth_italic {
            coords.push("syni=1".into());
        }
        if !coords.is_empty() {
            key.push('@');
            key.push_str(&coords.join(","));
        }
        if let Some(i) = self.insts.borrow().get(&key) {
            return i.clone();
        }
        let data = face.data().unwrap_or(INTER_DATA);
        let mut hb = rustybuzz::Face::from_slice(data, 0).expect("font parses");
        let mut vars = Vec::new();
        if face.has_axis("wght").is_some() {
            vars.push(Variation { tag: Tag::from_bytes(b"wght"), value: wght });
        }
        if let Some(o) = opsz {
            vars.push(Variation { tag: Tag::from_bytes(b"opsz"), value: o });
        }
        if !vars.is_empty() {
            hb.set_variations(&vars);
        }
        let upem = hb.units_per_em() as f32;
        let ascender = hb.ascender() as f32;
        let descender = -(hb.descender() as f32);
        let (underline_pos, underline_thick) = match hb.underline_metrics() {
            Some(m) => (-(m.position as f32), m.thickness as f32),
            None => (upem * 0.1, upem / 14.0),
        };
        let (strike_pos, strike_thick) = match hb.strikeout_metrics() {
            Some(m) => (m.position as f32, m.thickness as f32),
            None => (upem * 0.3, upem / 14.0),
        };
        let x_height = hb.x_height().map(|v| v as f32).unwrap_or(upem * 0.53);
        let cap_height = hb.capital_height().map(|v| v as f32).unwrap_or(upem * 0.7);
        let id = self.next_id.get();
        self.next_id.set(id + 1);
        let inst = Rc::new(Inst {
            id,
            key: key.clone(),
            face: face.clone(),
            hb,
            wght,
            opsz,
            synth_bold,
            synth_italic,
            upem,
            ascender,
            descender,
            underline_pos,
            underline_thick,
            strike_pos,
            strike_thick,
            x_height,
            cap_height,
        });
        self.insts.borrow_mut().insert(key, inst.clone());
        inst
    }

    pub fn by_key(&self, key: &str) -> Option<Rc<Inst>> {
        if let Some(i) = self.insts.borrow().get(key) {
            return Some(i.clone());
        }
        let (face_slug, coords) = match key.split_once('@') {
            Some((a, b)) => (a, b),
            None => (key, ""),
        };
        let face = self.faces.borrow().iter().find(|f| f.face == face_slug && f.loaded()).cloned()?;
        let mut wght = face.wmin.max(400.0).min(face.wmax);
        let mut size = face.has_axis("opsz").map(|a| a.default).unwrap_or(16.0);
        let mut sb = false;
        let mut si = false;
        for c in coords.split(',').filter(|c| !c.is_empty()) {
            let (k, v) = c.split_once('=')?;
            let v: f32 = v.parse().ok()?;
            match k {
                "wght" => wght = v,
                "opsz" => size = v,
                "synb" => sb = v != 0.0,
                "syni" => si = v != 0.0,
                _ => {}
            }
        }
        Some(self.instance(&face, wght, size, sb, si))
    }

    pub fn outline(&self, inst: &Inst, gid: u16) -> Option<Rc<tiny_skia::Path>> {
        let k = (inst.id, gid);
        if let Some(p) = self.outlines.borrow().get(&k) {
            return p.clone();
        }
        let mut sink = PathSink { pb: tiny_skia::PathBuilder::new(), skew: if inst.synth_italic { SYNTH_OBLIQUE } else { 0.0 } };
        let path = inst.hb.outline_glyph(GlyphId(gid), &mut sink).and_then(|_| sink.pb.finish()).map(Rc::new);
        self.outlines.borrow_mut().insert(k, path.clone());
        path
    }

    pub fn glyph_path_svg(&self, key: &str, gid: u16) -> Option<String> {
        let inst = self.by_key(key)?;
        let p = self.outline(&inst, gid)?;
        let k = 1.0 / inst.upem;
        let tp = (*p).clone().transform(tiny_skia::Transform::from_row(k, 0.0, 0.0, -k, 0.0, 0.0))?;
        Some(path_d_precise(&tp))
    }

    pub fn css_stack(&self, family: &str) -> String {
        let fam = self.find_family(family).unwrap_or_else(|| DEFAULT_FAMILY.to_string());
        let mut parts = vec![format!("\"{}\"", fam)];
        if fam != DEFAULT_FAMILY {
            parts.push(format!("\"{}\"", DEFAULT_FAMILY));
        }
        parts.push(format!("\"{}\"", SYMBOL_FAMILY));
        let generic = self.faces.borrow().iter().find(|f| f.family == fam).map(|f| f.category.clone()).unwrap_or_else(|| "sans-serif".into());
        parts.push(if generic == "symbols" { "sans-serif".into() } else { generic });
        parts.join(",")
    }

    pub fn css_font_faces(&self, families: &[String], url: &dyn Fn(&FaceEntry) -> Option<String>) -> String {
        let mut want: Vec<String> = families.iter().filter_map(|f| self.find_family(f)).collect();
        for d in [DEFAULT_FAMILY, SYMBOL_FAMILY] {
            if !want.iter().any(|w| w == d) {
                want.push(d.to_string());
            }
        }
        let mut out = String::new();
        for f in self.faces.borrow().iter() {
            if !want.contains(&f.family) {
                continue;
            }
            let Some(u) = url(f) else { continue };
            let _ = writeln!(
                out,
                "@font-face{{font-family:\"{}\";src:url(\"{}\") format(\"truetype\");font-weight:{} {};font-style:{};font-display:block}}",
                f.family,
                u,
                fmt_num(f.wmin),
                fmt_num(f.wmax),
                if f.italic { "italic" } else { "normal" }
            );
        }
        out
    }

    pub fn families_json(&self) -> serde_json::Value {
        let mut fams: Vec<serde_json::Value> = Vec::new();
        for name in self.family_names() {
            let faces: Vec<serde_json::Value> = self
                .faces
                .borrow()
                .iter()
                .filter(|f| f.family == name)
                .map(|f| {
                    serde_json::json!({
                        "face": f.face, "file": f.file, "italic": f.italic,
                        "weight": [f.wmin, f.wmax],
                        "axes": f.axes.iter().map(|a| serde_json::json!({"tag": a.tag, "min": a.min, "default": a.default, "max": a.max})).collect::<Vec<_>>(),
                        "loaded": f.loaded(), "builtin": f.builtin,
                    })
                })
                .collect();
            let cat = self.faces.borrow().iter().find(|f| f.family == name).map(|f| f.category.clone()).unwrap_or_default();
            fams.push(serde_json::json!({"family": name, "slug": slug(&name), "category": cat, "faces": faces}));
        }
        serde_json::json!({"families": fams})
    }
}

fn pick_weight(faces: &[Rc<FaceEntry>], desired: f32) -> Option<usize> {
    if faces.is_empty() {
        return None;
    }
    if let Some(i) = faces.iter().position(|f| f.wmin <= desired && desired <= f.wmax) {
        return Some(i);
    }
    let above = |lo: f32, hi: f32| -> Option<usize> {
        faces.iter().enumerate().filter(|(_, f)| f.wmin >= lo && f.wmin <= hi).min_by(|a, b| a.1.wmin.total_cmp(&b.1.wmin)).map(|(i, _)| i)
    };
    let below = |hi: f32| -> Option<usize> { faces.iter().enumerate().filter(|(_, f)| f.wmax <= hi).max_by(|a, b| a.1.wmax.total_cmp(&b.1.wmax)).map(|(i, _)| i) };
    if (400.0..=500.0).contains(&desired) {
        above(desired, 500.0).or_else(|| below(desired)).or_else(|| above(500.0, f32::INFINITY))
    } else if desired < 400.0 {
        below(desired).or_else(|| above(desired, f32::INFINITY))
    } else {
        above(desired, f32::INFINITY).or_else(|| below(desired))
    }
}

fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let c = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + c);
        }
        prev = cur;
    }
    prev[b.len()]
}

pub fn path_d_precise(p: &tiny_skia::Path) -> String {
    use tiny_skia::PathSegment;
    let f = |v: f32| {
        let r = (v * 10000.0).round() / 10000.0;
        let s = format!("{}", r);
        if s == "-0" {
            "0".to_string()
        } else {
            s
        }
    };
    let mut d = String::new();
    for seg in p.segments() {
        match seg {
            PathSegment::MoveTo(a) => {
                let _ = write!(d, "M{} {}", f(a.x), f(a.y));
            }
            PathSegment::LineTo(a) => {
                let _ = write!(d, "L{} {}", f(a.x), f(a.y));
            }
            PathSegment::QuadTo(a, b) => {
                let _ = write!(d, "Q{} {} {} {}", f(a.x), f(a.y), f(b.x), f(b.y));
            }
            PathSegment::CubicTo(a, b, c) => {
                let _ = write!(d, "C{} {} {} {} {} {}", f(a.x), f(a.y), f(b.x), f(b.y), f(c.x), f(c.y));
            }
            PathSegment::Close => d.push('Z'),
        }
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_selects_and_keys() {
        let r = FontRegistry::new();
        let i = r.select("Inter", 600.0, false, 20.0);
        assert_eq!(i.key, "inter@wght=600,opsz=20");
        let small = r.select("", 400.0, false, 11.0);
        assert_eq!(small.key, "inter@wght=400,opsz=14");
        assert!(r.find_family("plus jakarta sans").is_some());
        assert!(r.find_family("PlusJakartaSans").is_some());
        assert!(r.find_family("Comic Sans").is_none());
        let unknown = r.select("Comic Sans", 400.0, false, 16.0);
        assert_eq!(unknown.face.family, "Inter");
        let p = r.glyph_path_svg("inter@wght=600,opsz=20", i.hb.glyph_index('H').unwrap().0).unwrap();
        assert!(p.starts_with('M'));
    }

    #[cfg(feature = "embed-fonts")]
    #[test]
    fn every_bundled_face_loads() {
        let r = FontRegistry::new();
        for f in r.faces() {
            assert!(f.loaded(), "{} not embedded", f.file);
            let i = r.instance(&f, 700.0, 16.0, false, false);
            assert!(i.hb.glyph_index('A').is_some() || f.family == SYMBOL_FAMILY, "{}", f.file);
        }
        let serif = r.select("Instrument Serif", 700.0, true, 40.0);
        assert_eq!(serif.key, "instrument-serif-italic@synb=1");
        let sg = r.select("Space Grotesk", 400.0, true, 16.0);
        assert!(sg.synth_italic);
        let fr = r.select("Fraunces", 300.0, false, 48.0);
        assert_eq!(fr.key, "fraunces@wght=300,opsz=48");
        let sym = r.chain(&r.select("Geist", 400.0, false, 16.0), 400.0, false, 16.0);
        assert_eq!(sym.len(), 3);
        assert!(sym[2].has_char('\u{2605}'));
    }

    #[test]
    fn weight_matching_follows_css() {
        let mk = |a: f32, b: f32| {
            Rc::new(FaceEntry {
                family: "X".into(),
                family_slug: "x".into(),
                face: format!("x-{}", a),
                file: String::new(),
                category: String::new(),
                italic: false,
                wmin: a,
                wmax: b,
                axes: vec![],
                bytes: 0,
                builtin: false,
                data: RefCell::new(None),
            })
        };
        let faces = vec![mk(300.0, 300.0), mk(400.0, 400.0), mk(700.0, 700.0)];
        assert_eq!(pick_weight(&faces, 500.0), Some(1));
        assert_eq!(pick_weight(&faces, 600.0), Some(2));
        assert_eq!(pick_weight(&faces, 350.0), Some(0));
        assert_eq!(pick_weight(&faces, 900.0), Some(2));
    }
}

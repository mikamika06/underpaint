use crate::fonts::{FontRegistry, Inst};
use crate::layout::Rect;
use crate::model::{El, TextAlign};
use crate::value::{parse_bool, parse_color, parse_num, parse_weight, Color};
use rustybuzz::ttf_parser::Tag;
use rustybuzz::{Direction, UnicodeBuffer};
use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

pub use crate::fonts::INTER_DATA as FONT_DATA;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
pub enum Case {
    #[default]
    None,
    Upper,
    Lower,
    Title,
}

impl Case {
    pub fn parse(v: &str) -> Result<Case, String> {
        Ok(match v.trim().to_ascii_lowercase().as_str() {
            "upper" | "uppercase" => Case::Upper,
            "lower" | "lowercase" => Case::Lower,
            "title" | "capitalize" => Case::Title,
            "none" | "normal" | "" => Case::None,
            other => return Err(format!("case must be upper, lower, title or none, found `{}`", other)),
        })
    }
    pub fn css(self) -> &'static str {
        match self {
            Case::None => "none",
            Case::Upper => "uppercase",
            Case::Lower => "lowercase",
            Case::Title => "capitalize",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum VAlign {
    #[default]
    Top,
    Center,
    Bottom,
}

impl VAlign {
    pub fn parse(v: &str) -> Result<VAlign, String> {
        Ok(match v.trim().to_ascii_lowercase().as_str() {
            "top" | "start" => VAlign::Top,
            "center" | "middle" => VAlign::Center,
            "bottom" | "end" => VAlign::Bottom,
            other => return Err(format!("valign must be top, center or bottom, found `{}`", other)),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Feature {
    pub tag: [u8; 4],
    pub value: u32,
}

impl Feature {
    pub fn css(&self) -> String {
        let t = String::from_utf8_lossy(&self.tag).to_string();
        if self.value == 1 {
            format!("\"{}\"", t)
        } else {
            format!("\"{}\" {}", t, self.value)
        }
    }
}

pub fn parse_features(v: &str) -> Result<Vec<Feature>, String> {
    let mut out = Vec::new();
    for part in v.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
        let (name, val) = if let Some(n) = part.strip_prefix('-') {
            (n, 0)
        } else if let Some((n, x)) = part.split_once('=') {
            (n, x.trim().parse::<u32>().map_err(|_| format!("feature value must be a number: `{}`", part))?)
        } else if let Some(n) = part.strip_prefix('+') {
            (n, 1)
        } else {
            (part, 1)
        };
        let b = name.trim().as_bytes();
        if b.len() != 4 || !b.iter().all(|c| c.is_ascii_alphanumeric()) {
            return Err(format!("an OpenType feature is four letters or digits, such as ss01, tnum or cv11; found `{}`", name));
        }
        out.push(Feature { tag: [b[0], b[1], b[2], b[3]], value: val });
    }
    Ok(out)
}

#[derive(Clone, Debug, PartialEq)]
pub struct RunStyle {
    pub family: String,
    pub size: f32,
    pub weight: f32,
    pub italic: bool,
    pub tracking: f32,
    pub color: Color,
    pub underline: bool,
    pub strike: bool,
    pub case: Case,
    pub features: Vec<Feature>,
}

impl RunStyle {
    pub fn plain(size: f32, weight: f32) -> RunStyle {
        RunStyle {
            family: String::new(),
            size,
            weight,
            italic: false,
            tracking: 0.0,
            color: Color::BLACK,
            underline: false,
            strike: false,
            case: Case::None,
            features: Vec::new(),
        }
    }

    fn shape_hash<H: Hasher>(&self, h: &mut H) {
        self.family.hash(h);
        self.size.to_bits().hash(h);
        self.weight.to_bits().hash(h);
        self.italic.hash(h);
        self.tracking.to_bits().hash(h);
        self.case.hash(h);
        self.features.hash(h);
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Span {
    pub text: String,
    pub line: usize,
    pub family: Option<String>,
    pub size: Option<f32>,
    pub weight: Option<f32>,
    pub italic: Option<bool>,
    pub color: Option<Color>,
    pub tracking: Option<f32>,
    pub underline: Option<bool>,
    pub strike: Option<bool>,
    pub case: Option<Case>,
    pub features: Option<Vec<Feature>>,
}

impl Span {
    pub fn apply(&mut self, key: &str, v: &str) -> Result<(), String> {
        match key.to_ascii_lowercase().as_str() {
            "font" | "family" | "font-family" => self.family = Some(v.trim().to_string()),
            "size" | "font-size" => self.size = Some(parse_num(v)?),
            "weight" | "font-weight" => self.weight = Some(parse_weight(v)?),
            "italic" => self.italic = Some(parse_bool(v)?),
            "color" | "fg" => self.color = Some(parse_color(v)?),
            "tracking" | "letter-spacing" | "ls" => self.tracking = Some(parse_num(v)?),
            "underline" => self.underline = Some(parse_bool(v)?),
            "strike" => self.strike = Some(parse_bool(v)?),
            "case" => self.case = Some(Case::parse(v)?),
            "features" => self.features = Some(merge_features(self.features.take().unwrap_or_default(), parse_features(v)?)),
            "tabular" => {
                let on = parse_bool(v)?;
                let f = Feature { tag: *b"tnum", value: on as u32 };
                self.features = Some(merge_features(self.features.take().unwrap_or_default(), vec![f]));
            }
            "text" | "content" => self.text = v.to_string(),
            other => return Err(format!("unknown span property `{}`; spans take font size weight italic color tracking underline strike case features tabular", other)),
        }
        Ok(())
    }

    pub fn style_over(&self, base: &RunStyle) -> RunStyle {
        let mut s = base.clone();
        if let Some(f) = &self.family {
            s.family = f.clone();
        }
        if let Some(v) = self.size {
            s.size = v;
        }
        if let Some(v) = self.weight {
            s.weight = v;
        }
        if let Some(v) = self.italic {
            s.italic = v;
        }
        if let Some(v) = self.color {
            s.color = v;
        }
        if let Some(v) = self.tracking {
            s.tracking = v;
        }
        if let Some(v) = self.underline {
            s.underline = v;
        }
        if let Some(v) = self.strike {
            s.strike = v;
        }
        if let Some(v) = self.case {
            s.case = v;
        }
        if let Some(f) = &self.features {
            s.features = merge_features(s.features.clone(), f.clone());
        }
        s
    }
}

pub fn merge_features(mut base: Vec<Feature>, add: Vec<Feature>) -> Vec<Feature> {
    for f in add {
        base.retain(|b| b.tag != f.tag);
        base.push(f);
    }
    base
}

#[derive(Clone, Debug, PartialEq)]
pub struct RichText {
    pub runs: Vec<(String, RunStyle)>,
    pub line_height: f32,
    pub justify: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextSpec {
    pub text: String,
    pub size: f32,
    pub weight: f32,
    pub tracking: f32,
    pub line_height: f32,
    pub upper: bool,
}

impl TextSpec {
    pub fn to_rich(&self) -> RichText {
        let mut st = RunStyle::plain(self.size, self.weight);
        st.tracking = self.tracking;
        if self.upper {
            st.case = Case::Upper;
        }
        RichText { runs: vec![(self.text.clone(), st)], line_height: self.line_height, justify: false }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SGlyph {
    pub gid: u16,
    pub cluster: usize,
    pub adv: f32,
    pub dx: f32,
    pub dy: f32,
    pub space: bool,
    pub gs: u16,
}

#[derive(Clone, Copy, Debug)]
pub struct PGlyph {
    pub gid: u16,
    pub x: f32,
    pub dy: f32,
    pub adv: f32,
    pub style: u16,
}

#[derive(Clone, Debug)]
pub struct TLine {
    pub glyphs: Vec<PGlyph>,
    pub width: f32,
    pub text: String,
    pub top: f32,
    pub height: f32,
    pub baseline: f32,
}

#[derive(Clone, Debug)]
pub struct GStyle {
    pub inst: Rc<Inst>,
    pub key: String,
    pub size: f32,
    pub color: Color,
    pub underline: bool,
    pub strike: bool,
    pub run: u16,
}

#[derive(Clone, Debug)]
pub struct TextLayout {
    pub lines: Vec<TLine>,
    pub line_height: f32,
    pub font_size: f32,
    pub wght: f32,
    pub opsz: f32,
    pub width: f32,
    pub natural_width: f32,
    pub truncated: bool,
    pub needed_lines: usize,
    pub baseline: f32,
    pub min_content: f32,
    pub height: f32,
    pub styles: Vec<GStyle>,
    pub runs: Vec<RunInfo>,
    pub valign: VAlign,
}

#[derive(Clone, Debug)]
pub struct RunInfo {
    pub primary: Rc<Inst>,
    pub style: RunStyle,
}

struct Para {
    start: usize,
    glyphs: Vec<SGlyph>,
    prefix: Vec<f32>,
    breaks: Vec<usize>,
}

struct Prepared {
    text: String,
    paras: Vec<Para>,
    styles: Vec<GStyle>,
    runs: Vec<RunInfo>,
}

pub struct TextEngine {
    pub fonts: FontRegistry,
    shapes: RefCell<HashMap<u64, Rc<Vec<SGlyph>>>>,
    prepared: RefCell<HashMap<u64, Rc<Prepared>>>,
    pub upem: f32,
    pub ascender: f32,
    pub descender: f32,
}

impl Default for TextEngine {
    fn default() -> Self {
        Self::new()
    }
}

pub fn opsz_for(size: f32) -> f32 {
    size.clamp(14.0, 32.0)
}

fn is_mark_or_joiner(c: char) -> bool {
    matches!(c as u32, 0x300..=0x36F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F | 0xFE00..=0xFE0F | 0x200C | 0x200D | 0xE0100..=0xE01EF)
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '\'' || c == '\u{2019}' || is_mark_or_joiner(c)
}

pub fn apply_case(runs: &[(String, RunStyle)]) -> Vec<String> {
    let mut out = Vec::with_capacity(runs.len());
    let mut prev_word = false;
    for (t, st) in runs {
        let mut s = String::with_capacity(t.len());
        for c in t.chars() {
            match st.case {
                Case::None => s.push(c),
                Case::Upper => s.extend(c.to_uppercase()),
                Case::Lower => s.extend(c.to_lowercase()),
                Case::Title => {
                    if !prev_word && c.is_alphabetic() {
                        s.extend(c.to_uppercase());
                    } else {
                        s.push(c);
                    }
                }
            }
            prev_word = is_word_char(c);
        }
        out.push(s);
    }
    out
}

impl TextEngine {
    pub fn new() -> TextEngine {
        let fonts = FontRegistry::new();
        let inter = fonts.select("Inter", 400.0, false, 14.0);
        let (upem, ascender, descender) = (inter.upem, inter.ascender, inter.descender);
        TextEngine { fonts, shapes: RefCell::new(HashMap::new()), prepared: RefCell::new(HashMap::new()), upem, ascender, descender }
    }

    pub fn add_font(&self, bytes: Vec<u8>) -> Result<crate::fonts::FontInfo, String> {
        let r = self.fonts.add_font(bytes);
        self.shapes.borrow_mut().clear();
        self.prepared.borrow_mut().clear();
        r
    }

    fn shape_segment(&self, inst: &Rc<Inst>, text: &str, start: usize, end: usize, st: &RunStyle, gs: u16) -> Vec<SGlyph> {
        let mut h = DefaultHasher::new();
        inst.id.hash(&mut h);
        st.size.to_bits().hash(&mut h);
        st.tracking.to_bits().hash(&mut h);
        st.features.hash(&mut h);
        text[start..end].hash(&mut h);
        text[..start].chars().next_back().hash(&mut h);
        text[end..].chars().next().hash(&mut h);
        let key = h.finish();
        let cached = self.shapes.borrow().get(&key).cloned();
        let base = match cached {
            Some(c) => c,
            None => {
                let scale = st.size / inst.upem;
                let mut buf = UnicodeBuffer::new();
                buf.push_str(&text[start..end]);
                let pre: String = text[..start].chars().rev().take(8).collect::<Vec<_>>().into_iter().rev().collect();
                let post: String = text[end..].chars().take(8).collect();
                if !pre.is_empty() {
                    buf.set_pre_context(&pre);
                }
                if !post.is_empty() {
                    buf.set_post_context(&post);
                }
                buf.guess_segment_properties();
                buf.set_direction(Direction::LeftToRight);
                let mut feats: Vec<rustybuzz::Feature> = Vec::new();
                if st.tracking != 0.0 {
                    for t in [b"liga", b"clig", b"dlig", b"hlig"] {
                        feats.push(rustybuzz::Feature::new(Tag::from_bytes(t), 0, ..));
                    }
                }
                for f in &st.features {
                    feats.push(rustybuzz::Feature::new(Tag::from_bytes(&f.tag), f.value, ..));
                }
                let out = rustybuzz::shape(&inst.hb, &feats, buf);
                let infos = out.glyph_infos();
                let poss = out.glyph_positions();
                let seg = &text[start..end];
                let mut glyphs = Vec::with_capacity(infos.len());
                for (i, p) in infos.iter().zip(poss.iter()) {
                    let cl = i.cluster as usize;
                    let ch = seg[cl.min(seg.len())..].chars().next().unwrap_or(' ');
                    glyphs.push(SGlyph {
                        gid: i.glyph_id as u16,
                        cluster: cl,
                        adv: p.x_advance as f32 * scale,
                        dx: p.x_offset as f32 * scale,
                        dy: p.y_offset as f32 * scale,
                        space: ch.is_whitespace(),
                        gs: 0,
                    });
                }
                if st.tracking != 0.0 {
                    let n = glyphs.len();
                    for gi in 0..n {
                        let last_of_cluster = gi + 1 == n || glyphs[gi + 1].cluster != glyphs[gi].cluster;
                        if last_of_cluster {
                            glyphs[gi].adv += st.tracking;
                        }
                    }
                }
                let rc = Rc::new(glyphs);
                self.shapes.borrow_mut().insert(key, rc.clone());
                rc
            }
        };
        base.iter().map(|g| SGlyph { cluster: g.cluster + start, gs, ..*g }).collect()
    }

    fn prepare(&self, rich: &RichText) -> Rc<Prepared> {
        let mut h = DefaultHasher::new();
        self.fonts.generation().hash(&mut h);
        for (t, st) in &rich.runs {
            t.hash(&mut h);
            st.shape_hash(&mut h);
            st.color.r.to_bits().hash(&mut h);
            st.color.g.to_bits().hash(&mut h);
            st.color.b.to_bits().hash(&mut h);
            st.color.a.to_bits().hash(&mut h);
            st.underline.hash(&mut h);
            st.strike.hash(&mut h);
        }
        let key = h.finish();
        if let Some(p) = self.prepared.borrow().get(&key) {
            return p.clone();
        }
        let cased = apply_case(&rich.runs);
        let mut text = String::new();
        let mut run_ranges = Vec::new();
        for s in &cased {
            let a = text.len();
            text.push_str(s);
            run_ranges.push((a, text.len()));
        }
        let mut runs: Vec<RunInfo> = Vec::new();
        let mut chains: Vec<Vec<Rc<Inst>>> = Vec::new();
        for (_, st) in &rich.runs {
            let primary = self.fonts.select(&st.family, st.weight, st.italic, st.size);
            chains.push(self.fonts.chain(&primary, st.weight, st.italic, st.size));
            runs.push(RunInfo { primary, style: st.clone() });
        }
        let mut styles: Vec<GStyle> = Vec::new();
        let mut style_of = |run: usize, inst: &Rc<Inst>, st: &RunStyle| -> u16 {
            if let Some(i) = styles.iter().position(|g| g.run as usize == run && g.inst.id == inst.id) {
                return i as u16;
            }
            styles.push(GStyle { inst: inst.clone(), key: inst.key.clone(), size: st.size, color: st.color, underline: st.underline, strike: st.strike, run: run as u16 });
            (styles.len() - 1) as u16
        };
        let mut paras = Vec::new();
        let mut pstart = 0usize;
        let bytes_len = text.len();
        let mut para_bounds: Vec<(usize, usize)> = Vec::new();
        for (i, c) in text.char_indices() {
            if c == '\n' {
                para_bounds.push((pstart, i));
                pstart = i + 1;
            }
        }
        para_bounds.push((pstart, bytes_len));
        for (ps, pe) in para_bounds {
            let mut glyphs: Vec<SGlyph> = Vec::new();
            for (ri, &(ra, rb)) in run_ranges.iter().enumerate() {
                let a = ra.max(ps);
                let b = rb.min(pe);
                if a >= b {
                    continue;
                }
                let chain = &chains[ri];
                let st = &rich.runs[ri].1;
                let mut seg_start = a;
                let mut seg_face = usize::MAX;
                let mut pieces: Vec<(usize, usize, usize)> = Vec::new();
                for (off, ch) in text[a..b].char_indices() {
                    let pos = a + off;
                    let fi = if chain[0].has_char(ch) {
                        0
                    } else if is_mark_or_joiner(ch) || ch.is_whitespace() || ch.is_control() {
                        if seg_face == usize::MAX {
                            0
                        } else {
                            seg_face
                        }
                    } else {
                        chain.iter().position(|f| f.has_char(ch)).unwrap_or(0)
                    };
                    if seg_face == usize::MAX {
                        seg_face = fi;
                        seg_start = pos;
                    } else if fi != seg_face {
                        pieces.push((seg_start, pos, seg_face));
                        seg_start = pos;
                        seg_face = fi;
                    }
                }
                if seg_face != usize::MAX {
                    pieces.push((seg_start, b, seg_face));
                }
                for (sa, sb, fi) in pieces {
                    let inst = &chain[fi];
                    let gs = style_of(ri, inst, st);
                    glyphs.extend(self.shape_segment(inst, &text, sa, sb, st, gs));
                }
            }
            let mut prefix = Vec::with_capacity(glyphs.len() + 1);
            prefix.push(0.0);
            let mut acc = 0.0f32;
            for g in &glyphs {
                acc += g.adv;
                prefix.push(acc);
            }
            let ptext = &text[ps..pe];
            let mut breaks = Vec::new();
            for (pos, _) in unicode_linebreak::linebreaks(ptext) {
                if pos == 0 {
                    continue;
                }
                let abs = ps + pos;
                let gi = glyphs.iter().position(|g| g.cluster >= abs).unwrap_or(glyphs.len());
                if breaks.last() != Some(&gi) {
                    breaks.push(gi);
                }
            }
            if breaks.last() != Some(&glyphs.len()) {
                breaks.push(glyphs.len());
            }
            paras.push(Para { start: ps, glyphs, prefix, breaks });
        }
        let prep = Rc::new(Prepared { text, paras, styles, runs });
        let mut cache = self.prepared.borrow_mut();
        if cache.len() > 4096 {
            cache.clear();
        }
        cache.insert(key, prep.clone());
        prep
    }

    fn trimmed_end(p: &Para, a: usize, mut b: usize) -> usize {
        while b > a && p.glyphs[b - 1].space {
            b -= 1;
        }
        b
    }

    fn seg_width(p: &Para, a: usize, b: usize) -> f32 {
        let e = Self::trimmed_end(p, a, b);
        p.prefix[e] - p.prefix[a]
    }

    fn para_end(prep: &Prepared, pi: usize) -> usize {
        if pi + 1 < prep.paras.len() {
            prep.paras[pi + 1].start - 1
        } else {
            prep.text.len()
        }
    }

    fn make_line(prep: &Prepared, pi: usize, a: usize, b: usize) -> TLine {
        let p = &prep.paras[pi];
        let e = Self::trimmed_end(p, a, b);
        let mut glyphs = Vec::with_capacity(e - a);
        let mut x = 0.0;
        for g in &p.glyphs[a..e] {
            glyphs.push(PGlyph { gid: g.gid, x: x + g.dx, dy: g.dy, adv: g.adv, style: g.gs });
            x += g.adv;
        }
        let pend = Self::para_end(prep, pi);
        let start = p.glyphs.get(a).map(|g| g.cluster).unwrap_or(pend);
        let end = p.glyphs.get(e).map(|g| g.cluster).unwrap_or(pend);
        let text = if start <= end && end <= prep.text.len() { prep.text[start..end].to_string() } else { String::new() };
        TLine { glyphs, width: x, text, top: 0.0, height: 0.0, baseline: 0.0 }
    }

    fn break_para(prep: &Prepared, pi: usize, max: Option<f32>, out: &mut Vec<(usize, usize, usize)>) {
        let p = &prep.paras[pi];
        let n = p.glyphs.len();
        let max = match max {
            Some(m) => m,
            None => {
                out.push((pi, 0, n));
                return;
            }
        };
        let eps = 0.01;
        let mut start = 0usize;
        let mut last_fit: Option<usize> = None;
        let mut i = 0;
        let first = out.len();
        while i < p.breaks.len() {
            let bp = p.breaks[i];
            if bp <= start {
                i += 1;
                continue;
            }
            let w = Self::seg_width(p, start, bp);
            if w <= max + eps {
                last_fit = Some(bp);
                i += 1;
                continue;
            }
            match last_fit {
                Some(lf) => {
                    out.push((pi, start, lf));
                    start = lf;
                    last_fit = None;
                }
                None => {
                    out.push((pi, start, bp));
                    start = bp;
                    i += 1;
                }
            }
        }
        if start < n || out.len() == first {
            out.push((pi, start, n));
        }
    }

    pub fn rich_min_content(&self, rich: &RichText) -> f32 {
        let prep = self.prepare(rich);
        let mut best = 0.0f32;
        for p in &prep.paras {
            let mut start = 0;
            for &bp in &p.breaks {
                if bp <= start {
                    continue;
                }
                best = best.max(Self::seg_width(p, start, bp));
                start = bp;
            }
        }
        best
    }

    pub fn rich_natural(&self, rich: &RichText) -> f32 {
        let prep = self.prepare(rich);
        prep.paras.iter().map(|p| Self::seg_width(p, 0, p.glyphs.len())).fold(0.0, f32::max)
    }

    fn line_box(prep: &Prepared, line: &TLine, lh: f32) -> (f32, f32) {
        let root = &prep.runs[0];
        let ext = |inst: &Inst, size: f32| -> (f32, f32) {
            let (a, d) = inst.line_metrics(size);
            let lead = ((lh - (a + d)) / 2.0).floor();
            let top = -(a + lead);
            let bottom = d + (lh - (a + d) - lead);
            (top, bottom)
        };
        let (mut top, mut bottom) = ext(&root.primary, root.style.size);
        let mut seen: Vec<u16> = Vec::new();
        for g in &line.glyphs {
            let run = prep.styles[g.style as usize].run;
            if run == 0 || seen.contains(&run) {
                continue;
            }
            seen.push(run);
            let ri = &prep.runs[run as usize];
            let (t, b) = ext(&ri.primary, ri.style.size);
            top = top.min(t);
            bottom = bottom.max(b);
        }
        (-top, bottom - top)
    }

    pub fn layout_rich(&self, rich: &RichText, max_width: Option<f32>, max_lines: Option<usize>) -> TextLayout {
        let prep = self.prepare(rich);
        let natural = prep.paras.iter().map(|p| Self::seg_width(p, 0, p.glyphs.len())).fold(0.0, f32::max);
        let mut ranges: Vec<(usize, usize, usize)> = Vec::new();
        for pi in 0..prep.paras.len() {
            Self::break_para(&prep, pi, max_width, &mut ranges);
        }
        let needed = ranges.len();
        let mut truncated = false;
        if let Some(ml) = max_lines {
            if ranges.len() > ml && ml > 0 {
                truncated = true;
                ranges.truncate(ml);
            }
        }
        let mut lines: Vec<TLine> = Vec::with_capacity(ranges.len());
        let nl = ranges.len();
        for (li, &(pi, a, b)) in ranges.iter().enumerate() {
            let mut line = Self::make_line(&prep, pi, a, b);
            let last_of_para = b >= prep.paras[pi].glyphs.len();
            if truncated && li + 1 == nl {
                line = self.ellipsize(&prep, pi, a, b, max_width.unwrap_or(f32::INFINITY));
            } else if rich.justify && !last_of_para {
                if let Some(mw) = max_width {
                    justify_line(&prep.paras[pi], a, &mut line, mw);
                }
            }
            lines.push(line);
        }
        let lh = rich.line_height;
        let mut y = 0.0f32;
        for line in lines.iter_mut() {
            let (base, h) = Self::line_box(&prep, line, lh);
            line.top = y;
            line.height = h;
            line.baseline = y + base;
            y += h;
        }
        let width = lines.iter().map(|l| l.width).fold(0.0, f32::max);
        let root = &prep.runs[0];
        let baseline = lines.first().map(|l| l.baseline).unwrap_or_else(|| Self::line_box(&prep, &TLine { glyphs: vec![], width: 0.0, text: String::new(), top: 0.0, height: 0.0, baseline: 0.0 }, lh).0);
        TextLayout {
            lines,
            line_height: lh,
            font_size: root.style.size,
            wght: root.primary.wght,
            opsz: root.primary.opsz.unwrap_or_else(|| opsz_for(root.style.size)),
            width,
            natural_width: natural,
            truncated,
            needed_lines: needed,
            baseline,
            min_content: 0.0,
            height: y,
            styles: prep.styles.clone(),
            runs: prep.runs.clone(),
            valign: VAlign::Top,
        }
    }

    fn ellipsize(&self, prep: &Prepared, pi: usize, a: usize, b: usize, limit: f32) -> TLine {
        let p = &prep.paras[pi];
        let root = &prep.runs[0];
        let mut ell_text = String::from("\u{2026}");
        ell_text.push(' ');
        let inst = root.primary.clone();
        let st = &root.style;
        let gs_pos = prep.styles.iter().position(|g| g.run == 0 && g.inst.id == inst.id);
        let ell = self.shape_segment(&inst, &ell_text, 0, 3, st, 0);
        let ell_w: f32 = ell.iter().map(|g| g.adv).sum();
        let mut end = Self::trimmed_end(p, a, b);
        while end > a && (p.prefix[end] - p.prefix[a]) + ell_w > limit + 0.01 {
            end -= 1;
        }
        let mut line = Self::make_line(prep, pi, a, end);
        let mut x = p.prefix[end] - p.prefix[a];
        let gs = gs_pos.unwrap_or(0) as u16;
        for g in &ell {
            line.glyphs.push(PGlyph { gid: g.gid, x: x + g.dx, dy: g.dy, adv: g.adv, style: gs });
            x += g.adv;
        }
        line.width = x;
        line.text.push('\u{2026}');
        line
    }

    pub fn layout(&self, spec: &TextSpec, max_width: Option<f32>, max_lines: Option<usize>) -> TextLayout {
        self.layout_rich(&spec.to_rich(), max_width, max_lines)
    }

    pub fn min_content(&self, spec: &TextSpec) -> f32 {
        self.rich_min_content(&spec.to_rich())
    }

    pub fn rich_for(&self, e: &El) -> RichText {
        let mut base = RunStyle::plain(e.font_size, e.weight);
        base.family = e.font_family.clone().unwrap_or_default();
        base.italic = e.italic;
        base.tracking = e.tracking;
        base.color = e.color;
        base.underline = e.underline;
        base.strike = e.strike;
        base.case = if e.text_case != Case::None { e.text_case } else if e.upper { Case::Upper } else { Case::None };
        base.features = e.features.clone();
        let mut runs = vec![(e.text.clone().unwrap_or_default(), base.clone())];
        for s in &e.spans {
            runs.push((s.text.clone(), s.style_over(&base)));
        }
        RichText { runs, line_height: e.effective_line_height(), justify: e.text_justify }
    }

    pub fn layout_el(&self, e: &El, max_width: Option<f32>, max_lines: Option<usize>) -> TextLayout {
        let mut tl = self.layout_rich(&self.rich_for(e), max_width, max_lines);
        tl.valign = e.valign;
        tl
    }

    pub fn min_content_el(&self, e: &El) -> f32 {
        self.rich_min_content(&self.rich_for(e))
    }

    pub fn natural_el(&self, e: &El) -> f32 {
        self.rich_natural(&self.rich_for(e))
    }

    pub fn glyph_path(&self, gid: u16, wght: f32, opsz: f32) -> Option<tiny_skia::Path> {
        let inst = self.fonts.select("Inter", wght, false, opsz);
        self.fonts.outline(&inst, gid).map(|p| (*p).clone())
    }

    pub fn glyph_path_svg(&self, key: &str, gid: u16) -> Option<String> {
        self.fonts.glyph_path_svg(key, gid)
    }

    pub fn underline(&self, size: f32) -> (f32, f32) {
        let inst = self.fonts.select("Inter", 400.0, false, 14.0);
        let k = size / inst.upem;
        (inst.underline_pos * k, (inst.underline_thick * k).max(1.0))
    }

    pub fn missing_chars(&self, text: &str) -> Vec<char> {
        self.missing_chars_in(text, "")
    }

    pub fn missing_chars_in(&self, text: &str, family: &str) -> Vec<char> {
        let primary = self.fonts.select(family, 400.0, false, 14.0);
        let chain = self.fonts.chain(&primary, 400.0, false, 14.0);
        let mut out: Vec<char> = Vec::new();
        for ch in text.chars() {
            if ch.is_whitespace() || ch.is_control() || is_mark_or_joiner(ch) || matches!(ch, '\u{200B}'..='\u{200D}' | '\u{2060}') {
                continue;
            }
            if !chain.iter().any(|f| f.has_char(ch)) && !out.contains(&ch) {
                out.push(ch);
            }
        }
        out
    }

    pub fn missing_in_el(&self, e: &El) -> Vec<char> {
        let mut out: Vec<char> = Vec::new();
        let base = e.font_family.clone().unwrap_or_default();
        let mut parts: Vec<(String, String)> = vec![(e.text.clone().unwrap_or_default(), base.clone())];
        for sp in &e.spans {
            parts.push((sp.text.clone(), sp.family.clone().unwrap_or_else(|| base.clone())));
        }
        for (t, fam) in parts {
            for ch in self.missing_chars_in(&t, &fam) {
                if !out.contains(&ch) {
                    out.push(ch);
                }
            }
        }
        out
    }

    pub fn x_height(&self, size: f32) -> f32 {
        let inst = self.fonts.select("Inter", 400.0, false, 14.0);
        inst.x_height * size / inst.upem
    }
}

fn justify_line(p: &Para, a: usize, line: &mut TLine, max: f32) {
    let extra = max - line.width;
    if extra <= 0.01 {
        return;
    }
    let n = line.glyphs.len();
    let spaces: Vec<usize> = (0..n).filter(|&i| p.glyphs[a + i].space).collect();
    if spaces.is_empty() {
        return;
    }
    let per = extra / spaces.len() as f32;
    let mut shift = 0.0;
    for i in 0..n {
        line.glyphs[i].x += shift;
        if p.glyphs[a + i].space {
            line.glyphs[i].adv += per;
            shift += per;
        }
    }
    line.width = max;
}

pub fn missing_note(missing: &[char]) -> (String, String) {
    let list: Vec<String> = missing.iter().take(6).map(|c| c.to_string()).collect();
    let mut scripts: Vec<&str> = Vec::new();
    for ch in missing {
        let h = script_hint(*ch).unwrap_or("other symbols");
        if !scripts.contains(&h) {
            scripts.push(h);
        }
    }
    let msg = format!(
        "characters no bundled font can draw ({}: {}); Inter covers Latin, Greek and Cyrillic and Noto Sans Symbols 2 covers arrows and symbols, so these render as empty boxes",
        scripts.join(", "),
        list.join(" ")
    );
    let only_emoji = scripts.iter().all(|s| *s == "emoji" || *s == "other symbols");
    let fix = if only_emoji {
        "use an icon (icon \"...\") instead of emoji or symbols, or remove the characters".to_string()
    } else {
        format!("add a font that covers {} with use font \"File.ttf\" and set font=\"Its Family\" on the text", scripts.iter().filter(|s| **s != "emoji" && **s != "other symbols").copied().collect::<Vec<_>>().join(" and "))
    };
    (msg, fix)
}

pub fn script_hint(ch: char) -> Option<&'static str> {
    let c = ch as u32;
    Some(match c {
        0x0590..=0x05FF => "Hebrew",
        0x0600..=0x06FF | 0x0750..=0x077F | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF => "Arabic",
        0x0900..=0x097F => "Devanagari",
        0x0E00..=0x0E7F => "Thai",
        0x10A0..=0x10FF => "Georgian",
        0x0530..=0x058F => "Armenian",
        0x3040..=0x30FF | 0x31F0..=0x31FF => "Japanese",
        0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0x20000..=0x2A6DF => "Chinese/Japanese (CJK)",
        0xAC00..=0xD7AF | 0x1100..=0x11FF | 0x3130..=0x318F => "Korean",
        0x1F300..=0x1FAFF | 0x2600..=0x27BF | 0x1F000..=0x1F2FF => "emoji",
        _ => return None,
    })
}

#[derive(Clone, Debug)]
pub struct PlacedRun {
    pub style: u16,
    pub inst: Rc<Inst>,
    pub key: String,
    pub size: f32,
    pub color: Color,
    pub synth_bold: bool,
    pub glyphs: Vec<(u16, f32, f32)>,
}

#[derive(Clone, Copy, Debug)]
pub struct Deco {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub color: Color,
}

#[derive(Clone, Debug, Default)]
pub struct Placed {
    pub runs: Vec<PlacedRun>,
    pub deco: Vec<Deco>,
}

pub fn decoration_metrics(inst: &Inst, size: f32, underline: bool) -> (f32, f32) {
    let auto = (size / 10.0).max(1.0);
    let thick = auto.floor();
    if underline {
        ((auto / 2.0).ceil().max(1.0), thick)
    } else {
        let ascent = (inst.ascender * size / inst.upem).round();
        (-(ascent / 3.0 + auto / 2.0), thick)
    }
}

impl TextLayout {
    pub fn content_height(&self) -> f32 {
        self.height
    }

    pub fn y_offset(&self, box_h: f32) -> f32 {
        match self.valign {
            VAlign::Top => 0.0,
            VAlign::Center => (box_h - self.height) / 2.0,
            VAlign::Bottom => box_h - self.height,
        }
    }

    pub fn place(&self, r: Rect, align: TextAlign) -> Placed {
        let mut out = Placed::default();
        let oy = r.y + self.y_offset(r.h);
        for line in &self.lines {
            let x0 = crate::layout::line_x(r, line.width, align);
            let base = oy + line.baseline;
            let mut cur: Option<PlacedRun> = None;
            for g in &line.glyphs {
                let st = &self.styles[g.style as usize];
                if cur.as_ref().map(|c| c.style != g.style).unwrap_or(true) {
                    if let Some(c) = cur.take() {
                        out.runs.push(c);
                    }
                    cur = Some(PlacedRun { style: g.style, inst: st.inst.clone(), key: st.key.clone(), size: st.size, color: st.color, synth_bold: st.inst.synth_bold, glyphs: Vec::new() });
                }
                if let Some(c) = cur.as_mut() {
                    c.glyphs.push((g.gid, x0 + g.x, base - g.dy));
                }
            }
            if let Some(c) = cur.take() {
                out.runs.push(c);
            }
            let mut i = 0;
            while i < line.glyphs.len() {
                let st = &self.styles[line.glyphs[i].style as usize];
                let run = st.run;
                let mut j = i;
                while j < line.glyphs.len() && self.styles[line.glyphs[j].style as usize].run == run {
                    j += 1;
                }
                let ri = &self.runs[run as usize];
                let x_start = x0 + line.glyphs[i].x;
                let gl = &line.glyphs[j - 1];
                let x_end = x0 + gl.x + gl.adv;
                for (on, under) in [(ri.style.underline, true), (ri.style.strike, false)] {
                    if !on || x_end <= x_start {
                        continue;
                    }
                    let (off, th) = decoration_metrics(&ri.primary, ri.style.size, under);
                    let y = (base + off).round();
                    out.deco.push(Deco { x: x_start, y, w: x_end - x_start, h: th, color: ri.style.color });
                }
                i = j;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decorations_sit_where_chromium_puts_them() {
        let eng = TextEngine::new();
        let inst = eng.fonts.select("Inter", 400.0, false, 14.0);
        let at = |size: f32, under: bool| {
            let (off, th) = decoration_metrics(&inst, size, under);
            (off.round(), th)
        };
        for (size, under, strike) in [(8.0, (1.0, 1.0), (-3.0, 1.0)), (14.0, (1.0, 1.0), (-5.0, 1.0)), (20.0, (1.0, 2.0), (-7.0, 2.0)), (21.0, (2.0, 2.0), (-8.0, 2.0)), (44.0, (3.0, 4.0), (-17.0, 4.0)), (64.0, (4.0, 6.0), (-24.0, 6.0)), (96.0, (5.0, 9.0), (-36.0, 9.0))] {
            assert_eq!(at(size, true), under, "underline {}", size);
            assert_eq!(at(size, false), strike, "strike {}", size);
        }
    }

    fn spec(t: &str) -> TextSpec {
        TextSpec { text: t.into(), size: 16.0, weight: 400.0, tracking: 0.0, line_height: 24.0, upper: false }
    }

    #[test]
    fn shapes_and_wraps() {
        let e = TextEngine::new();
        let one = e.layout(&spec("Hello world"), None, None);
        assert_eq!(one.lines.len(), 1);
        assert!(one.width > 70.0 && one.width < 100.0, "{}", one.width);
        let wrapped = e.layout(&spec("Hello world again and again"), Some(80.0), None);
        assert!(wrapped.lines.len() >= 3);
        assert!(wrapped.lines.iter().all(|l| l.width <= 80.5 || !l.text.contains(' ')));
        let clamped = e.layout(&spec("Hello world again and again"), Some(80.0), Some(2));
        assert_eq!(clamped.lines.len(), 2);
        assert!(clamped.truncated);
        assert!(clamped.lines[1].text.ends_with('\u{2026}'));
        let bold = e.layout(&TextSpec { weight: 700.0, ..spec("Hello world") }, None, None);
        assert!(bold.width > one.width);
        assert_eq!(one.height, 24.0);
    }

    #[test]
    fn spans_share_lines() {
        let e = TextEngine::new();
        let base = RunStyle::plain(15.0, 400.0);
        let mut big = base.clone();
        big.size = 15.0;
        big.weight = 700.0;
        let rich = RichText { runs: vec![("Total ".into(), base.clone()), ("$1,204.00".into(), big), (" this month".into(), base.clone())], line_height: 22.0, justify: false };
        let tl = e.layout_rich(&rich, None, None);
        assert_eq!(tl.lines.len(), 1);
        assert_eq!(tl.height, 22.0);
        assert!(tl.styles.len() >= 2);
        let plain = e.layout_rich(&RichText { runs: vec![("Total $1,204.00 this month".into(), base.clone())], line_height: 22.0, justify: false }, None, None);
        assert!(tl.width > plain.width);
        let mut huge = base.clone();
        huge.size = 32.0;
        let tall = e.layout_rich(&RichText { runs: vec![("a ".into(), base.clone()), ("B".into(), huge)], line_height: 22.0, justify: false }, None, None);
        assert!(tall.height > 22.0, "{}", tall.height);
    }

    #[test]
    fn cases_and_features() {
        let runs = vec![("hello wORLD, it's ".to_string(), RunStyle { case: Case::Title, ..RunStyle::plain(16.0, 400.0) }), ("me".to_string(), RunStyle { case: Case::Title, ..RunStyle::plain(16.0, 400.0) })];
        let c = apply_case(&runs);
        assert_eq!(c[0], "Hello WORLD, It's ");
        assert_eq!(c[1], "Me");
        let f = parse_features("ss01,-liga,cv11=2").unwrap();
        assert_eq!(f.len(), 3);
        assert_eq!(f[1].value, 0);
        assert!(parse_features("toolong").is_err());
        let e = TextEngine::new();
        let mut st = RunStyle::plain(16.0, 400.0);
        let prop = e.layout_rich(&RichText { runs: vec![("1111".into(), st.clone())], line_height: 24.0, justify: false }, None, None);
        st.features = vec![Feature { tag: *b"tnum", value: 1 }];
        let tab = e.layout_rich(&RichText { runs: vec![("1111".into(), st)], line_height: 24.0, justify: false }, None, None);
        assert!(tab.width > prop.width + 1.0, "{} {}", tab.width, prop.width);
    }

    #[test]
    fn justify_fills_the_line() {
        let e = TextEngine::new();
        let rich = RichText { runs: vec![("one two three four five six seven eight nine ten".into(), RunStyle::plain(16.0, 400.0))], line_height: 24.0, justify: true };
        let tl = e.layout_rich(&rich, Some(150.0), None);
        assert!(tl.lines.len() > 1);
        assert!((tl.lines[0].width - 150.0).abs() < 0.01);
        assert!(tl.lines.last().unwrap().width < 150.0);
    }

    #[test]
    fn fallback_draws_symbols() {
        let e = TextEngine::new();
        assert!(e.missing_chars("Hello \u{2192}").is_empty());
        let tl = e.layout_rich(&RichText { runs: vec![("Rated \u{2B50}\u{2654}".into(), RunStyle::plain(16.0, 400.0))], line_height: 24.0, justify: false }, None, None);
        if cfg!(feature = "embed-fonts") {
            assert!(tl.styles.iter().any(|s| s.key.starts_with("noto-sans-symbols-2")), "{:?}", tl.styles.iter().map(|s| s.key.clone()).collect::<Vec<_>>());
            assert!(e.missing_chars("\u{2B50}").is_empty());
        }
        assert!(!e.missing_chars("\u{4E2D}").is_empty());
    }
}

thread_local! {
    static HTML_FONTS: FontRegistry = FontRegistry::new();
}

pub fn css_stack(family: &str) -> String {
    HTML_FONTS.with(|f| f.css_stack(family))
}

fn css_px(v: f32) -> String {
    format!("{}px", crate::fonts::fmt_num(v))
}

fn css_esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn features_css(f: &[Feature]) -> String {
    f.iter().map(|x| x.css()).collect::<Vec<_>>().join(",")
}

pub fn css_text_extra(e: &El) -> String {
    let mut c = String::new();
    if e.italic {
        c.push_str("font-style:italic;");
    }
    let case = if e.text_case != Case::None { e.text_case } else if e.upper { Case::Upper } else { Case::None };
    if case != Case::None {
        c.push_str(&format!("text-transform:{};", case.css()));
    }
    if !e.features.is_empty() {
        c.push_str(&format!("font-feature-settings:{};", features_css(&e.features)));
    }
    if e.text_justify {
        c.push_str("text-align:justify;");
    }
    if e.spans.iter().any(|s| s.underline.is_some() || s.strike.is_some()) {
        c.push_str("text-decoration:none;");
    }
    if e.valign != VAlign::Top && e.max_lines.is_none() {
        c.push_str(&format!(
            "display:flex;flex-direction:column;justify-content:{};",
            match e.valign {
                VAlign::Top => "flex-start",
                VAlign::Center => "center",
                VAlign::Bottom => "flex-end",
            }
        ));
    }
    c
}

fn span_css(s: &Span, paint: &dyn Fn(Color) -> String) -> String {
    let mut c = String::new();
    if let Some(f) = &s.family {
        c.push_str(&format!("font-family:{};", css_stack(f)));
    }
    if let Some(v) = s.size {
        c.push_str(&format!("font-size:{};", css_px(v)));
    }
    if let Some(v) = s.weight {
        c.push_str(&format!("font-weight:{};", v.round()));
    }
    if let Some(v) = s.italic {
        c.push_str(if v { "font-style:italic;" } else { "font-style:normal;" });
    }
    if let Some(v) = s.color {
        c.push_str(&format!("color:{};", paint(v)));
    }
    if let Some(v) = s.tracking {
        c.push_str(&format!("letter-spacing:{};", css_px(v)));
    }
    if let Some(v) = s.case {
        c.push_str(&format!("text-transform:{};", v.css()));
    }
    if let Some(f) = &s.features {
        c.push_str(&format!("font-feature-settings:{};", features_css(f)));
    }
    c
}

fn deco_css(u: bool, s: bool) -> String {
    match (u, s) {
        (false, false) => "text-decoration:none;".into(),
        (true, false) => "text-decoration:underline;".into(),
        (false, true) => "text-decoration:line-through;".into(),
        (true, true) => "text-decoration:underline line-through;".into(),
    }
}

pub fn html_text_content(e: &El) -> String {
    html_text_content_with(e, &|c| c.css())
}

pub fn html_text_content_with(e: &El, paint: &dyn Fn(Color) -> String) -> String {
    let split = e.spans.iter().any(|s| s.underline.is_some() || s.strike.is_some());
    let own = css_esc(e.text.as_deref().unwrap_or(""));
    let mut out = if split && !own.is_empty() { format!("<span style=\"{}\">{}</span>", deco_css(e.underline, e.strike), own) } else { own };
    for s in &e.spans {
        let mut c = span_css(s, paint);
        if split {
            c.push_str(&deco_css(s.underline.unwrap_or(e.underline), s.strike.unwrap_or(e.strike)));
        }
        out.push_str(&format!("<span style=\"{}\">{}</span>", css_esc(&c), css_esc(&s.text)));
    }
    if e.valign != VAlign::Top && e.max_lines.is_none() {
        out = format!("<div>{}</div>", out);
    }
    out
}

pub fn css_font_faces_for(s: &crate::layout::Scene, font_url: &str) -> String {
    let mut fams: Vec<String> = Vec::new();
    for n in &s.nodes {
        if let Some(f) = &n.el.font_family {
            fams.push(f.clone());
        }
        for sp in &n.el.spans {
            if let Some(f) = &sp.family {
                fams.push(f.clone());
            }
        }
    }
    let base = if font_url == "embed" {
        None
    } else if font_url.to_ascii_lowercase().ends_with(".ttf") {
        Some(font_url.rsplit_once('/').map(|(d, _)| format!("{}/", d)).unwrap_or_default())
    } else {
        Some(format!("{}/", font_url.trim_end_matches('/')))
    };
    HTML_FONTS.with(|reg| {
        reg.css_font_faces(&fams, &|f: &crate::fonts::FaceEntry| match &base {
            None => f.data().map(|d| format!("data:font/ttf;base64,{}", crate::image::b64_encode(d))),
            Some(b) => Some(format!("{}{}", b, f.file)),
        })
    })
}

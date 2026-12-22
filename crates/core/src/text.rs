use rustybuzz::ttf_parser::{GlyphId, OutlineBuilder, Tag};
use rustybuzz::{Face, UnicodeBuffer, Variation};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub static FONT_DATA: &[u8] = include_bytes!("../../../assets/fonts/InterVariable.ttf");

#[derive(Clone, Copy, Debug)]
pub struct SGlyph {
    pub gid: u16,
    pub cluster: usize,
    pub adv: f32,
    pub dx: f32,
    pub dy: f32,
    pub space: bool,
}

#[derive(Debug)]
pub struct Shaped {
    pub glyphs: Vec<SGlyph>,
    pub breaks: Vec<usize>,
    pub prefix: Vec<f32>,
}

#[derive(Clone, Copy, Debug)]
pub struct PGlyph {
    pub gid: u16,
    pub x: f32,
    pub dy: f32,
}

#[derive(Clone, Debug)]
pub struct TLine {
    pub glyphs: Vec<PGlyph>,
    pub width: f32,
    pub text: String,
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

#[derive(Hash, PartialEq, Eq, Clone)]
struct ShapeKey {
    text: String,
    size: u32,
    wght: u16,
    tracking: i32,
}

pub struct TextEngine {
    faces: RefCell<HashMap<(u16, u16), Rc<Face<'static>>>>,
    shapes: RefCell<HashMap<ShapeKey, Rc<Shaped>>>,
    paths: RefCell<HashMap<(u16, u16, u16), Option<tiny_skia::Path>>>,
    pub upem: f32,
    pub ascender: f32,
    pub descender: f32,
}

struct PathSink {
    pb: tiny_skia::PathBuilder,
}

impl OutlineBuilder for PathSink {
    fn move_to(&mut self, x: f32, y: f32) {
        self.pb.move_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.pb.line_to(x, y);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.pb.quad_to(x1, y1, x, y);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.pb.cubic_to(x1, y1, x2, y2, x, y);
    }
    fn close(&mut self) {
        self.pb.close();
    }
}

pub fn opsz_for(size: f32) -> f32 {
    size.clamp(14.0, 32.0)
}

impl Default for TextEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl TextEngine {
    pub fn new() -> TextEngine {
        let face = Face::from_slice(FONT_DATA, 0).expect("bundled font");
        let upem = face.units_per_em() as f32;
        let ascender = face.ascender() as f32;
        let descender = -(face.descender() as f32);
        TextEngine {
            faces: RefCell::new(HashMap::new()),
            shapes: RefCell::new(HashMap::new()),
            paths: RefCell::new(HashMap::new()),
            upem,
            ascender,
            descender,
        }
    }

    fn face(&self, wght: f32, opsz: f32) -> Rc<Face<'static>> {
        let key = (wght.round() as u16, (opsz * 4.0).round() as u16);
        if let Some(f) = self.faces.borrow().get(&key) {
            return f.clone();
        }
        let mut face = Face::from_slice(FONT_DATA, 0).expect("bundled font");
        face.set_variations(&[
            Variation { tag: Tag::from_bytes(b"wght"), value: key.0 as f32 },
            Variation { tag: Tag::from_bytes(b"opsz"), value: key.1 as f32 / 4.0 },
        ]);
        let rc = Rc::new(face);
        self.faces.borrow_mut().insert(key, rc.clone());
        rc
    }

    pub fn shape(&self, text: &str, size: f32, wght: f32, tracking: f32) -> Rc<Shaped> {
        let key = ShapeKey {
            text: text.to_string(),
            size: (size * 64.0).round() as u32,
            wght: wght.round() as u16,
            tracking: (tracking * 64.0).round() as i32,
        };
        if let Some(s) = self.shapes.borrow().get(&key) {
            return s.clone();
        }
        let face = self.face(wght, opsz_for(size));
        let scale = size / self.upem;
        let mut buf = UnicodeBuffer::new();
        buf.push_str(text);
        buf.guess_segment_properties();
        let out = rustybuzz::shape(&face, &[], buf);
        let infos = out.glyph_infos();
        let poss = out.glyph_positions();
        let mut glyphs = Vec::with_capacity(infos.len());
        for (i, p) in infos.iter().zip(poss.iter()) {
            let cl = i.cluster as usize;
            let ch = text[cl..].chars().next().unwrap_or(' ');
            glyphs.push(SGlyph {
                gid: i.glyph_id as u16,
                cluster: cl,
                adv: p.x_advance as f32 * scale + tracking,
                dx: p.x_offset as f32 * scale,
                dy: p.y_offset as f32 * scale,
                space: ch.is_whitespace(),
            });
        }
        let mut prefix = Vec::with_capacity(glyphs.len() + 1);
        prefix.push(0.0);
        let mut acc = 0.0f32;
        for g in &glyphs {
            acc += g.adv;
            prefix.push(acc);
        }
        let mut breaks = Vec::new();
        for (pos, _) in unicode_linebreak::linebreaks(text) {
            if pos == 0 {
                continue;
            }
            let gi = glyphs.iter().position(|g| g.cluster >= pos).unwrap_or(glyphs.len());
            if breaks.last() != Some(&gi) {
                breaks.push(gi);
            }
        }
        if breaks.last() != Some(&glyphs.len()) {
            breaks.push(glyphs.len());
        }
        let shaped = Rc::new(Shaped { glyphs, breaks, prefix });
        self.shapes.borrow_mut().insert(key, shaped.clone());
        shaped
    }

    fn trimmed_end(sh: &Shaped, a: usize, mut b: usize) -> usize {
        while b > a && sh.glyphs[b - 1].space {
            b -= 1;
        }
        b
    }

    fn width(sh: &Shaped, a: usize, b: usize) -> f32 {
        let e = Self::trimmed_end(sh, a, b);
        sh.prefix[e] - sh.prefix[a]
    }

    fn make_line(sh: &Shaped, para: &str, a: usize, b: usize) -> TLine {
        let e = Self::trimmed_end(sh, a, b);
        let mut glyphs = Vec::with_capacity(e - a);
        let mut x = 0.0;
        for g in &sh.glyphs[a..e] {
            glyphs.push(PGlyph { gid: g.gid, x: x + g.dx, dy: g.dy });
            x += g.adv;
        }
        let start = sh.glyphs.get(a).map(|g| g.cluster).unwrap_or(para.len());
        let end = sh.glyphs.get(e).map(|g| g.cluster).unwrap_or(para.len());
        let text = if start <= end && end <= para.len() { para[start..end].to_string() } else { String::new() };
        TLine { glyphs, width: x, text }
    }

    fn break_paragraph(&self, sh: &Shaped, para: &str, max: Option<f32>, out: &mut Vec<TLine>) {
        let n = sh.glyphs.len();
        let max = match max {
            Some(m) => m,
            None => {
                out.push(Self::make_line(sh, para, 0, n));
                return;
            }
        };
        let eps = 0.01;
        let mut start = 0usize;
        let mut last_fit: Option<usize> = None;
        let mut i = 0;
        while i < sh.breaks.len() {
            let bp = sh.breaks[i];
            if bp <= start {
                i += 1;
                continue;
            }
            let w = Self::width(sh, start, bp);
            if w <= max + eps {
                last_fit = Some(bp);
                i += 1;
                continue;
            }
            match last_fit {
                Some(lf) => {
                    out.push(Self::make_line(sh, para, start, lf));
                    start = lf;
                    last_fit = None;
                }
                None => {
                    out.push(Self::make_line(sh, para, start, bp));
                    start = bp;
                    i += 1;
                }
            }
        }
        if start < n || out.is_empty() {
            out.push(Self::make_line(sh, para, start, n));
        }
    }

    pub fn min_content(&self, spec: &TextSpec) -> f32 {
        let text = if spec.upper { spec.text.to_uppercase() } else { spec.text.clone() };
        let mut best = 0.0f32;
        for para in text.split('\n') {
            let sh = self.shape(para, spec.size, spec.weight, spec.tracking);
            let mut start = 0;
            for &bp in &sh.breaks {
                if bp <= start {
                    continue;
                }
                best = best.max(Self::width(&sh, start, bp));
                start = bp;
            }
        }
        best
    }

    pub fn layout(&self, spec: &TextSpec, max_width: Option<f32>, max_lines: Option<usize>) -> TextLayout {
        let text = if spec.upper { spec.text.to_uppercase() } else { spec.text.clone() };
        let mut lines = Vec::new();
        let mut natural = 0.0f32;
        let mut paras: Vec<(&str, Rc<Shaped>)> = Vec::new();
        for para in text.split('\n') {
            let sh = self.shape(para, spec.size, spec.weight, spec.tracking);
            natural = natural.max(Self::width(&sh, 0, sh.glyphs.len()));
            paras.push((para, sh));
        }
        for (para, sh) in &paras {
            self.break_paragraph(sh, para, max_width, &mut lines);
        }
        let needed = lines.len();
        let mut truncated = false;
        if let Some(ml) = max_lines {
            if lines.len() > ml && ml > 0 {
                truncated = true;
                lines.truncate(ml);
                let last = lines.last_mut().unwrap();
                let ell = self.shape("\u{2026}", spec.size, spec.weight, spec.tracking);
                let ell_w: f32 = ell.glyphs.iter().map(|g| g.adv).sum();
                let limit = max_width.unwrap_or(f32::INFINITY);
                let sh = self.shape(&last.text, spec.size, spec.weight, spec.tracking);
                let mut end = sh.glyphs.len();
                while end > 0 && Self::width(&sh, 0, end) + ell_w > limit + 0.01 {
                    end -= 1;
                }
                let mut nl = Self::make_line(&sh, &last.text, 0, end);
                let mut x = sh.prefix[end];
                for g in &ell.glyphs {
                    nl.glyphs.push(PGlyph { gid: g.gid, x: x + g.dx, dy: g.dy });
                    x += g.adv;
                }
                nl.width = x;
                nl.text.push('\u{2026}');
                *last = nl;
            }
        }
        let width = lines.iter().map(|l| l.width).fold(0.0, f32::max);
        let size = spec.size;
        let asc = (self.ascender * size / self.upem).round();
        let desc = (self.descender * size / self.upem).round();
        let lh = spec.line_height;
        let baseline = ((lh - (asc + desc)) / 2.0).floor() + asc;
        TextLayout {
            lines,
            line_height: lh,
            font_size: size,
            wght: spec.weight,
            opsz: opsz_for(size),
            width,
            natural_width: natural,
            truncated,
            needed_lines: needed,
            baseline,
            min_content: 0.0,
        }
    }

    pub fn glyph_path(&self, gid: u16, wght: f32, opsz: f32) -> Option<tiny_skia::Path> {
        let key = (wght.round() as u16, (opsz * 4.0).round() as u16, gid);
        if let Some(p) = self.paths.borrow().get(&key) {
            return p.clone();
        }
        let face = self.face(wght, opsz);
        let mut sink = PathSink { pb: tiny_skia::PathBuilder::new() };
        let path = face.outline_glyph(GlyphId(gid), &mut sink).and_then(|_| sink.pb.finish());
        self.paths.borrow_mut().insert(key, path.clone());
        path
    }

    pub fn underline(&self, size: f32) -> (f32, f32) {
        let face = self.face(400.0, 14.0);
        match face.underline_metrics() {
            Some(m) => (-(m.position as f32) * size / self.upem, (m.thickness as f32 * size / self.upem).max(1.0)),
            None => (size * 0.1, (size / 14.0).max(1.0)),
        }
    }

    pub fn missing_chars(&self, text: &str) -> Vec<char> {
        let face = self.face(400.0, 14.0);
        let mut out: Vec<char> = Vec::new();
        for ch in text.chars() {
            if ch.is_whitespace() || ch.is_control() || matches!(ch, '\u{200B}'..='\u{200D}' | '\u{FE0E}' | '\u{FE0F}' | '\u{2060}') {
                continue;
            }
            if face.glyph_index(ch).is_none() && !out.contains(&ch) {
                out.push(ch);
            }
        }
        out
    }

    pub fn x_height(&self, size: f32) -> f32 {
        let face = self.face(400.0, 14.0);
        face.x_height().map(|x| x as f32 * size / self.upem).unwrap_or(size * 0.53)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    }
}

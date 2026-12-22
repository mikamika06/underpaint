#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const BLACK: Color = Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
    pub const WHITE: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
    pub const TRANSPARENT: Color = Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };

    pub fn rgba8(r: u8, g: u8, b: u8, a: u8) -> Color {
        Color { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a: a as f32 / 255.0 }
    }

    pub fn with_alpha(self, a: f32) -> Color {
        Color { a: self.a * a, ..self }
    }

    pub fn over(self, bg: Color) -> Color {
        let a = self.a + bg.a * (1.0 - self.a);
        if a <= 0.0 {
            return Color::TRANSPARENT;
        }
        let mix = |f: f32, b: f32| (f * self.a + b * bg.a * (1.0 - self.a)) / a;
        Color { r: mix(self.r, bg.r), g: mix(self.g, bg.g), b: mix(self.b, bg.b), a }
    }

    pub fn luminance(self) -> f32 {
        fn ch(c: f32) -> f32 {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * ch(self.r) + 0.7152 * ch(self.g) + 0.0722 * ch(self.b)
    }

    pub fn contrast(self, other: Color) -> f32 {
        let a = self.luminance();
        let b = other.luminance();
        let (hi, lo) = if a > b { (a, b) } else { (b, a) };
        (hi + 0.05) / (lo + 0.05)
    }

    pub fn hex(self) -> String {
        let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        if self.a >= 0.999 {
            format!("#{:02X}{:02X}{:02X}", c(self.r), c(self.g), c(self.b))
        } else {
            format!("#{:02X}{:02X}{:02X}{:02X}", c(self.r), c(self.g), c(self.b), c(self.a))
        }
    }

    pub fn css(self) -> String {
        let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("rgba({},{},{},{:.4})", c(self.r), c(self.g), c(self.b), self.a)
    }

    pub fn skia(self) -> tiny_skia::Color {
        tiny_skia::Color::from_rgba(
            self.r.clamp(0.0, 1.0),
            self.g.clamp(0.0, 1.0),
            self.b.clamp(0.0, 1.0),
            self.a.clamp(0.0, 1.0),
        )
        .unwrap_or(tiny_skia::Color::BLACK)
    }
}

pub fn parse_color(s: &str) -> Result<Color, String> {
    let t = s.trim();
    if let Some(h) = t.strip_prefix('#') {
        let hv = |i: usize, n: usize| u8::from_str_radix(&h[i..i + n], 16).map_err(|_| format!("bad hex colour {}", t));
        return match h.len() {
            3 | 4 => {
                let mut v = [255u8; 4];
                for (i, ch) in h.chars().enumerate() {
                    let d = ch.to_digit(16).ok_or_else(|| format!("bad hex colour {}", t))? as u8;
                    v[i] = d * 17;
                }
                Ok(Color::rgba8(v[0], v[1], v[2], v[3]))
            }
            6 => Ok(Color::rgba8(hv(0, 2)?, hv(2, 2)?, hv(4, 2)?, 255)),
            8 => Ok(Color::rgba8(hv(0, 2)?, hv(2, 2)?, hv(4, 2)?, hv(6, 2)?)),
            _ => Err(format!("bad hex colour {}; use #RGB, #RRGGBB or #RRGGBBAA", t)),
        };
    }
    let lower = t.to_ascii_lowercase();
    if let Some(inner) = lower.strip_prefix("rgba(").or_else(|| lower.strip_prefix("rgb(")) {
        let inner = inner.trim_end_matches(')');
        let parts: Vec<f32> = inner.split(',').filter_map(|p| p.trim().parse().ok()).collect();
        if parts.len() >= 3 {
            let a = if parts.len() > 3 { parts[3] } else { 1.0 };
            return Ok(Color { r: parts[0] / 255.0, g: parts[1] / 255.0, b: parts[2] / 255.0, a });
        }
        return Err(format!("bad colour {}", t));
    }
    let named = match lower.as_str() {
        "white" => Color::WHITE,
        "black" => Color::BLACK,
        "transparent" | "none" => Color::TRANSPARENT,
        "red" => Color::rgba8(0xEF, 0x44, 0x44, 255),
        "green" => Color::rgba8(0x22, 0xC5, 0x5E, 255),
        "blue" => Color::rgba8(0x3B, 0x82, 0xF6, 255),
        "gray" | "grey" => Color::rgba8(0x6B, 0x72, 0x80, 255),
        "yellow" => Color::rgba8(0xEA, 0xB3, 0x08, 255),
        "orange" => Color::rgba8(0xF9, 0x73, 0x16, 255),
        "purple" => Color::rgba8(0xA8, 0x55, 0xF7, 255),
        _ => return Err(format!("unknown colour `{}`; use #RRGGBB, a $token, white, black or transparent", t)),
    };
    Ok(named)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    Solid(Color),
    Linear { angle: f32, stops: Vec<(f32, Color)> },
}

impl Paint {
    pub fn is_visible(&self) -> bool {
        match self {
            Paint::Solid(c) => c.a > 0.0,
            Paint::Linear { stops, .. } => stops.iter().any(|(_, c)| c.a > 0.0),
        }
    }
    pub fn average(&self) -> Color {
        match self {
            Paint::Solid(c) => *c,
            Paint::Linear { stops, .. } => {
                let n = stops.len().max(1) as f32;
                let mut acc = Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };
                for (_, c) in stops {
                    acc.r += c.r / n;
                    acc.g += c.g / n;
                    acc.b += c.b / n;
                    acc.a += c.a / n;
                }
                acc
            }
        }
    }
}

pub fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0;
    let mut cur = String::new();
    for c in s.chars() {
        match c {
            '(' => {
                depth += 1;
                cur.push(c)
            }
            ')' => {
                depth -= 1;
                cur.push(c)
            }
            ',' if depth == 0 => {
                out.push(cur.trim().to_string());
                cur.clear();
            }
            _ => cur.push(c),
        }
    }
    if !cur.trim().is_empty() || !out.is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

pub fn parse_paint(s: &str) -> Result<Paint, String> {
    let t = s.trim();
    let lower = t.to_ascii_lowercase();
    if let Some(inner) = lower.strip_prefix("linear(").or_else(|| lower.strip_prefix("linear-gradient(")) {
        let inner = inner.strip_suffix(')').ok_or_else(|| format!("missing ) in {}", t))?;
        let args = split_args(inner);
        let mut angle = 180.0;
        let mut cols: Vec<(Option<f32>, Color)> = Vec::new();
        for (i, a) in args.iter().enumerate() {
            let a = a.trim();
            if i == 0 {
                let num = a.trim_end_matches("deg");
                if let Ok(v) = num.parse::<f32>() {
                    angle = v;
                    continue;
                }
            }
            let mut parts = a.split_whitespace();
            let c = parse_color(parts.next().unwrap_or(""))?;
            let pos = parts.next().and_then(|p| p.trim_end_matches('%').parse::<f32>().ok()).map(|p| p / 100.0);
            cols.push((pos, c));
        }
        if cols.len() < 2 {
            return Err(format!("a gradient needs two colours: {}", t));
        }
        let n = cols.len();
        let stops = cols
            .into_iter()
            .enumerate()
            .map(|(i, (p, c))| (p.unwrap_or(i as f32 / (n - 1) as f32), c))
            .collect();
        return Ok(Paint::Linear { angle, stops });
    }
    Ok(Paint::Solid(parse_color(t)?))
}

pub fn parse_num(s: &str) -> Result<f32, String> {
    let t = s.trim().trim_end_matches("px");
    t.parse::<f32>().map_err(|_| format!("`{}` is not a number", s))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SizeSpec {
    Hug,
    Fill,
    Fixed(f32),
    Percent(f32),
}

pub fn parse_size(s: &str) -> Result<SizeSpec, String> {
    let t = s.trim().to_ascii_lowercase();
    match t.as_str() {
        "hug" | "auto" | "fit" | "hug-contents" => Ok(SizeSpec::Hug),
        "fill" | "full" | "stretch" | "100%" | "fill-container" => Ok(SizeSpec::Fill),
        _ => {
            if let Some(p) = t.strip_suffix('%') {
                return p.parse::<f32>().map(|v| SizeSpec::Percent(v / 100.0)).map_err(|_| format!("bad size {}", s));
            }
            parse_num(&t).map(SizeSpec::Fixed).map_err(|_| format!("size must be a number, fill or hug, found `{}`", s))
        }
    }
}

pub fn parse_box4(s: &str) -> Result<[f32; 4], String> {
    let parts: Vec<f32> = split_args(s).iter().map(|p| parse_num(p)).collect::<Result<_, _>>()?;
    match parts.len() {
        1 => Ok([parts[0]; 4]),
        2 => Ok([parts[0], parts[1], parts[0], parts[1]]),
        3 => Ok([parts[0], parts[1], parts[2], parts[1]]),
        4 => Ok([parts[0], parts[1], parts[2], parts[3]]),
        _ => Err(format!("expected 1 to 4 numbers, found `{}`", s)),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shadow {
    pub x: f32,
    pub y: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: Color,
}

pub fn parse_shadows(s: &str) -> Result<Vec<Shadow>, String> {
    let t = s.trim();
    if t == "none" || t.is_empty() {
        return Ok(Vec::new());
    }
    let presets = match t {
        "sm" => Some("0,1,2,0,#0F172A14"),
        "md" => Some("0,4,12,0,#0F172A1A"),
        "lg" => Some("0,12,32,0,#0F172A24"),
        _ => None,
    };
    let src = presets.unwrap_or(t);
    let mut out = Vec::new();
    for one in src.split(';') {
        let args = split_args(one);
        let nums: Vec<f32> = args.iter().filter_map(|a| parse_num(a).ok()).collect();
        let color = args.iter().find(|a| parse_num(a).is_err()).map(|c| parse_color(c)).transpose()?;
        let color = color.unwrap_or(Color::rgba8(0, 0, 0, 40));
        if nums.len() < 2 {
            return Err(format!("shadow needs x,y,blur[,spread],colour: `{}`", one));
        }
        out.push(Shadow {
            x: nums[0],
            y: nums[1],
            blur: nums.get(2).copied().unwrap_or(0.0).max(0.0),
            spread: nums.get(3).copied().unwrap_or(0.0),
            color,
        });
    }
    Ok(out)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeStyle {
    pub size: Option<f32>,
    pub line_height: Option<f32>,
    pub weight: Option<f32>,
}

pub fn parse_weight(s: &str) -> Result<f32, String> {
    let t = s.trim().to_ascii_lowercase();
    let w = match t.as_str() {
        "thin" => 100.0,
        "extralight" | "extra-light" => 200.0,
        "light" => 300.0,
        "regular" | "normal" | "book" => 400.0,
        "medium" => 500.0,
        "semibold" | "semi-bold" | "demibold" => 600.0,
        "bold" => 700.0,
        "extrabold" | "extra-bold" | "heavy" => 800.0,
        "black" => 900.0,
        _ => parse_num(&t).map_err(|_| format!("weight must be 100..900 or a name such as semibold, found `{}`", s))?,
    };
    Ok(w.clamp(100.0, 900.0))
}

pub fn parse_type_style(s: &str) -> Result<TypeStyle, String> {
    let mut ts = TypeStyle { size: None, line_height: None, weight: None };
    let parts: Vec<&str> = s.split(|c| c == '/' || c == ',' || c == ' ').filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return Err(format!("type style needs size/line-height/weight, found `{}`", s));
    }
    ts.size = Some(parse_num(parts[0])?);
    if let Some(p) = parts.get(1) {
        ts.line_height = Some(parse_num(p)?);
    }
    if let Some(p) = parts.get(2) {
        ts.weight = Some(parse_weight(p)?);
    }
    Ok(ts)
}

pub fn parse_bool(s: &str) -> Result<bool, String> {
    match s.trim().to_ascii_lowercase().as_str() {
        "true" | "yes" | "1" | "on" => Ok(true),
        "false" | "no" | "0" | "off" => Ok(false),
        _ => Err(format!("expected true or false, found `{}`", s)),
    }
}

pub fn fmt_px(v: f32) -> String {
    if v.abs() >= 10.0 || (v - v.round()).abs() < 0.05 {
        format!("{}", v.round() as i64)
    } else {
        format!("{:.1}", v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours() {
        assert_eq!(parse_color("#fff").unwrap(), Color::WHITE);
        assert!((parse_color("#00000080").unwrap().a - 0.502).abs() < 0.01);
        let c = Color::rgba8(0x77, 0x77, 0x77, 255).contrast(Color::WHITE);
        assert!((c - 4.48).abs() < 0.02, "{}", c);
        assert!((Color::BLACK.contrast(Color::WHITE) - 21.0).abs() < 0.01);
    }

    #[test]
    fn boxes_and_shadows() {
        assert_eq!(parse_box4("8,16").unwrap(), [8.0, 16.0, 8.0, 16.0]);
        let s = parse_shadows("0,4,12,#00000033").unwrap();
        assert_eq!(s[0].blur, 12.0);
        assert_eq!(parse_type_style("28/36/700").unwrap().weight, Some(700.0));
        assert!(matches!(parse_paint("linear(90,#fff,#000)").unwrap(), Paint::Linear { .. }));
    }
}

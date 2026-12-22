use tiny_skia::Pixmap;

use crate::value::{parse_color, Color};

pub const KINDS: [&str; 7] = ["aura", "grain", "blobs", "waves", "rings", "grid", "noise"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Aura,
    Grain,
    Blobs,
    Waves,
    Rings,
    Grid,
    Noise,
}

#[derive(Clone, Debug)]
pub struct Art {
    pub kind: Kind,
    pub seed: u32,
    pub colors: Vec<Color>,
}

const PALETTES: &[&[u32]] = &[
    &[0x0B0B1A, 0x5B5BD6, 0xE879F9, 0x22D3EE],
    &[0xFFF4EC, 0xFF8A65, 0xFFB4C8, 0xA79BFF],
    &[0x04130F, 0x10B981, 0xA3E635, 0x0EA5E9],
    &[0x120806, 0xF97316, 0xE11D48, 0xFBBF24],
    &[0xEEF4FF, 0x7DB4FF, 0xC4B5FD, 0x5EEAD4],
    &[0xF5EFE6, 0xE6B98F, 0xC98F6B, 0x8FA79C],
    &[0x12071C, 0xA855F7, 0xF472B6, 0x4F46E5],
    &[0x07131F, 0x2563EB, 0x38BDF8, 0xF0ABFC],
];

pub fn parse(src: &str) -> Result<Art, String> {
    let rest = src.trim().strip_prefix("art:").ok_or("art sources start with art:")?;
    let (body, query) = match rest.split_once('?') {
        Some((b, q)) => (b, Some(q)),
        None => (rest, None),
    };
    let (name, seed) = match body.split_once('/') {
        Some((n, s)) => (n, s.trim().parse::<u32>().map_err(|_| format!("art seed must be a whole number, found `{}`", s))?),
        None => (body, 1),
    };
    let kind = match name.trim().to_ascii_lowercase().as_str() {
        "aura" | "mesh" => Kind::Aura,
        "grain" | "gradient" => Kind::Grain,
        "blobs" | "glow" => Kind::Blobs,
        "waves" | "wave" => Kind::Waves,
        "rings" | "ripples" => Kind::Rings,
        "grid" | "dots" => Kind::Grid,
        "noise" | "marble" => Kind::Noise,
        other => return Err(format!("unknown art `{}`; use one of {}", other, KINDS.join(", "))),
    };
    let mut colors = Vec::new();
    if let Some(q) = query {
        for pair in q.split('&') {
            if let Some(list) = pair.strip_prefix("colors=") {
                for c in list.split(',').filter(|c| !c.trim().is_empty()) {
                    let c = c.trim();
                    let c = if c.starts_with('#') { c.to_string() } else { format!("#{}", c) };
                    colors.push(parse_color(&c)?);
                }
            }
        }
    }
    Ok(Art { kind, seed, colors })
}

pub fn with_colors(src: &str, colors: &[Color]) -> String {
    if colors.is_empty() || !src.starts_with("art:") {
        return src.to_string();
    }
    let base = src.split_once('?').map(|(b, _)| b).unwrap_or(src);
    let list: Vec<String> = colors.iter().map(|c| c.hex().trim_start_matches('#').to_string()).collect();
    format!("{}?colors={}", base, list.join(","))
}

pub fn render_src(src: &str, w: u32, h: u32, scale: f32) -> Result<Pixmap, String> {
    let art = parse(src)?;
    render(&art, w, h, scale).ok_or_else(|| "art size must be at least 1x1".into())
}

#[derive(Clone, Copy)]
struct V3(f32, f32, f32);

impl V3 {
    fn add(self, o: V3) -> V3 {
        V3(self.0 + o.0, self.1 + o.1, self.2 + o.2)
    }
    fn mul(self, k: f32) -> V3 {
        V3(self.0 * k, self.1 * k, self.2 * k)
    }
    fn lerp(self, o: V3, t: f32) -> V3 {
        V3(self.0 + (o.0 - self.0) * t, self.1 + (o.1 - self.1) * t, self.2 + (o.2 - self.2) * t)
    }
}

fn to_lin(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn to_srgb(c: f32) -> f32 {
    let c = c.max(0.0);
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

fn lin(c: Color) -> V3 {
    V3(to_lin(c.r), to_lin(c.g), to_lin(c.b))
}

fn oklab(c: V3) -> V3 {
    let l = 0.412_221_46 * c.0 + 0.536_332_55 * c.1 + 0.051_445_995 * c.2;
    let m = 0.211_903_5 * c.0 + 0.680_699_5 * c.1 + 0.107_396_96 * c.2;
    let s = 0.088_302_46 * c.0 + 0.281_718_85 * c.1 + 0.629_978_7 * c.2;
    let (l, m, s) = (l.max(0.0).cbrt(), m.max(0.0).cbrt(), s.max(0.0).cbrt());
    V3(
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    )
}

fn from_oklab(c: V3) -> V3 {
    let l = c.0 + 0.396_337_78 * c.1 + 0.215_803_76 * c.2;
    let m = c.0 - 0.105_561_346 * c.1 - 0.063_854_17 * c.2;
    let s = c.0 - 0.089_484_18 * c.1 - 1.291_485_5 * c.2;
    let (l, m, s) = (l * l * l, m * m * m, s * s * s);
    V3(
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    )
}

fn luma(c: V3) -> f32 {
    0.2126 * c.0 + 0.7152 * c.1 + 0.0722 * c.2
}

struct Rng(u64);

impl Rng {
    fn new(seed: u32, salt: u64) -> Rng {
        Rng((seed as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ salt.wrapping_mul(0xD1B5_4A32_D192_ED03) ^ 0x2545_F491_4F6C_DD1D)
    }
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

fn hash2(x: i32, y: i32, s: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343) ^ (y as u32).wrapping_mul(0xD816_3841) ^ s.wrapping_mul(0xCB1A_B31F);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5BD1_E995);
    h ^= h >> 15;
    h
}

fn unit(h: u32) -> f32 {
    (h >> 8) as f32 / (1u32 << 24) as f32
}

fn grad_noise(x: f32, y: f32, s: u32) -> f32 {
    let xi = x.floor();
    let yi = y.floor();
    let (fx, fy) = (x - xi, y - yi);
    let (xi, yi) = (xi as i32, yi as i32);
    let g = |ix: i32, iy: i32, dx: f32, dy: f32| {
        let a = unit(hash2(ix, iy, s)) * std::f32::consts::TAU;
        a.cos() * dx + a.sin() * dy
    };
    let fade = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (fade(fx), fade(fy));
    let n00 = g(xi, yi, fx, fy);
    let n10 = g(xi + 1, yi, fx - 1.0, fy);
    let n01 = g(xi, yi + 1, fx, fy - 1.0);
    let n11 = g(xi + 1, yi + 1, fx - 1.0, fy - 1.0);
    let a = n00 + (n10 - n00) * u;
    let b = n01 + (n11 - n01) * u;
    (a + (b - a) * v) * 1.414
}

fn fbm(x: f32, y: f32, s: u32, oct: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let (mut x, mut y) = (x, y);
    for i in 0..oct {
        sum += amp * grad_noise(x, y, s.wrapping_add(i * 1013));
        let (nx, ny) = (x * 1.6 - y * 1.2, x * 1.2 + y * 1.6);
        x = nx + 5.2;
        y = ny + 1.3;
        amp *= 0.5;
    }
    sum
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

struct Pal {
    ground: V3,
    lights: Vec<V3>,
    dark: bool,
}

fn palette(art: &Art) -> Pal {
    let cols: Vec<Color> = if art.colors.is_empty() {
        let p = PALETTES[(art.seed as usize) % PALETTES.len()];
        p.iter().map(|&h| Color::rgba8((h >> 16) as u8, (h >> 8) as u8, h as u8, 255)).collect()
    } else {
        art.colors.clone()
    };
    let mut v: Vec<V3> = cols.iter().map(|&c| lin(c)).collect();
    if v.len() == 1 {
        let c = v[0];
        let deep = from_oklab({
            let o = oklab(c);
            V3(0.16, o.1 * 0.5, o.2 * 0.5)
        });
        v.insert(0, deep);
        let lab = oklab(c);
        v.push(from_oklab(V3((lab.0 + 0.18).min(0.95), lab.1 * 0.6 - 0.04, lab.2 * 0.6 + 0.03)));
    }
    let ground = v[0];
    let mut lights: Vec<V3> = v[1..].to_vec();
    if lights.len() == 1 {
        let o = oklab(lights[0]);
        lights.push(from_oklab(V3(o.0, o.1 * 0.7 + o.2 * 0.4, o.2 * 0.7 - o.1 * 0.4)));
    }
    Pal { ground, lights, dark: luma(ground) < 0.18 }
}

fn mix_lab(a: V3, b: V3, t: f32) -> V3 {
    from_oklab(oklab(a).lerp(oklab(b), t.clamp(0.0, 1.0)))
}

struct Field {
    gw: usize,
    gh: usize,
    data: Vec<V3>,
}

fn field(w: u32, h: u32, long: usize, f: &dyn Fn(f32, f32) -> V3) -> Field {
    let (w, h) = (w as f32, h as f32);
    let k = (long as f32 / w.max(h)).min(1.0);
    let gw = ((w * k).round() as usize).max(2);
    let gh = ((h * k).round() as usize).max(2);
    let mut data = Vec::with_capacity(gw * gh);
    for j in 0..gh {
        for i in 0..gw {
            let x = (i as f32 + 0.5) / gw as f32 * w;
            let y = (j as f32 + 0.5) / gh as f32 * h;
            data.push(f(x, y));
        }
    }
    Field { gw, gh, data }
}

impl Field {
    fn sample(&self, x: f32, y: f32, w: f32, h: f32) -> V3 {
        let fx = (x / w * self.gw as f32 - 0.5).clamp(0.0, (self.gw - 1) as f32);
        let fy = (y / h * self.gh as f32 - 0.5).clamp(0.0, (self.gh - 1) as f32);
        let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(self.gw - 1), (y0 + 1).min(self.gh - 1));
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let (tx, ty) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
        let a = self.data[y0 * self.gw + x0].lerp(self.data[y0 * self.gw + x1], tx);
        let b = self.data[y1 * self.gw + x0].lerp(self.data[y1 * self.gw + x1], tx);
        a.lerp(b, ty)
    }
}

const LUT_N: usize = 8192;

fn lut() -> &'static [f32] {
    static L: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
    L.get_or_init(|| {
        (0..=LUT_N)
            .map(|i| {
                let s = i as f32 / LUT_N as f32;
                to_srgb(s * s)
            })
            .collect()
    })
}

fn enc(l: &[f32], c: f32) -> f32 {
    let i = (c.clamp(0.0, 1.0).sqrt() * LUT_N as f32) as usize;
    l[i.min(LUT_N)]
}

struct Scalar {
    gw: usize,
    gh: usize,
    data: Vec<f32>,
}

fn scalar(w: u32, h: u32, long: usize, f: &dyn Fn(f32, f32) -> f32) -> Scalar {
    let (w, h) = (w as f32, h as f32);
    let k = (long as f32 / w.max(h)).min(1.0);
    let gw = ((w * k).round() as usize).max(2);
    let gh = ((h * k).round() as usize).max(2);
    let mut data = Vec::with_capacity(gw * gh);
    for j in 0..gh {
        for i in 0..gw {
            data.push(f((i as f32 + 0.5) / gw as f32 * w, (j as f32 + 0.5) / gh as f32 * h));
        }
    }
    Scalar { gw, gh, data }
}

impl Scalar {
    fn sample(&self, x: f32, y: f32, w: f32, h: f32) -> f32 {
        let fx = (x / w * self.gw as f32 - 0.5).clamp(0.0, (self.gw - 1) as f32);
        let fy = (y / h * self.gh as f32 - 0.5).clamp(0.0, (self.gh - 1) as f32);
        let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(self.gw - 1), (y0 + 1).min(self.gh - 1));
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let a = self.data[y0 * self.gw + x0] + (self.data[y0 * self.gw + x1] - self.data[y0 * self.gw + x0]) * tx;
        let b = self.data[y1 * self.gw + x0] + (self.data[y1 * self.gw + x1] - self.data[y1 * self.gw + x0]) * tx;
        a + (b - a) * ty
    }
}

fn write(w: u32, h: u32, seed: u32, grain: f32, scale: f32, px: &dyn Fn(f32, f32) -> V3) -> Option<Pixmap> {
    let mut pm = Pixmap::new(w, h)?;
    let l = lut();
    let cell = scale.max(1.0);
    let data = pm.data_mut();
    for y in 0..h {
        for x in 0..w {
            let c = px(x as f32 + 0.5, y as f32 + 0.5);
            let gx = (x as f32 / cell) as i32;
            let gy = (y as f32 / cell) as i32;
            let g = if grain > 0.0 {
                let a = unit(hash2(gx, gy, seed ^ 0xA5A5));
                let b = unit(hash2(gx, gy, seed ^ 0x5A5A));
                (a + b - 1.0) * grain
            } else {
                0.0
            };
            let d = unit(hash2(x as i32, y as i32, seed ^ 0x77)) - 0.5;
            let o = ((y * w + x) * 4) as usize;
            let s = [enc(l, c.0), enc(l, c.1), enc(l, c.2)];
            for k in 0..3 {
                let v = (s[k] + g) * 255.0 + d;
                data[o + k] = v.round().clamp(0.0, 255.0) as u8;
            }
            data[o + 3] = 255;
        }
    }
    Some(pm)
}

pub fn render(art: &Art, w: u32, h: u32, scale: f32) -> Option<Pixmap> {
    if w == 0 || h == 0 {
        return None;
    }
    let pal = palette(art);
    let seed = art.seed;
    let (fw, fh) = (w as f32, h as f32);
    let m = fw.min(fh);
    let diag = (fw * fw + fh * fh).sqrt();
    match art.kind {
        Kind::Aura => aura(&pal, seed, w, h, scale, diag),
        Kind::Grain => grain(&pal, seed, w, h, scale, diag),
        Kind::Blobs => blobs(&pal, seed, w, h, scale, m),
        Kind::Waves => waves(&pal, seed, w, h, scale),
        Kind::Rings => rings(&pal, seed, w, h, scale, diag),
        Kind::Grid => grid(&pal, seed, w, h, scale, diag),
        Kind::Noise => noise(&pal, seed, w, h, scale),
    }
}

fn aura(pal: &Pal, seed: u32, w: u32, h: u32, scale: f32, diag: f32) -> Option<Pixmap> {
    let (fw, fh) = (w as f32, h as f32);
    let mut r = Rng::new(seed, 1);
    let n = 5;
    let corners = [(0.0f32, 0.0f32), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (0.5, 0.5)];
    let start = (seed as usize) % 5;
    let pts: Vec<(f32, f32, f32, V3)> = (0..n)
        .map(|i| {
            let (ax, ay) = corners[(start + i) % 5];
            let px = (ax + r.range(-0.3, 0.3)) * fw;
            let py = (ay + r.range(-0.3, 0.3)) * fh;
            let rad = r.range(0.3, 0.5) * diag;
            let c = pal.lights[i % pal.lights.len()];
            (px, py, rad, oklab(if i >= pal.lights.len() { mix_lab(c, pal.ground, 0.25) } else { c }))
        })
        .collect();
    let g = oklab(pal.ground);
    let ns = seed.wrapping_mul(7);
    let f = field(w, h, 200, &|x, y| {
        let u = x / diag * 1.8;
        let v = y / diag * 1.8;
        let wx = x + fbm(u, v, ns, 3) * diag * 0.22;
        let wy = y + fbm(u + 3.1, v - 1.7, ns ^ 9, 3) * diag * 0.22;
        let mut c = g;
        for &(px, py, rad, col) in &pts {
            let d2 = ((wx - px) * (wx - px) + (wy - py) * (wy - py)) / (rad * rad);
            c = c.lerp(col, (-d2 * 2.2).exp() * 0.92);
        }
        from_oklab(c)
    });
    write(w, h, seed, 0.012, scale, &|x, y| f.sample(x, y, fw, fh))
}

fn grain(pal: &Pal, seed: u32, w: u32, h: u32, scale: f32, diag: f32) -> Option<Pixmap> {
    let (fw, fh) = (w as f32, h as f32);
    let mut r = Rng::new(seed, 2);
    let ang = r.range(0.0, std::f32::consts::TAU);
    let (dx, dy) = (ang.cos(), ang.sin());
    let stops: Vec<V3> = std::iter::once(pal.ground).chain(pal.lights.iter().copied()).take(4).map(oklab).collect();
    let hx = r.range(0.15, 0.85) * fw;
    let hy = r.range(0.1, 0.6) * fh;
    let glow = oklab(*pal.lights.last().unwrap_or(&pal.ground));
    let f = field(w, h, 200, &|x, y| {
        let cx = x - fw / 2.0;
        let cy = y - fh / 2.0;
        let t = ((cx * dx + cy * dy) / (diag * 0.5) * 0.5 + 0.5).clamp(0.0, 1.0);
        let t = smooth(0.0, 1.0, t);
        let seg = t * (stops.len() - 1) as f32;
        let i = (seg.floor() as usize).min(stops.len() - 2);
        let mut c = stops[i].lerp(stops[i + 1], smooth(0.0, 1.0, seg - i as f32));
        let d = ((x - hx).powi(2) + (y - hy).powi(2)).sqrt() / (diag * 0.45);
        c = c.lerp(glow, (1.0 - d).max(0.0).powf(2.2) * 0.55);
        let vig = ((cx / fw).powi(2) + (cy / fh).powi(2)).sqrt();
        c.0 *= 1.0 - vig.powf(2.0) * 0.28;
        from_oklab(c)
    });
    let amp = if pal.dark { 0.075 } else { 0.06 };
    write(w, h, seed, amp, scale, &|x, y| f.sample(x, y, fw, fh))
}

fn blobs(pal: &Pal, seed: u32, w: u32, h: u32, scale: f32, m: f32) -> Option<Pixmap> {
    let (fw, fh) = (w as f32, h as f32);
    let mut r = Rng::new(seed, 3);
    let n = 3 + (seed % 2) as usize;
    let bl: Vec<(f32, f32, f32, V3, u32)> = (0..n)
        .map(|i| {
            let px = r.range(0.05, 0.95) * fw;
            let py = r.range(0.05, 0.95) * fh;
            let rad = r.range(0.3, 0.5) * m.max(0.62 * fw.max(fh));
            (px, py, rad, pal.lights[i % pal.lights.len()], seed.wrapping_add(i as u32 * 31))
        })
        .collect();
    let ground = pal.ground;
    let dark = pal.dark;
    let f = field(w, h, 240, &|x, y| {
        let mut c = ground;
        for &(px, py, rad, col, s) in &bl {
            let dx = x - px;
            let dy = y - py;
            let a = dy.atan2(dx);
            let wob = 1.0 + 0.22 * fbm(a.cos() * 1.3 + 7.0, a.sin() * 1.3 + 3.0, s, 2);
            let d = (dx * dx + dy * dy).sqrt() / (rad * wob);
            let core = 1.0 - smooth(0.0, 1.25, d);
            let halo = (-d * d * 0.9).exp() * 0.3;
            let k = (core * 0.8 + halo).min(1.0);
            c = if dark { c.add(col.mul(k * 0.85)) } else { mix_lab(c, col, k * 0.8) };
        }
        if dark {
            V3(c.0 / (1.0 + c.0 * 0.35), c.1 / (1.0 + c.1 * 0.35), c.2 / (1.0 + c.2 * 0.35))
        } else {
            c
        }
    });
    write(w, h, seed, 0.03, scale, &|x, y| f.sample(x, y, fw, fh))
}

fn waves(pal: &Pal, seed: u32, w: u32, h: u32, scale: f32) -> Option<Pixmap> {
    let (fw, fh) = (w as f32, h as f32);
    let mut r = Rng::new(seed, 4);
    let bands = 7usize;
    let freq = r.range(0.7, 1.4);
    let tilt = r.range(-0.25, 0.25);
    let ns = seed.wrapping_mul(13);
    let phases: Vec<f32> = (0..bands).map(|_| r.range(0.0, std::f32::consts::TAU)).collect();
    let cols: Vec<V3> = (0..=bands)
        .map(|i| {
            let t = i as f32 / bands as f32;
            let seg = t * pal.lights.len() as f32;
            let k = (seg.floor() as usize).min(pal.lights.len() - 1);
            let next = if k + 1 < pal.lights.len() { pal.lights[k + 1] } else { pal.lights[k] };
            let c = mix_lab(pal.lights[k], next, seg - k as f32);
            mix_lab(pal.ground, c, 0.35 + 0.65 * t)
        })
        .collect();
    let cols_w = w as usize;
    let mut edges = vec![0f32; cols_w * bands];
    for x in 0..cols_w {
        let u = (x as f32 + 0.5) / fw;
        for b in 0..bands {
            let base = (b as f32 + 1.0) / (bands as f32 + 1.0);
            let a = 0.08 + 0.04 * (b as f32 / bands as f32);
            let y = base + tilt * (u - 0.5) + a * (u * std::f32::consts::TAU * freq + phases[b]).sin() + 0.05 * fbm(u * 2.0, b as f32 * 0.7, ns, 3);
            edges[x * bands + b] = y * fh;
        }
    }
    let soft = 1.2 * scale.max(1.0);
    let shade = fh * 0.05;
    write(w, h, seed, 0.022, scale, &|x, y| {
        let xi = (x as usize).min(cols_w - 1);
        let e = &edges[xi * bands..xi * bands + bands];
        let mut c = cols[0];
        for b in 0..bands {
            let d = y - e[b];
            let t = smooth(-soft * 0.5, soft * 0.5, d);
            if t <= 0.0 {
                continue;
            }
            let below = if d > 0.0 { 1.0 - (-(d / shade)).exp() } else { 0.0 };
            let lit = cols[b + 1].mul(0.78 + 0.22 * below);
            c = c.lerp(lit, t);
        }
        c
    })
}

fn rings(pal: &Pal, seed: u32, w: u32, h: u32, scale: f32, diag: f32) -> Option<Pixmap> {
    let (fw, fh) = (w as f32, h as f32);
    let mut r = Rng::new(seed, 5);
    let cx = r.range(-0.1, 1.1) * fw;
    let cy = r.range(-0.1, 1.1) * fh;
    let spacing = r.range(9.0, 14.0) * scale.max(1.0);
    let ns = seed.wrapping_mul(17);
    let ground = pal.ground;
    let glow = pal.lights[0];
    let far = *pal.lights.last().unwrap_or(&glow);
    let lw = 0.9 * scale.max(1.0);
    let base = field(w, h, 160, &|x, y| {
        let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() / diag;
        let g = (-d * d * 5.0).exp();
        mix_lab(ground, glow, g * 0.55)
    });
    let warp = scalar(w, h, 260, &|x, y| {
        let dist = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
        let u = x / diag * 2.6;
        let v = y / diag * 2.6;
        fbm(u, v, ns, 3) * spacing * 2.2 * smooth(0.0, spacing * 8.0, dist)
    });
    write(w, h, seed, 0.018, scale, &|x, y| {
        let dx = x - cx;
        let dy = y - cy;
        let dist = (dx * dx + dy * dy).sqrt();
        let rr = dist + warp.sample(x, y, fw, fh);
        let ph = rr / spacing;
        let fr = ph - ph.floor();
        let dpx = (fr.min(1.0 - fr)) * spacing;
        let line = 1.0 - smooth(lw * 0.5, lw * 0.5 + 1.0, dpx);
        let t = (dist / diag).min(1.0);
        let col = mix_lab(glow, far, t.sqrt());
        let strength = (0.9 - t * 0.75).max(0.1) * (0.6 + 0.4 * (ph * 0.45).sin().abs());
        base.sample(x, y, fw, fh).lerp(col, line * strength)
    })
}

fn grid(pal: &Pal, seed: u32, w: u32, h: u32, scale: f32, diag: f32) -> Option<Pixmap> {
    let (fw, fh) = (w as f32, h as f32);
    let mut r = Rng::new(seed, 6);
    let s = scale.max(1.0);
    let dots = seed % 2 == 0;
    let cell = if dots { [16.0, 20.0, 24.0][(seed as usize / 2) % 3] } else { [28.0, 36.0, 44.0][(seed as usize / 2) % 3] } * s;
    let gx = r.range(0.25, 0.75) * fw;
    let gy = r.range(-0.1, 0.35) * fh;
    let ground = pal.ground;
    let glow = pal.lights[0];
    let accent = *pal.lights.get(1).unwrap_or(&glow);
    let ink = if pal.dark { V3(1.0, 1.0, 1.0) } else { V3(0.0, 0.0, 0.0) };
    let line_c = mix_lab(mix_lab(ground, glow, 0.3), ink, if dots { if pal.dark { 0.45 } else { 0.3 } } else if pal.dark { 0.16 } else { 0.13 });
    let mut lit = Vec::new();
    for _ in 0..3 {
        let ci = ((gx + r.range(-0.3, 0.3) * fw) / cell).floor() as i32;
        let cj = ((gy.max(0.0) + r.range(0.0, 0.35) * fh) / cell).floor() as i32;
        lit.push((ci, cj));
    }
    let base = field(w, h, 160, &|x, y| {
        let d = ((x - gx).powi(2) + ((y - gy) * 1.4).powi(2)).sqrt() / diag;
        let c = mix_lab(ground, glow, (-d * d * 6.0).exp() * if pal.dark { 0.7 } else { 0.5 });
        let d2 = ((x - (fw - gx * 0.5)).powi(2) + (y - fh * 1.05).powi(2)).sqrt() / diag;
        mix_lab(c, accent, (-d2 * d2 * 8.0).exp() * 0.35)
    });
    let reach = if dots { 0.8 } else { 0.6 };
    let mask = scalar(w, h, 128, &|x, y| {
        let d = ((x - gx).powi(2) + ((y - gy) * 1.2).powi(2)).sqrt() / diag;
        let m = 1.0 - smooth(0.0, reach, d);
        m * m * (3.0 - 2.0 * m)
    });
    write(w, h, seed, 0.012, scale, &|x, y| {
        let mut c = base.sample(x, y, fw, fh);
        let fade = mask.sample(x, y, fw, fh);
        let ci = (x / cell).floor() as i32;
        let cj = (y / cell).floor() as i32;
        if !dots && lit.iter().any(|&(a, b)| a == ci && b == cj) {
            c = c.lerp(mix_lab(c, glow, 0.5), 0.3 * fade);
        }
        let fx = x - (ci as f32) * cell;
        let fy = y - (cj as f32) * cell;
        let k = if dots {
            let ddx = fx.min(cell - fx);
            let ddy = fy.min(cell - fy);
            let dd = (ddx * ddx + ddy * ddy).sqrt();
            (1.0 - smooth(0.9 * s, 0.9 * s + 1.0, dd)) * 1.4
        } else {
            let l = fx.min(cell - fx).min(fy).min(cell - fy);
            1.0 - smooth(0.4 * s, 0.4 * s + 1.0, l)
        };
        c.lerp(line_c, (k * fade).min(1.0))
    })
}

fn noise(pal: &Pal, seed: u32, w: u32, h: u32, scale: f32) -> Option<Pixmap> {
    let (fw, fh) = (w as f32, h as f32);
    let m = fw.max(fh);
    let ns = seed.wrapping_mul(23);
    let mut stops: Vec<V3> = vec![oklab(mix_lab(pal.ground, pal.lights[0], 0.4))];
    for l in &pal.lights {
        stops.push(oklab(*l));
    }
    let stops2 = stops.clone();
    let mut r = Rng::new(seed, 7);
    let zoom = r.range(0.7, 1.1);
    let ox = r.range(0.0, 50.0);
    let oy = r.range(0.0, 50.0);
    let f = field(w, h, 360, &|x, y| {
        let u = x / m * zoom + ox;
        let v = y / m * zoom + oy;
        let qx = fbm(u, v, ns, 3);
        let qy = fbm(u + 5.2, v + 1.3, ns, 3);
        let rx = fbm(u + 2.4 * qx + 1.7, v + 2.4 * qy + 9.2, ns ^ 5, 3);
        let ry = fbm(u + 2.4 * qx + 8.3, v + 2.4 * qy + 2.8, ns ^ 5, 3);
        let t = (fbm(u + 2.6 * rx, v + 2.6 * ry, ns ^ 11, 3) * 1.1 + 0.5).clamp(0.0, 1.0);
        let t = smooth(0.08, 0.92, t);
        let seg = t * (stops2.len() - 1) as f32;
        let i = (seg.floor() as usize).min(stops2.len() - 2);
        let mut c = stops2[i].lerp(stops2[i + 1], smooth(0.0, 1.0, seg - i as f32));
        let sheen = (qx * qx + qy * qy).sqrt();
        c.0 = (c.0 + sheen * 0.08).min(1.0);
        from_oklab(c)
    });
    write(w, h, seed, 0.02, scale, &|x, y| f.sample(x, y, fw, fh))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sources() {
        let a = parse("art:aura/7").unwrap();
        assert_eq!(a.kind, Kind::Aura);
        assert_eq!(a.seed, 7);
        let b = parse("art:grid/3?colors=0B0B0C,5B5BD6").unwrap();
        assert_eq!(b.colors.len(), 2);
        assert!(parse("art:nope/1").is_err());
        assert!(parse("art:aura/x").is_err());
        assert_eq!(parse("art:waves").unwrap().seed, 1);
    }

    #[test]
    fn colors_go_into_the_source() {
        let s = with_colors("art:aura/2", &[Color::rgba8(0x5B, 0x5B, 0xD6, 255), Color::WHITE]);
        assert_eq!(s, "art:aura/2?colors=5B5BD6,FFFFFF");
        assert_eq!(parse(&s).unwrap().colors.len(), 2);
    }

    #[test]
    fn every_kind_renders_deterministically_at_any_size() {
        for k in KINDS {
            for (w, h) in [(1, 1), (7, 300), (320, 180)] {
                let src = format!("art:{}/5", k);
                let a = render_src(&src, w, h, 1.0).unwrap();
                let b = render_src(&src, w, h, 1.0).unwrap();
                assert_eq!(a.data(), b.data(), "{} {}x{}", k, w, h);
            }
            let p1 = render_src(&format!("art:{}/1", k), 64, 64, 1.0).unwrap();
            let p2 = render_src(&format!("art:{}/2", k), 64, 64, 1.0).unwrap();
            assert_ne!(p1.data(), p2.data(), "{} seeds differ", k);
        }
    }

    #[test]
    fn fast_enough_for_a_phone_screen_at_2x() {
        for k in KINDS {
            let t = std::time::Instant::now();
            render_src(&format!("art:{}/4", k), 786, 1704, 2.0).unwrap();
            let ms = t.elapsed().as_millis();
            println!("art {} 786x1704: {} ms", k, ms);
            let limit = if cfg!(debug_assertions) { 15_000 } else { 1_500 };
            assert!(ms < limit, "{} took {} ms", k, ms);
        }
    }
}

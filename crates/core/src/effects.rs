use crate::value::Color;
use tiny_skia::{FillRule, IntRect, Mask, Path, Pixmap, PixmapPaint, Transform};

pub enum BlurPlan {
    None,
    Kernel(Vec<f32>),
    Boxes(Vec<(usize, usize)>),
}

pub fn blur_plan(sigma: f32) -> BlurPlan {
    if !(sigma > 0.05) {
        return BlurPlan::None;
    }
    if sigma < 2.0 {
        let r = (sigma * 3.0).ceil() as usize;
        let mut k: Vec<f32> = (0..=2 * r).map(|i| {
            let x = i as f32 - r as f32;
            (-x * x / (2.0 * sigma * sigma)).exp()
        }).collect();
        let sum: f32 = k.iter().sum();
        for v in k.iter_mut() {
            *v /= sum;
        }
        return BlurPlan::Kernel(k);
    }
    let d = (sigma * 3.0 * (2.0 * std::f32::consts::PI).sqrt() / 4.0 + 0.5).floor() as usize;
    if d % 2 == 1 {
        let r = (d - 1) / 2;
        BlurPlan::Boxes(vec![(r, r); 3])
    } else {
        let h = d / 2;
        BlurPlan::Boxes(vec![(h, h - 1), (h - 1, h), (h, h)])
    }
}

pub fn plan_variance(p: &BlurPlan) -> f32 {
    match p {
        BlurPlan::None => 0.0,
        BlurPlan::Kernel(k) => {
            let r = (k.len() / 2) as f32;
            k.iter().enumerate().map(|(i, v)| v * (i as f32 - r).powi(2)).sum()
        }
        BlurPlan::Boxes(b) => b.iter().map(|&(l, r)| {
            let n = (l + r + 1) as f32;
            (n * n - 1.0) / 12.0
        }).sum(),
    }
}

fn pass_box(src: &[f32], dst: &mut [f32], w: usize, h: usize, lo: usize, hi: usize, horiz: bool, clamp: bool) {
    let (outer, inner) = if horiz { (h, w) } else { (w, h) };
    let div = (lo + hi + 1) as f32;
    for o in 0..outer {
        let idx = |i: usize| if horiz { o * w + i } else { i * w + o };
        let at = |i: isize| -> f32 {
            if i < 0 {
                if clamp { src[idx(0)] } else { 0.0 }
            } else if i as usize >= inner {
                if clamp { src[idx(inner - 1)] } else { 0.0 }
            } else {
                src[idx(i as usize)]
            }
        };
        let mut acc = 0.0f64;
        for i in -(hi as isize)..=(lo as isize) {
            acc += at(i) as f64;
        }
        for i in 0..inner {
            dst[idx(i)] = (acc as f32) / div;
            acc += at(i as isize + lo as isize + 1) as f64 - at(i as isize - hi as isize) as f64;
        }
    }
}

fn pass_kernel(src: &[f32], dst: &mut [f32], w: usize, h: usize, k: &[f32], horiz: bool, clamp: bool) {
    let (outer, inner) = if horiz { (h, w) } else { (w, h) };
    let r = (k.len() / 2) as isize;
    for o in 0..outer {
        let idx = |i: usize| if horiz { o * w + i } else { i * w + o };
        for i in 0..inner {
            let mut acc = 0.0f32;
            for (j, kv) in k.iter().enumerate() {
                let t = i as isize + j as isize - r;
                let v = if t < 0 {
                    if clamp { src[idx(0)] } else { 0.0 }
                } else if t as usize >= inner {
                    if clamp { src[idx(inner - 1)] } else { 0.0 }
                } else {
                    src[idx(t as usize)]
                };
                acc += v * kv;
            }
            dst[idx(i)] = acc;
        }
    }
}

pub fn blur_alpha(data: &mut [f32], w: usize, h: usize, sigma: f32, clamp: bool) {
    if w == 0 || h == 0 {
        return;
    }
    let plan = blur_plan(sigma);
    let mut tmp = vec![0.0f32; data.len()];
    match &plan {
        BlurPlan::None => {}
        BlurPlan::Kernel(k) => {
            pass_kernel(data, &mut tmp, w, h, k, true, clamp);
            pass_kernel(&tmp, data, w, h, k, false, clamp);
        }
        BlurPlan::Boxes(b) => {
            for &(lo, hi) in b {
                pass_box(data, &mut tmp, w, h, lo, hi, true, clamp);
                data.copy_from_slice(&tmp);
            }
            for &(lo, hi) in b {
                pass_box(data, &mut tmp, w, h, lo, hi, false, clamp);
                data.copy_from_slice(&tmp);
            }
        }
    }
}

pub fn blur_rgba(pm: &mut Pixmap, sigma: f32) {
    if matches!(blur_plan(sigma), BlurPlan::None) {
        return;
    }
    let w = pm.width() as usize;
    let h = pm.height() as usize;
    let mut chans: Vec<Vec<f32>> = (0..4).map(|c| pm.data().chunks_exact(4).map(|p| p[c] as f32).collect()).collect();
    for ch in chans.iter_mut() {
        blur_alpha(ch, w, h, sigma, false);
    }
    for (i, px) in pm.data_mut().chunks_exact_mut(4).enumerate() {
        let a = chans[3][i].round().clamp(0.0, 255.0);
        px[3] = a as u8;
        for c in 0..3 {
            px[c] = chans[c][i].round().clamp(0.0, a) as u8;
        }
    }
}

pub fn device_bounds(path: &Path, ts: Transform) -> Option<(f32, f32, f32, f32)> {
    let p = path.clone().transform(ts)?;
    let b = p.bounds();
    Some((b.left(), b.top(), b.right(), b.bottom()))
}

pub struct Region {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

pub fn region(b: (f32, f32, f32, f32), margin: f32, pw: u32, ph: u32) -> Option<Region> {
    let x0 = (b.0 - margin).max(-margin).floor();
    let y0 = (b.1 - margin).max(-margin).floor();
    let x1 = (b.2 + margin).min(pw as f32 + margin).ceil();
    let y1 = (b.3 + margin).min(ph as f32 + margin).ceil();
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let w = (x1 - x0) as u32;
    let h = (y1 - y0) as u32;
    if w == 0 || h == 0 || (w as u64) * (h as u64) > 80_000_000 {
        return None;
    }
    Some(Region { x: x0 as i32, y: y0 as i32, w, h })
}

fn coverage(path: &Path, ts: Transform, rg: &Region, rule: FillRule) -> Option<Mask> {
    let mut m = Mask::new(rg.w, rg.h)?;
    let t = Transform::from_translate(-rg.x as f32, -rg.y as f32).pre_concat(ts);
    m.fill_path(path, rule, true, t);
    Some(m)
}

fn paint_alpha(pm: &mut Pixmap, rg: &Region, alpha: &[f32], color: Color, clip: Option<&Mask>) {
    let Some(mut layer) = Pixmap::new(rg.w, rg.h) else { return };
    let c = color.skia().premultiply();
    let (r, g, b, a) = (c.red(), c.green(), c.blue(), c.alpha());
    {
        let data = layer.data_mut();
        for (i, v) in alpha.iter().enumerate() {
            let k = v.clamp(0.0, 1.0);
            if k <= 0.0 {
                continue;
            }
            let p = i * 4;
            data[p] = (r * k * 255.0 + 0.5) as u8;
            data[p + 1] = (g * k * 255.0 + 0.5) as u8;
            data[p + 2] = (b * k * 255.0 + 0.5) as u8;
            data[p + 3] = (a * k * 255.0 + 0.5) as u8;
        }
    }
    pm.draw_pixmap(rg.x, rg.y, layer.as_ref(), &PixmapPaint::default(), Transform::identity(), clip);
}

#[allow(clippy::too_many_arguments)]
pub fn drop_shadow(pm: &mut Pixmap, shape: &Path, ts: Transform, sigma: f32, color: Color, clip: Option<&Mask>, cutout: Option<&Path>, cut_ts: Transform) {
    let margin = (sigma * 3.0).ceil() + 2.0;
    let Some(b) = device_bounds(shape, ts) else { return };
    let (pw, ph) = (pm.width(), pm.height());
    let Some(rg) = region(b, margin, pw, ph) else { return };
    let Some(m) = coverage(shape, ts, &rg, FillRule::Winding) else { return };
    let mut alpha: Vec<f32> = m.data().iter().map(|v| *v as f32 / 255.0).collect();
    blur_alpha(&mut alpha, rg.w as usize, rg.h as usize, sigma, false);
    if let Some(cut) = cutout {
        if let Some(cm) = coverage(cut, cut_ts, &rg, FillRule::Winding) {
            for (a, c) in alpha.iter_mut().zip(cm.data().iter()) {
                *a *= 1.0 - *c as f32 / 255.0;
            }
        }
    }
    paint_alpha(pm, &rg, &alpha, color, clip);
}

#[allow(clippy::too_many_arguments)]
pub fn inner_shadow(pm: &mut Pixmap, boxp: &Path, hole: Option<&Path>, ts: Transform, sigma: f32, color: Color, clip: Option<&Mask>) {
    let margin = (sigma * 3.0).ceil() + 2.0;
    let Some(b) = device_bounds(boxp, ts) else { return };
    let (pw, ph) = (pm.width(), pm.height());
    let Some(rg) = region(b, margin, pw, ph) else { return };
    let mut alpha = vec![1.0f32; (rg.w * rg.h) as usize];
    if let Some(hp) = hole {
        if let Some(hm) = coverage(hp, ts, &rg, FillRule::Winding) {
            for (a, c) in alpha.iter_mut().zip(hm.data().iter()) {
                *a = 1.0 - *c as f32 / 255.0;
            }
        }
    }
    blur_alpha(&mut alpha, rg.w as usize, rg.h as usize, sigma, true);
    let Some(bm) = coverage(boxp, ts, &rg, FillRule::Winding) else { return };
    for (a, c) in alpha.iter_mut().zip(bm.data().iter()) {
        *a *= *c as f32 / 255.0;
    }
    paint_alpha(pm, &rg, &alpha, color, clip);
}

pub fn backdrop_blur(pm: &mut Pixmap, shape: &Path, ts: Transform, sigma: f32, clip: Option<&Mask>) {
    let Some(b) = device_bounds(shape, ts) else { return };
    let (pw, ph) = (pm.width() as i32, pm.height() as i32);
    let x0 = (b.0.floor() as i32).max(0);
    let y0 = (b.1.floor() as i32).max(0);
    let x1 = (b.2.ceil() as i32).min(pw);
    let y1 = (b.3.ceil() as i32).min(ph);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    let m = ((sigma * 3.0).ceil() as usize).max(1);
    let (bw, bh) = (w + 2 * m, h + 2 * m);
    let Some(mut buf) = Pixmap::new(bw as u32, bh as u32) else { return };
    let mirror = |i: isize, n: usize| -> usize {
        let n = n as isize;
        let mut v = i;
        if n == 1 {
            return 0;
        }
        let period = 2 * (n - 1);
        v = v.rem_euclid(period);
        if v >= n {
            v = period - v;
        }
        v as usize
    };
    {
        let src = pm.data();
        let stride = pm.width() as usize * 4;
        let dst = buf.data_mut();
        for yy in 0..bh {
            let sy = y0 as usize + mirror(yy as isize - m as isize, h);
            for xx in 0..bw {
                let sx = x0 as usize + mirror(xx as isize - m as isize, w);
                let s = sy * stride + sx * 4;
                let d = (yy * bw + xx) * 4;
                dst[d..d + 4].copy_from_slice(&src[s..s + 4]);
            }
        }
    }
    blur_rgba(&mut buf, sigma);
    let Some(mut crop) = Pixmap::new(w as u32, h as u32) else { return };
    {
        let src = buf.data();
        let dst = crop.data_mut();
        for yy in 0..h {
            let s = ((yy + m) * bw + m) * 4;
            let d = yy * w * 4;
            dst[d..d + w * 4].copy_from_slice(&src[s..s + w * 4]);
        }
    }
    let rg = Region { x: x0, y: y0, w: w as u32, h: h as u32 };
    let Some(mut mask) = coverage(shape, ts, &rg, FillRule::Winding) else { return };
    if let Some(c) = clip {
        let cd = c.data();
        let cw = c.width() as usize;
        let md = mask.data_mut();
        for yy in 0..h {
            for xx in 0..w {
                let gi = (yy + y0 as usize) * cw + xx + x0 as usize;
                let v = cd.get(gi).copied().unwrap_or(0) as u32;
                let i = yy * w + xx;
                md[i] = ((md[i] as u32 * v + 127) / 255) as u8;
            }
        }
    }
    let Some(full) = full_mask(pm.width(), pm.height(), &mask, x0, y0) else { return };
    pm.draw_pixmap(x0, y0, crop.as_ref(), &PixmapPaint::default(), Transform::identity(), Some(&full));
}

fn full_mask(pw: u32, ph: u32, m: &Mask, x0: i32, y0: i32) -> Option<Mask> {
    let mut full = Mask::new(pw, ph)?;
    let (w, h) = (m.width() as usize, m.height() as usize);
    let fw = pw as usize;
    let src = m.data();
    let dst = full.data_mut();
    for yy in 0..h {
        let gy = yy as i32 + y0;
        if gy < 0 || gy >= ph as i32 {
            continue;
        }
        for xx in 0..w {
            let gx = xx as i32 + x0;
            if gx < 0 || gx >= pw as i32 {
                continue;
            }
            dst[gy as usize * fw + gx as usize] = src[yy * w + xx];
        }
    }
    Some(full)
}

pub fn layer_bounds(pw: u32, ph: u32, b: (f32, f32, f32, f32), margin: f32) -> Option<IntRect> {
    let x0 = ((b.0 - margin).floor() as i32).max(0);
    let y0 = ((b.1 - margin).floor() as i32).max(0);
    let x1 = ((b.2 + margin).ceil() as i32).min(pw as i32);
    let y1 = ((b.3 + margin).ceil() as i32).min(ph as i32);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    IntRect::from_xywh(x0, y0, (x1 - x0) as u32, (y1 - y0) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_plan_matches_gaussian_variance() {
        for sigma in [0.8f32, 1.5, 2.0, 4.0, 8.0, 16.0] {
            let v = plan_variance(&blur_plan(sigma));
            assert!((v.sqrt() - sigma).abs() / sigma < 0.12, "{} {}", sigma, v.sqrt());
        }
    }

    #[test]
    fn alpha_blur_preserves_mass() {
        let (w, h) = (64usize, 64usize);
        let mut a = vec![0.0f32; w * h];
        for y in 24..40 {
            for x in 24..40 {
                a[y * w + x] = 1.0;
            }
        }
        blur_alpha(&mut a, w, h, 4.0, false);
        let sum: f32 = a.iter().sum();
        assert!((sum - 256.0).abs() < 1.0, "{}", sum);
        assert!(a[32 * w + 32] < 1.0 && a[32 * w + 32] > 0.8);
    }
}

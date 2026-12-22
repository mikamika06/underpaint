use tiny_skia::Pixmap;

pub type Loader<'a> = dyn Fn(&str) -> Result<Vec<u8>, String> + 'a;

pub struct ImageData {
    pub w: u32,
    pub h: u32,
    pub pixmap: Pixmap,
    pub png: Option<Vec<u8>>,
}

fn b64_val(c: u8) -> Option<u32> {
    match c {
        b'A'..=b'Z' => Some((c - b'A') as u32),
        b'a'..=b'z' => Some((c - b'a' + 26) as u32),
        b'0'..=b'9' => Some((c - b'0' + 52) as u32),
        b'+' | b'-' => Some(62),
        b'/' | b'_' => Some(63),
        _ => None,
    }
}

pub fn b64_decode(s: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0;
    for &c in s.as_bytes() {
        if c == b'=' || c.is_ascii_whitespace() {
            continue;
        }
        let v = b64_val(c).ok_or("bad base64")?;
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1 << bits) - 1;
        }
    }
    Ok(out)
}

pub fn b64_encode(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for ch in data.chunks(3) {
        let b = [ch[0], *ch.get(1).unwrap_or(&0), *ch.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if ch.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if ch.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

fn premul_rgba(rgba: &mut [u8]) {
    for px in rgba.chunks_exact_mut(4) {
        let a = px[3] as u16;
        if a < 255 {
            px[0] = ((px[0] as u16 * a + 127) / 255) as u8;
            px[1] = ((px[1] as u16 * a + 127) / 255) as u8;
            px[2] = ((px[2] as u16 * a + 127) / 255) as u8;
        }
    }
}

pub fn decode(bytes: &[u8]) -> Result<ImageData, String> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
        dec.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = dec.read_info().map_err(|e| format!("PNG: {}", e))?;
        let size = reader.output_buffer_size().ok_or("PNG too large")?;
        let mut buf = vec![0u8; size];
        let info = reader.next_frame(&mut buf).map_err(|e| format!("PNG: {}", e))?;
        let (w, h) = (info.width, info.height);
        let data = &buf[..info.buffer_size()];
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        match info.color_type {
            png::ColorType::Rgba => rgba.extend_from_slice(data),
            png::ColorType::Rgb => {
                for p in data.chunks_exact(3) {
                    rgba.extend_from_slice(&[p[0], p[1], p[2], 255]);
                }
            }
            png::ColorType::GrayscaleAlpha => {
                for p in data.chunks_exact(2) {
                    rgba.extend_from_slice(&[p[0], p[0], p[0], p[1]]);
                }
            }
            png::ColorType::Grayscale => {
                for &p in data {
                    rgba.extend_from_slice(&[p, p, p, 255]);
                }
            }
            png::ColorType::Indexed => return Err("indexed PNG not expanded".into()),
        }
        premul_rgba(&mut rgba);
        let size = tiny_skia::IntSize::from_wh(w, h).ok_or("empty PNG")?;
        let pixmap = Pixmap::from_vec(rgba, size).ok_or("bad PNG size")?;
        return Ok(ImageData { w, h, pixmap, png: Some(bytes.to_vec()) });
    }
    if bytes.starts_with(&[0xFF, 0xD8]) {
        use zune_core::bytestream::ZCursor;
        use zune_core::colorspace::ColorSpace;
        use zune_core::options::DecoderOptions;
        let opts = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
        let mut dec = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(bytes), opts);
        let pixels = dec.decode().map_err(|e| format!("JPEG: {:?}", e))?;
        let info = dec.info().ok_or("JPEG: no header")?;
        let (w, h) = (info.width as u32, info.height as u32);
        let mut rgba = pixels;
        if rgba.len() != (w * h * 4) as usize {
            return Err("JPEG: unexpected pixel layout".into());
        }
        premul_rgba(&mut rgba);
        let size = tiny_skia::IntSize::from_wh(w, h).ok_or("empty JPEG")?;
        let pixmap = Pixmap::from_vec(rgba, size).ok_or("bad JPEG size")?;
        let png = pixmap.encode_png().ok();
        return Ok(ImageData { w, h, pixmap, png });
    }
    Err("only PNG and JPEG images are supported".into())
}

pub fn load_image(loader: &Loader, src: &str) -> Result<ImageData, String> {
    if let Some(rest) = src.strip_prefix("data:") {
        let comma = rest.find(',').ok_or("bad data URI")?;
        let bytes = b64_decode(&rest[comma + 1..])?;
        return decode(&bytes);
    }
    if src.starts_with("art:") {
        let pixmap = crate::art::render_src(src, 256, 256, 1.0)?;
        return Ok(ImageData { w: pixmap.width(), h: pixmap.height(), png: None, pixmap });
    }
    if let Some(name) = src.strip_prefix("lib:") {
        let bytes = crate::library::bytes(name).ok_or_else(|| format!("no library image `{}`; {}", name, crate::library::hint(name)))?;
        return decode(bytes);
    }
    let bytes = loader(src)?;
    decode(&bytes)
}

pub fn encode_png(pm: &Pixmap) -> Vec<u8> {
    let mut rgba = Vec::with_capacity(pm.data().len());
    for p in pm.pixels() {
        let c = p.demultiply();
        rgba.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, pm.width(), pm.height());
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let Ok(mut w) = enc.write_header() else { return Vec::new() };
        if w.write_image_data(&rgba).is_err() {
            return Vec::new();
        }
    }
    out
}

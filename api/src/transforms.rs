use crate::processing::Transform;
use image::{imageops::FilterType, DynamicImage, GenericImageView, Rgba, RgbaImage};

pub fn crop(value: &str) -> Option<[u32; 4]> {
    let v: Vec<u32> = value
        .split(',')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    if v.len() != 4 || v[2] == 0 || v[3] == 0 || v.iter().any(|v| *v > 16384) {
        return None;
    }
    Some([v[0], v[1], v[2], v[3]])
}
pub fn color(value: &str) -> Option<Rgba<u8>> {
    let s = value.strip_prefix('#').unwrap_or(value);
    if ![6, 8].contains(&s.len()) || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let mut c = [255; 4];
    for (i, p) in s.as_bytes().chunks(2).enumerate() {
        c[i] = u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok()?;
    }
    Some(Rgba(c))
}
pub fn check(w: u32, h: u32, max: u64) -> Result<(), String> {
    if w == 0 || h == 0 || w > 8192 || h > 8192 || w as u64 * h as u64 > max {
        Err("Transformed image exceeds the output pixel limit.".into())
    } else {
        Ok(())
    }
}
pub fn apply(mut img: DynamicImage, t: &Transform, max: u64) -> Result<DynamicImage, String> {
    if let Some(c) = t.crop.as_deref() {
        let [x, y, w, h] = crop(c).ok_or("Invalid crop rectangle")?;
        if x + w > img.width() || y + h > img.height() {
            return Err("Crop extends outside the source image.".into());
        }
        img = img.crop_imm(x, y, w, h);
    }
    let (w, h) = img.dimensions();
    if t.w.is_some() || t.h.is_some() || t.scale.is_some() {
        let scale = t.scale.unwrap_or(100) as f64 / 100.0;
        let ow = t.w.unwrap_or_else(|| {
            t.h.map(|oh| ((w as f64 * oh as f64 / h as f64).round() as u32).max(1))
                .unwrap_or((w as f64 * scale).round() as u32)
        });
        let oh =
            t.h.unwrap_or_else(|| ((h as f64 * ow as f64 / w as f64).round() as u32).max(1));
        check(ow, oh, max)?;
        img = match t.fit.as_deref().unwrap_or("contain") {
            "cover" => img.resize_to_fill(ow, oh, FilterType::Lanczos3),
            "fill" => img.resize_exact(ow, oh, FilterType::Lanczos3),
            "pad" => {
                let inner = img.resize(ow, oh, FilterType::Lanczos3).to_rgba8();
                let mut out = RgbaImage::from_pixel(
                    ow,
                    oh,
                    t.background
                        .as_deref()
                        .and_then(color)
                        .unwrap_or(Rgba([0, 0, 0, 0])),
                );
                image::imageops::overlay(
                    &mut out,
                    &inner,
                    ((ow - inner.width()) / 2) as i64,
                    ((oh - inner.height()) / 2) as i64,
                );
                DynamicImage::ImageRgba8(out)
            }
            _ => img.resize(ow, oh, FilterType::Lanczos3),
        };
    }
    img = match t.rotate.unwrap_or(0) {
        90 => img.rotate90(),
        180 => img.rotate180(),
        270 => img.rotate270(),
        _ => img,
    };
    img = match t.flip.as_deref() {
        Some("horizontal") => img.fliph(),
        Some("vertical") => img.flipv(),
        Some("both") => img.fliph().flipv(),
        _ => img,
    };
    img = crate::processing::apply_filter(img, t.filter.as_deref().unwrap_or("original"));
    if let Some(v) = t.brightness {
        img = img.brighten(v);
    }
    if let Some(v) = t.contrast {
        img = img.adjust_contrast(v);
    }
    if t.saturation.is_some()
        || t.exposure.is_some()
        || t.temperature.is_some()
        || t.vignette.is_some()
    {
        let mut out = img.to_rgba8();
        let (w, h) = out.dimensions();
        let saturation = 1.0 + t.saturation.unwrap_or(0.0) / 100.0;
        let exposure = 2f32.powf(t.exposure.unwrap_or(0.0));
        let temperature = t.temperature.unwrap_or(0.0) * 0.25;
        for (x, y, p) in out.enumerate_pixels_mut() {
            let [r, g, b, a] = p.0;
            let (r, g, b) = (r as f32, g as f32, b as f32);
            let l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            let distance = ((2.0 * x as f32 / w as f32 - 1.0).powi(2)
                + (2.0 * y as f32 / h as f32 - 1.0).powi(2))
                / 2.0;
            let gain = exposure * (1.0 - distance * t.vignette.unwrap_or(0.0) / 100.0);
            p.0 = [
                ((l + (r - l) * saturation + temperature) * gain).clamp(0.0, 255.0) as u8,
                ((l + (g - l) * saturation) * gain).clamp(0.0, 255.0) as u8,
                ((l + (b - l) * saturation - temperature) * gain).clamp(0.0, 255.0) as u8,
                a,
            ];
        }
        img = DynamicImage::ImageRgba8(out);
    }
    if let Some(v) = t.blur.filter(|v| *v > 0.0) {
        img = img.blur(v);
    }
    if let Some(v) = t.sharpen.filter(|v| *v > 0.0) {
        img = img.unsharpen(v, 1);
    }
    if let Some(v) = t.pixelate.filter(|v| *v > 1) {
        let (w, h) = img.dimensions();
        img = img
            .resize_exact((w / v).max(1), (h / v).max(1), FilterType::Triangle)
            .resize_exact(w, h, FilterType::Nearest);
    }
    let mut out = img.to_rgba8();
    let (w, h) = out.dimensions();
    if let Some(text) = &t.watermark {
        use font8x8::UnicodeFonts;
        let size = (w / 400).clamp(1, 8);
        let chars = text
            .chars()
            .take((w.saturating_sub(16) / 8 / size) as usize)
            .collect::<Vec<_>>();
        let x = w.saturating_sub(chars.len() as u32 * 8 * size + 8);
        let y = h.saturating_sub(8 * size + 8);
        let ink = t
            .watermark_color
            .as_deref()
            .and_then(color)
            .unwrap_or(Rgba([255, 255, 255, 170]));
        let mut layer = RgbaImage::new(w, h);
        for (i, c) in chars.into_iter().enumerate() {
            if let Some(glyph) = font8x8::BASIC_FONTS.get(c) {
                for (gy, row) in glyph.into_iter().enumerate() {
                    for gx in 0..8 {
                        if row & (1 << gx) != 0 {
                            for dy in 0..size {
                                for dx in 0..size {
                                    let px = x + i as u32 * 8 * size + gx * size + dx;
                                    let py = y + gy as u32 * size + dy;
                                    if px < w && py < h {
                                        layer.put_pixel(px, py, ink);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        image::imageops::overlay(&mut out, &layer, 0, 0);
    }
    if let Some(radius) = t.round.filter(|v| *v > 0) {
        let r = radius.min(w / 2).min(h / 2) as f32;
        for (x, y, p) in out.enumerate_pixels_mut() {
            let dx = (r - (x as f32 + 0.5).min(w as f32 - x as f32 - 0.5)).max(0.0);
            let dy = (r - (y as f32 + 0.5).min(h as f32 - y as f32 - 0.5)).max(0.0);
            let alpha = (r + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
            p.0[3] = (p.0[3] as f32 * alpha) as u8;
        }
    }
    if let Some(p) = t.padding.filter(|v| *v > 0) {
        let ow = w + 2 * p;
        let oh = h + 2 * p;
        check(ow, oh, max)?;
        let mut padded = RgbaImage::from_pixel(
            ow,
            oh,
            t.background
                .as_deref()
                .and_then(color)
                .unwrap_or(Rgba([0, 0, 0, 0])),
        );
        image::imageops::overlay(&mut padded, &out, p as i64, p as i64);
        out = padded;
    }
    check(out.width(), out.height(), max)?;
    if t.background.is_some() || t.format.as_deref() == Some("jpg") {
        let ink = t
            .background
            .as_deref()
            .and_then(color)
            .unwrap_or(Rgba([255, 255, 255, 255]));
        let mut bg = RgbaImage::from_pixel(out.width(), out.height(), ink);
        image::imageops::overlay(&mut bg, &out, 0, 0);
        out = bg;
    }
    Ok(DynamicImage::ImageRgba8(out))
}

/// A bounded 3-3-2 palette with Floyd–Steinberg error diffusion and one transparent entry.
pub fn dither(img: &RgbaImage) -> gif::Frame<'static> {
    let (w, h) = img.dimensions();
    let mut palette = Vec::with_capacity(768);
    for i in 0..256 {
        palette.extend_from_slice(&[
            ((i >> 5) * 255 / 7) as u8,
            (((i >> 2) & 7) * 255 / 7) as u8,
            ((i & 3) * 255 / 3) as u8,
        ]);
    }
    palette[762..765].copy_from_slice(&[255, 255, 255]);
    let mut pixels = vec![0u8; (w * h) as usize];
    let mut current = vec![[0f32; 3]; w as usize + 2];
    let mut next = current.clone();
    for y in 0..h {
        for x in 0..w {
            let p = img.get_pixel(x, y).0;
            let index = (y * w + x) as usize;
            if p[3] < 128 {
                pixels[index] = 255;
                continue;
            }
            let mut rgb = [0f32; 3];
            for c in 0..3 {
                rgb[c] = (p[c] as f32 + current[x as usize + 1][c]).clamp(0.0, 255.0);
            }
            let r = (rgb[0] * 7.0 / 255.0).round() as usize;
            let g = (rgb[1] * 7.0 / 255.0).round() as usize;
            let b = (rgb[2] * 3.0 / 255.0).round() as usize;
            let i = ((r << 5) | (g << 2) | b).min(254);
            pixels[index] = i as u8;
            for c in 0..3 {
                let e = rgb[c] - palette[i * 3 + c] as f32;
                current[x as usize + 2][c] += e * 7.0 / 16.0;
                next[x as usize][c] += e * 3.0 / 16.0;
                next[x as usize + 1][c] += e * 5.0 / 16.0;
                next[x as usize + 2][c] += e / 16.0;
            }
        }
        std::mem::swap(&mut current, &mut next);
        next.fill([0.0; 3]);
    }
    gif::Frame {
        width: w as u16,
        height: h as u16,
        palette: Some(palette),
        buffer: std::borrow::Cow::Owned(pixels),
        transparent: Some(255),
        dispose: gif::DisposalMethod::Background,
        ..Default::default()
    }
}

use crate::{
    error::{Error, Result},
    state::{hash, App},
};
use image::{
    AnimationDecoder, DynamicImage, GenericImageView, ImageDecoder, ImageFormat, ImageReader,
};
use object_store::ObjectStoreExt;
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{BufReader, BufWriter, Cursor},
    path::Path,
    time::Duration,
};
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Transform {
    pub w: Option<u32>,
    pub h: Option<u32>,
    pub fit: Option<String>,
    pub format: Option<String>,
    pub quality: Option<u8>,
    pub filter: Option<String>,
    pub blur: Option<f32>,
    pub rotate: Option<u16>,
    pub flip: Option<String>,
    pub brightness: Option<i32>,
    pub contrast: Option<f32>,
    pub discord: Option<bool>,
    pub crop: Option<String>,
    pub scale: Option<u16>,
    pub padding: Option<u32>,
    pub background: Option<String>,
    pub sharpen: Option<f32>,
    pub saturation: Option<f32>,
    pub exposure: Option<f32>,
    pub temperature: Option<f32>,
    pub vignette: Option<f32>,
    pub pixelate: Option<u32>,
    pub round: Option<u32>,
    pub watermark: Option<String>,
    pub watermark_color: Option<String>,
    pub dither: Option<bool>,
    #[serde(skip_serializing)]
    pub share: Option<String>,
    #[serde(skip_serializing)]
    pub album: Option<String>,
    #[serde(skip_serializing)]
    pub version: Option<uuid::Uuid>,
    #[serde(skip_serializing)]
    pub download: Option<bool>,
}
impl Transform {
    pub fn validate(&self) -> Result<()> {
        if self
            .crop
            .as_deref()
            .is_some_and(|v| crate::transforms::crop(v).is_none())
            || self.scale.is_some_and(|v| !(1..=400).contains(&v))
            || self.padding.is_some_and(|v| v > 1024)
            || self
                .background
                .as_deref()
                .is_some_and(|v| crate::transforms::color(v).is_none())
            || self
                .watermark_color
                .as_deref()
                .is_some_and(|v| crate::transforms::color(v).is_none())
            || self.pixelate.is_some_and(|v| !(1..=128).contains(&v))
            || self.round.is_some_and(|v| v > 4096)
            || self
                .watermark
                .as_deref()
                .is_some_and(|v| v.len() > 80 || !v.bytes().all(|c| (32..=126).contains(&c)))
            || [
                (self.sharpen, 0.0, 10.0),
                (self.saturation, -100.0, 200.0),
                (self.exposure, -3.0, 3.0),
                (self.temperature, -100.0, 100.0),
                (self.vignette, 0.0, 100.0),
            ]
            .iter()
            .any(|(v, min, max)| v.is_some_and(|v| !v.is_finite() || v < *min || v > *max))
        {
            return Err(Error::bad(
                "Invalid crop, colour, watermark or effect value.",
            ));
        }
        if self.scale.is_some() && (self.w.is_some() || self.h.is_some()) {
            return Err(Error::bad(
                "Choose percentage scaling or explicit dimensions.",
            ));
        }
        if self.w.is_some_and(|v| v == 0 || v > 8192)
            || self.h.is_some_and(|v| v == 0 || v > 8192)
            || self.w.unwrap_or(1) as u64 * self.h.unwrap_or(1) as u64 > 16_000_000
        {
            return Err(Error::bad(
                "Output dimensions exceed the 16 megapixel / 8192px limit.",
            ));
        }
        if self.quality.is_some_and(|v| v == 0 || v > 100)
            || self
                .blur
                .is_some_and(|v| !v.is_finite() || !(0.0..=20.0).contains(&v))
            || self
                .contrast
                .is_some_and(|v| !v.is_finite() || !(-100.0..=100.0).contains(&v))
            || self.brightness.is_some_and(|v| !(-100..=100).contains(&v))
        {
            return Err(Error::bad("Invalid adjustment value."));
        }
        if self.rotate.is_some_and(|v| ![0, 90, 180, 270].contains(&v))
            || self
                .flip
                .as_deref()
                .is_some_and(|v| !["horizontal", "vertical", "both"].contains(&v))
            || self
                .fit
                .as_deref()
                .is_some_and(|v| !["contain", "cover", "fill", "pad"].contains(&v))
        {
            return Err(Error::bad("Invalid image geometry."));
        }
        if self
            .format
            .as_deref()
            .is_some_and(|v| !["png", "jpg", "webp", "gif"].contains(&v))
        {
            return Err(Error::bad(
                "Supported output formats: PNG, JPG, WebP and GIF.",
            ));
        }
        if self.filter.as_deref().is_some_and(|v| {
            ![
                "original",
                "dramatic",
                "noir",
                "sepia",
                "warm",
                "cool",
                "vivid",
                "fade",
                "cinematic",
                "vintage",
                "retro",
                "matte",
                "contrast",
                "glow",
            ]
            .contains(&v)
        }) {
            return Err(Error::bad("Unknown filter."));
        }
        Ok(())
    }
    pub fn normalize(&mut self) {
        if self.filter.as_deref() == Some("original") {
            self.filter = None;
        }
        if self.rotate == Some(0) {
            self.rotate = None;
        }
        if self.scale == Some(100) {
            self.scale = None;
        }
        if self.brightness == Some(0) {
            self.brightness = None;
        }
        for value in [
            &mut self.blur,
            &mut self.contrast,
            &mut self.sharpen,
            &mut self.saturation,
            &mut self.exposure,
            &mut self.temperature,
            &mut self.vignette,
        ] {
            if *value == Some(0.0) {
                *value = None;
            }
        }
        for value in [&mut self.padding, &mut self.round] {
            if *value == Some(0) {
                *value = None;
            }
        }
        if self.pixelate == Some(1) {
            self.pixelate = None;
        }
        if self.fit.as_deref() == Some("contain") {
            self.fit = None;
        }
        if self.dither == Some(false) {
            self.dither = None;
        }
        if self.discord == Some(false) {
            self.discord = None;
        }
        if self.watermark.as_deref() == Some("") {
            self.watermark = None;
        }
        if self.watermark.is_none() {
            self.watermark_color = None;
        }
        for value in [&mut self.background, &mut self.watermark_color] {
            if let Some(v) = value {
                *v = v.trim_start_matches('#').to_ascii_lowercase();
            }
        }
    }
    pub fn is_original(&self, ext: &str) -> bool {
        self.crop.is_none()
            && self.scale.is_none()
            && self.padding.is_none()
            && self.background.is_none()
            && self.sharpen.is_none()
            && self.saturation.is_none()
            && self.exposure.is_none()
            && self.temperature.is_none()
            && self.vignette.is_none()
            && self.pixelate.is_none()
            && self.round.is_none()
            && self.watermark.is_none()
            && !self.dither.unwrap_or(false)
            && self.fit.as_deref().is_none_or(|v| v != "pad")
            && self.w.is_none()
            && self.h.is_none()
            && self.filter.as_deref().is_none_or(|v| v == "original")
            && self.blur.is_none()
            && self.rotate.is_none()
            && self.flip.is_none()
            && self.quality.is_none()
            && self.brightness.is_none()
            && self.contrast.is_none()
            && !self.discord.unwrap_or(false)
            && self.format.as_deref().is_none_or(|f| f == ext)
    }
}
#[derive(Serialize, Deserialize)]
pub struct Meta {
    pub width: u32,
    pub height: u32,
    pub extension: String,
    pub frames: u32,
    pub size: u64,
    pub metadata: serde_json::Value,
    pub palette: Vec<i32>,
    pub perceptual_hash: Option<i64>,
}
pub fn mime(ext: &str) -> &'static str {
    match ext {
        "jpg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        _ => "image/png",
    }
}
fn format(ext: &str) -> ImageFormat {
    match ext {
        "jpg" => ImageFormat::Jpeg,
        "webp" => ImageFormat::WebP,
        "gif" => ImageFormat::Gif,
        _ => ImageFormat::Png,
    }
}
// This entry point is run in a killable subprocess. It never accepts URLs or invokes external decoders.
pub fn child(
    input: &Path,
    output: &Path,
    t: &Transform,
    ingest: bool,
) -> std::result::Result<Meta, String> {
    t.validate().map_err(|e| e.1)?;
    let limits: crate::config::Processing = std::env::var("LUMA_PROCESSING_LIMITS")
        .ok()
        .and_then(|v| serde_json::from_str(&v).ok())
        .unwrap_or_default();
    if !limits.valid() {
        return Err("Invalid processing limits.".into());
    }
    let data = std::fs::read(input).map_err(|e| e.to_string())?;
    let guessed = image::guess_format(&data).map_err(|_| "Unsupported image signature")?;
    if ![
        ImageFormat::Png,
        ImageFormat::Jpeg,
        ImageFormat::WebP,
        ImageFormat::Gif,
        ImageFormat::Bmp,
        ImageFormat::Tiff,
        ImageFormat::Ico,
    ]
    .contains(&guessed)
    {
        return Err("This format cannot be processed safely.".into());
    }
    let (w, h) = ImageReader::with_format(Cursor::new(&data), guessed)
        .into_dimensions()
        .map_err(|_| "Invalid image header")?;
    if w == 0 || h == 0 || w > 16384 || h > 16384 || w as u64 * h as u64 > limits.input_pixels {
        return Err("Image exceeds the 24 megapixel input limit.".into());
    }
    if guessed == ImageFormat::Gif
        && (t.format.as_deref() == Some("gif") || (ingest && t.format.is_none()))
    {
        return stream_gif(&data, output, t, ingest, w, h, &limits);
    }
    let mut animation: Option<Vec<image::Frame>> = None;
    if guessed == ImageFormat::Gif {
        let decoder = image::codecs::gif::GifDecoder::new(BufReader::new(Cursor::new(&data)))
            .map_err(|_| "Invalid GIF")?;
        animation = Some(collect_frames(decoder.into_frames(), w, h, &limits)?);
    }
    if guessed == ImageFormat::Png {
        let decoder = image::codecs::png::PngDecoder::new(BufReader::new(Cursor::new(&data)))
            .map_err(|_| "Invalid PNG")?;
        if decoder.is_apng().map_err(|_| "Invalid APNG header")? {
            animation = Some(collect_frames(
                decoder.apng().map_err(|_| "Invalid APNG")?.into_frames(),
                w,
                h,
                &limits,
            )?);
        }
    }
    if guessed == ImageFormat::WebP {
        let decoder = image::codecs::webp::WebPDecoder::new(BufReader::new(Cursor::new(&data)))
            .map_err(|_| "Invalid WebP")?;
        if decoder.has_animation() {
            animation = Some(collect_frames(decoder.into_frames(), w, h, &limits)?);
        }
    }
    let animated = animation.as_ref().is_some_and(|v| v.len() > 1);
    let ext = if ingest && t.format.is_none() {
        match guessed {
            ImageFormat::Jpeg => "jpg",
            ImageFormat::WebP if !animated => "webp",
            ImageFormat::WebP | ImageFormat::Gif => "gif",
            _ => "png",
        }
    } else {
        t.format.as_deref().unwrap_or("png")
    };
    if animated {
        if !["gif", "png"].contains(&ext) {
            return Err(
                "Animated output supports GIF or APNG (PNG). Choose one to preserve every frame."
                    .into(),
            );
        }
        let mut frames = Vec::new();
        let mut total = 0u64;
        for frame in animation.unwrap() {
            let delay = frame.delay();
            let mut img = DynamicImage::ImageRgba8(frame.into_buffer());
            if !ingest {
                img = crate::transforms::apply(img, t, limits.output_pixels)?;
            }
            total += img.width() as u64 * img.height() as u64;
            if total > limits.animation_pixels {
                return Err("Transformed animation exceeds the frame pixel budget.".into());
            }
            frames.push(image::Frame::from_parts(img.to_rgba8(), 0, 0, delay));
        }
        let first = frames.first().ok_or("Animation has no frames")?;
        let (width, height) = first.buffer().dimensions();
        let count = frames.len() as u32;
        let thumb = DynamicImage::ImageRgba8(image::imageops::thumbnail(first.buffer(), 48, 48));
        let (metadata, palette, perceptual_hash) = crate::metadata::describe(&thumb, None, None);
        encode_frames(output, &frames, ext, t.dither.unwrap_or(false))?;
        let size = std::fs::metadata(output).map_err(|e| e.to_string())?.len();
        if size > limits.output_bytes {
            return Err("Output exceeds the configured byte limit.".into());
        }
        return Ok(Meta {
            width,
            height,
            extension: ext.into(),
            frames: count,
            size,
            metadata,
            palette,
            perceptual_hash: Some(perceptual_hash),
        });
    }
    let mut frame_count = 1;
    let mut reader = ImageReader::with_format(Cursor::new(&data), guessed);
    let mut decoder_limits = image::Limits::default();
    decoder_limits.max_image_width = Some(16384);
    decoder_limits.max_image_height = Some(16384);
    decoder_limits.max_alloc = Some(192 * 1024 * 1024);
    reader.limits(decoder_limits);
    let mut decoder = reader
        .into_decoder()
        .map_err(|_| "Image could not be decoded")?;
    let source_exif = if ingest {
        decoder.exif_metadata().ok().flatten()
    } else {
        None
    };
    let source_icc = if ingest {
        decoder.icc_profile().ok().flatten().map(|v| v.len())
    } else {
        None
    };
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder).map_err(|_| "Image could not be decoded")?;
    img.apply_orientation(orientation);
    if !ingest {
        img = crate::transforms::apply(img, t, limits.output_pixels)?;
    }
    let (metadata, palette, perceptual_hash) =
        crate::metadata::describe(&img, source_exif, source_icc);
    let (width, height) = img.dimensions();
    let mut writer = BufWriter::new(File::create(output).map_err(|e| e.to_string())?);
    if ext == "jpg" {
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut writer, t.quality.unwrap_or(95))
            .encode_image(&DynamicImage::ImageRgb8(img.to_rgb8()))
            .map_err(|e| e.to_string())?;
    } else if ext == "gif" {
        drop(writer);
        let frame = image::Frame::from_parts(
            img.to_rgba8(),
            0,
            0,
            image::Delay::from_numer_denom_ms(100, 1),
        );
        let frames = if t.discord.unwrap_or(false) {
            frame_count = 2;
            vec![frame.clone(), frame]
        } else {
            vec![frame]
        };
        encode_frames(output, &frames, "gif", t.dither.unwrap_or(false))?;
        writer = BufWriter::new(
            std::fs::OpenOptions::new()
                .append(true)
                .open(output)
                .map_err(|e| e.to_string())?,
        );
    } else {
        img.write_to(&mut writer, format(ext))
            .map_err(|e| e.to_string())?;
    }
    use std::io::Write;
    writer.flush().map_err(|e| e.to_string())?;
    let size = std::fs::metadata(output).map_err(|e| e.to_string())?.len();
    if size > limits.output_bytes {
        return Err("Output exceeds 40 MB.".into());
    }
    Ok(Meta {
        width,
        height,
        extension: ext.into(),
        frames: frame_count,
        size,
        metadata,
        palette,
        perceptual_hash: Some(perceptual_hash),
    })
}
// Bound encoded bytes during writing, including the final trailer/flush.
struct LimitedWriter<W> {
    inner: W,
    remaining: u64,
}
impl<W: std::io::Write> std::io::Write for LimitedWriter<W> {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        if data.len() as u64 > self.remaining {
            return Err(std::io::Error::other(
                "Output exceeds the configured byte limit.",
            ));
        }
        let written = self.inner.write(data)?;
        self.remaining -= written as u64;
        Ok(written)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

fn gif_budget(
    count: u32,
    pixels: u64,
    limits: &crate::config::Processing,
) -> std::result::Result<(), String> {
    if count > limits.gif_max_frames {
        return Err(format!("GIF exceeds the configured {} frame limit. Shorten the recording or lower its frame rate.", limits.gif_max_frames));
    }
    if pixels > limits.gif_pixels {
        return Err("GIF exceeds the configured total pixel budget. Reduce its dimensions, duration or frame rate.".into());
    }
    Ok(())
}

fn stream_gif(
    data: &[u8],
    output: &Path,
    t: &Transform,
    ingest: bool,
    w: u32,
    h: u32,
    limits: &crate::config::Processing,
) -> std::result::Result<Meta, String> {
    use std::io::Write;
    let file = LimitedWriter {
        inner: BufWriter::new(File::create(output).map_err(|e| e.to_string())?),
        remaining: limits.output_bytes,
    };
    let mut count = 0u32;
    let mut output_pixels = 0u64;
    let mut first_image = None;
    let (mut width, mut height) = (w, h);
    if ingest && !t.dither.unwrap_or(false) && !t.discord.unwrap_or(false) {
        // Decode and re-encode indexed pixels one frame at a time. Preserve palette,
        // offsets, disposal and delay without copying comments/application metadata.
        let mut options = gif::DecodeOptions::new();
        options.check_frame_consistency(true);
        options.set_memory_limit(gif::MemoryLimit::Bytes(
            std::num::NonZeroU64::new(limits.input_pixels).ok_or("Invalid input pixel limit")?,
        ));
        let mut decoder = options
            .read_info(Cursor::new(data))
            .map_err(|e| e.to_string())?;
        let palette = decoder.global_palette().unwrap_or(&[]).to_vec();
        let mut encoder =
            gif::Encoder::new(file, w as u16, h as u16, &palette).map_err(|e| e.to_string())?;
        encoder
            .set_repeat(gif::Repeat::Infinite)
            .map_err(|e| e.to_string())?;
        while let Some(frame) = decoder.read_next_frame().map_err(|e| e.to_string())? {
            count += 1;
            gif_budget(count, count as u64 * w as u64 * h as u64, limits)?;
            let colors = frame.palette.as_deref().unwrap_or(&palette).len() / 3;
            if frame.buffer.iter().any(|&index| index as usize >= colors)
                || frame
                    .transparent
                    .is_some_and(|index| index as usize >= colors)
            {
                return Err("Invalid GIF palette index.".into());
            }
            encoder.write_frame(frame).map_err(|e| e.to_string())?;
        }
        encoder
            .into_inner()
            .map_err(|e| e.to_string())?
            .flush()
            .map_err(|e| e.to_string())?;
        // Only decode the first composited frame for palette/hash metadata.
        let decoder = bounded_gif_decoder(data)?;
        if let Some(frame) = decoder.into_frames().next() {
            first_image = Some(DynamicImage::ImageRgba8(
                frame.map_err(|e| e.to_string())?.into_buffer(),
            ));
        }
    } else {
        // GIF thumbnails and transformations also stream, so importing a long GIF
        // does not leave it with a broken gallery preview.
        let decoder = bounded_gif_decoder(data)?;
        let mut encoder = None;
        let mut file = Some(file);
        let mut discord_still = None;
        for frame in decoder.into_frames() {
            count += 1;
            gif_budget(count, count as u64 * w as u64 * h as u64, limits)?;
            let frame = frame.map_err(|e| e.to_string())?;
            let delay = frame.delay();
            let mut img = DynamicImage::ImageRgba8(frame.into_buffer());
            if !ingest {
                img = crate::transforms::apply(img, t, limits.output_pixels)?;
            }
            output_pixels += img.width() as u64 * img.height() as u64;
            gif_budget(count, output_pixels, limits)?;
            if encoder.is_none() {
                (width, height) = img.dimensions();
                first_image = Some(img.thumbnail(48, 48));
                let mut enc = gif::Encoder::new(
                    file.take().ok_or("Missing GIF writer")?,
                    width as u16,
                    height as u16,
                    &[],
                )
                .map_err(|e| e.to_string())?;
                enc.set_repeat(gif::Repeat::Infinite)
                    .map_err(|e| e.to_string())?;
                encoder = Some(enc);
            }
            let frame = image::Frame::from_parts(img.into_rgba8(), 0, 0, delay);
            encoder
                .as_mut()
                .ok_or("Missing GIF encoder")?
                .write_frame(&gif_frame(&frame, t.dither.unwrap_or(false)))
                .map_err(|e| e.to_string())?;
            if count == 1 && t.discord.unwrap_or(false) {
                discord_still = Some(frame);
            } else {
                discord_still = None;
            }
        }
        if let Some(mut enc) = encoder {
            if let Some(frame) = discord_still {
                count += 1;
                gif_budget(count, output_pixels * 2, limits)?;
                enc.write_frame(&gif_frame(&frame, t.dither.unwrap_or(false)))
                    .map_err(|e| e.to_string())?;
            }
            enc.into_inner()
                .map_err(|e| e.to_string())?
                .flush()
                .map_err(|e| e.to_string())?;
        }
    }
    let first = first_image.ok_or("Animation contains no frames.")?;
    let (metadata, palette, perceptual_hash) =
        crate::metadata::describe(&first.thumbnail(48, 48), None, None);
    Ok(Meta {
        width,
        height,
        extension: "gif".into(),
        frames: count,
        size: std::fs::metadata(output).map_err(|e| e.to_string())?.len(),
        metadata,
        palette,
        perceptual_hash: Some(perceptual_hash),
    })
}

fn bounded_gif_decoder(
    data: &[u8],
) -> std::result::Result<image::codecs::gif::GifDecoder<Cursor<&[u8]>>, String> {
    let mut decoder =
        image::codecs::gif::GifDecoder::new(Cursor::new(data)).map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(192 * 1024 * 1024);
    decoder.set_limits(limits).map_err(|e| e.to_string())?;
    Ok(decoder)
}

fn collect_frames(
    iter: image::Frames<'_>,
    w: u32,
    h: u32,
    limits: &crate::config::Processing,
) -> std::result::Result<Vec<image::Frame>, String> {
    let mut frames = Vec::new();
    for frame in iter.take(limits.max_frames as usize + 1) {
        if (frames.len() as u64 + 1) * w as u64 * h as u64 > limits.animation_pixels
            || frames.len() >= limits.max_frames as usize
        {
            return Err("Animation exceeds the frame count or decoded pixel budget.".into());
        }
        frames.push(frame.map_err(|_| "Invalid animation frame")?);
    }
    if frames.is_empty() {
        return Err("Animation contains no frames.".into());
    }
    Ok(frames)
}
fn gif_frame(frame: &image::Frame, dither: bool) -> gif::Frame<'static> {
    let (w, h) = frame.buffer().dimensions();
    let mut data = if dither {
        crate::transforms::dither(frame.buffer())
    } else {
        let mut rgba = frame.buffer().as_raw().clone();
        // GIF has binary alpha. The encoder treats every nonzero alpha as
        // opaque, exposing invisible RGB noise around transparent artwork.
        // Normalize before palette selection so that noise cannot consume
        // colors or turn into solid speckles.
        for pixel in rgba.chunks_exact_mut(4) {
            if pixel[3] < 128 {
                pixel.copy_from_slice(&[0, 0, 0, 0]);
            } else {
                pixel[3] = 255;
            }
        }
        let mut f = gif::Frame::from_rgba_speed(w as u16, h as u16, &mut rgba, 1);
        f.dispose = gif::DisposalMethod::Background;
        f
    };
    let (num, den) = frame.delay().numer_denom_ms();
    data.delay = ((num as f64 / den as f64 / 10.0).round() as u32).clamp(1, 65535) as u16;
    data
}
fn encode_frames(
    output: &Path,
    frames: &[image::Frame],
    ext: &str,
    dither: bool,
) -> std::result::Result<(), String> {
    let first = frames.first().ok_or("No frames to encode")?;
    let (w, h) = first.buffer().dimensions();
    let file = BufWriter::new(File::create(output).map_err(|e| e.to_string())?);
    if ext == "png" {
        let mut enc = png::Encoder::new(file, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_animated(frames.len() as u32, 0)
            .map_err(|e| e.to_string())?;
        let mut writer = enc.write_header().map_err(|e| e.to_string())?;
        for frame in frames {
            let (num, den) = frame.delay().numer_denom_ms();
            let ms = ((num as f64 / den as f64).round() as u32).clamp(1, 65535);
            writer
                .set_frame_delay(ms as u16, 1000)
                .map_err(|e| e.to_string())?;
            writer
                .write_image_data(frame.buffer().as_raw())
                .map_err(|e| e.to_string())?;
        }
        writer.finish().map_err(|e| e.to_string())?;
    } else {
        let mut enc =
            gif::Encoder::new(file, w as u16, h as u16, &[]).map_err(|e| e.to_string())?;
        enc.set_repeat(gif::Repeat::Infinite)
            .map_err(|e| e.to_string())?;
        for frame in frames {
            let data = gif_frame(frame, dither);
            enc.write_frame(&data).map_err(|e| e.to_string())?;
        }
        use std::io::Write;
        enc.into_inner()
            .map_err(|e| e.to_string())?
            .flush()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
pub(crate) fn apply_filter(img: DynamicImage, name: &str) -> DynamicImage {
    match name {
        "noir" => img.grayscale().adjust_contrast(24.0),
        "dramatic" => img.adjust_contrast(30.0).brighten(-12),
        "contrast" => img.adjust_contrast(45.0),
        "fade" => img.adjust_contrast(-22.0).brighten(15),
        "matte" => img.adjust_contrast(-15.0).brighten(8),
        "glow" => img.blur(0.65).brighten(8),
        "sepia" | "warm" | "cool" | "vivid" | "cinematic" | "vintage" | "retro" => {
            let mut out = img.to_rgba8();
            for p in out.pixels_mut() {
                let [r, g, b, a] = p.0;
                let (r, g, b) = (r as f32, g as f32, b as f32);
                let rgb = match name {
                    "sepia" => [
                        r * 0.393 + g * 0.769 + b * 0.189,
                        r * 0.349 + g * 0.686 + b * 0.168,
                        r * 0.272 + g * 0.534 + b * 0.131,
                    ],
                    "warm" => [r * 1.08 + 5.0, g * 1.01, b * 0.89],
                    "cool" => [r * 0.91, g * 1.01, b * 1.10 + 3.0],
                    "vivid" => {
                        let l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                        [l + (r - l) * 1.5, l + (g - l) * 1.5, l + (b - l) * 1.5]
                    }
                    "cinematic" => [r * 1.05, g * 1.03 + 4.0, b * 0.9 + 7.0],
                    "vintage" => [r * 0.9 + 20.0, g * 0.85 + 15.0, b * 0.7 + 15.0],
                    _ => [r * 1.1 + 10.0, g * 0.95 + 6.0, b * 0.85 + 8.0],
                };
                p.0 = [
                    rgb[0].clamp(0.0, 255.0) as u8,
                    rgb[1].clamp(0.0, 255.0) as u8,
                    rgb[2].clamp(0.0, 255.0) as u8,
                    a,
                ];
            }
            DynamicImage::ImageRgba8(out)
        }
        _ => img,
    }
}
pub async fn process(
    app: &App,
    input: &Path,
    output: &Path,
    t: &Transform,
    ingest: bool,
) -> Result<Meta> {
    let _permit = tokio::time::timeout(Duration::from_secs(5), app.process.acquire())
        .await
        .map_err(|_| {
            Error(
                axum::http::StatusCode::TOO_MANY_REQUESTS,
                "Processing capacity is busy. Retry shortly.".into(),
            )
        })?
        .map_err(Error::internal)?;
    let mut cmd = tokio::process::Command::new(std::env::current_exe()?);
    cmd.env(
        "LUMA_PROCESSING_LIMITS",
        serde_json::to_string(&app.config.processing)?,
    )
    .arg("process")
    .arg(input)
    .arg(output)
    .arg(serde_json::to_string(t)?)
    .arg(if ingest { "ingest" } else { "transform" })
    .kill_on_drop(true);
    let result = tokio::time::timeout(
        Duration::from_secs(app.config.processing.timeout_seconds),
        cmd.output(),
    )
    .await
    .map_err(|_| Error::bad("Image processing exceeded the configured time limit."))??;
    if !result.status.success() {
        return Err(Error::bad(
            String::from_utf8_lossy(&result.stderr)
                .chars()
                .take(240)
                .collect::<String>(),
        ));
    }
    serde_json::from_slice(&result.stdout).map_err(Error::internal)
}
pub async fn variant(app: &App, key: &str, id: &str, t: &Transform) -> Result<bytes::Bytes> {
    variant_with_cache(app, key, id, t).await.map(|v| v.0)
}
pub async fn variant_with_cache(
    app: &App,
    key: &str,
    id: &str,
    t: &Transform,
) -> Result<(bytes::Bytes, &'static str)> {
    t.validate()?;
    let cache_key = hash(format!("v3:{id}:{key}:{}", serde_json::to_string(t)?));
    let cache = app.data.join("cache").join(&cache_key);
    if let Ok(data) = tokio::fs::read(&cache).await {
        return Ok((data.into(), "hit"));
    }
    let data = app
        .store
        .get(&object_store::path::Path::from(key))
        .await?
        .bytes()
        .await?;
    let temp = uuid::Uuid::new_v4().to_string();
    let input = app.data.join("tmp").join(format!("{temp}.in"));
    let output = app.data.join("tmp").join(format!("{temp}.out"));
    tokio::fs::write(&input, &data).await?;
    let result = process(app, &input, &output, t, false).await;
    let _ = tokio::fs::remove_file(&input).await;
    if let Err(e) = result {
        let _ = tokio::fs::remove_file(&output).await;
        return Err(e);
    }
    let bytes = tokio::fs::read(&output).await?;
    // Serialize cache admission across API and worker processes. Serving a cache miss
    // still succeeds when this result is larger than the configured cache budget.
    if bytes.len() as u64 > app.config.processing.cache_bytes {
        let _ = tokio::fs::remove_file(&output).await;
        return Ok((bytes.into(), "miss"));
    }
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(78427)")
        .execute(&mut *tx)
        .await?;
    let mut entries = tokio::fs::read_dir(app.data.join("cache")).await?;
    let mut files = Vec::new();
    let mut total = 0u64;
    while let Some(entry) = entries.next_entry().await? {
        if let Ok(meta) = entry.metadata().await {
            if meta.is_file() {
                total += meta.len();
                files.push((meta.modified().ok(), entry.path(), meta.len()));
            }
        }
    }
    files.sort_by_key(|v| v.0);
    for (_, path, size) in files {
        if total + bytes.len() as u64 <= app.config.processing.cache_bytes {
            break;
        }
        if tokio::fs::remove_file(path).await.is_ok() {
            total = total.saturating_sub(size);
        }
    }
    if total + bytes.len() as u64 <= app.config.processing.cache_bytes {
        tokio::fs::rename(&output, &cache).await?;
    } else {
        let _ = tokio::fs::remove_file(&output).await;
    }
    tx.commit().await?;
    Ok((bytes.into(), "miss"))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn long_gif() -> Vec<u8> {
        let mut data = Vec::new();
        {
            let mut encoder =
                gif::Encoder::new(&mut data, 640, 480, &[255, 0, 0, 0, 0, 255]).unwrap();
            encoder.set_repeat(gif::Repeat::Infinite).unwrap();
            encoder
                .write_raw_extension(
                    gif::Extension::Comment.into(),
                    &[b"private fixture comment"],
                )
                .unwrap();
            for n in 0..180 {
                let frame = gif::Frame {
                    width: 2,
                    height: 2,
                    left: n % 100,
                    top: n % 80,
                    delay: 2 + n % 9,
                    dispose: if n % 2 == 0 {
                        gif::DisposalMethod::Previous
                    } else {
                        gif::DisposalMethod::Background
                    },
                    transparent: Some(0),
                    palette: (n % 3 == 0).then(|| vec![0, 255, 0, 255, 255, 0]),
                    buffer: vec![0, 1, 1, 0].into(),
                    ..Default::default()
                };
                encoder.write_frame(&frame).unwrap();
            }
        }
        data
    }

    #[test]
    fn long_gif_import_and_thumbnail_preserve_frames() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("input.gif");
        let output = dir.join("normalized.gif");
        let original = long_gif();
        std::fs::write(&input, &original).unwrap();
        let meta = child(&input, &output, &Transform::default(), true).unwrap();
        assert_eq!((meta.width, meta.height, meta.frames), (640, 480, 180));
        let normalized = std::fs::read(&output).unwrap();
        assert!(!normalized
            .windows(b"private fixture comment".len())
            .any(|v| v == b"private fixture comment"));
        let decode = |data| {
            image::codecs::gif::GifDecoder::new(Cursor::new(data))
                .unwrap()
                .into_frames()
        };
        let mut actual = decode(normalized);
        for expected in decode(original) {
            let expected = expected.unwrap();
            let frame = actual.next().unwrap().unwrap();
            assert_eq!(frame.delay(), expected.delay());
            assert_eq!(frame.buffer(), expected.buffer());
        }
        assert!(actual.next().is_none());
        let thumb = dir.join("thumb.gif");
        let meta = child(
            &output,
            &thumb,
            &Transform {
                w: Some(16),
                format: Some("gif".into()),
                ..Default::default()
            },
            false,
        )
        .unwrap();
        assert_eq!((meta.width, meta.height, meta.frames), (16, 12, 180));
        assert_eq!(decode(std::fs::read(thumb).unwrap()).count(), 180);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn streaming_gif_enforces_work_bytes_and_valid_frames() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&dir).unwrap();
        let output = dir.join("output.gif");
        let data = long_gif();
        for ingest in [true, false] {
            for (limits, message) in [
                (
                    crate::config::Processing {
                        gif_max_frames: 179,
                        ..Default::default()
                    },
                    "frame limit",
                ),
                (
                    crate::config::Processing {
                        gif_pixels: 640 * 480 * 179,
                        ..Default::default()
                    },
                    "pixel budget",
                ),
                (
                    crate::config::Processing {
                        output_bytes: 1024,
                        ..Default::default()
                    },
                    "byte limit",
                ),
            ] {
                let error = stream_gif(
                    &data,
                    &output,
                    &Transform {
                        w: Some(16),
                        ..Default::default()
                    },
                    ingest,
                    640,
                    480,
                    &limits,
                )
                .err()
                .unwrap();
                assert!(error.contains(message), "{error}");
            }
        }
        assert!(stream_gif(
            &data[..data.len() / 2],
            &output,
            &Transform::default(),
            true,
            640,
            480,
            &Default::default()
        )
        .is_err());
        let defaults: crate::config::Processing =
            serde_json::from_str(r#"{"max_frames":100,"animation_pixels":48000000}"#).unwrap();
        assert!(defaults.valid());
        assert_eq!(defaults.gif_max_frames, 6000);
        assert!(!crate::config::Processing {
            gif_max_frames: 6001,
            ..defaults
        }
        .valid());
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn rejects_bombs() {
        assert!(Transform {
            w: Some(8192),
            h: Some(8192),
            ..Default::default()
        }
        .validate()
        .is_err());
        assert!(Transform {
            w: Some(0),
            ..Default::default()
        }
        .validate()
        .is_err());
    }
    #[test]
    fn rejects_unknown_options() {
        assert!(serde_json::from_str::<Transform>(r#"{"command":"rm"}"#).is_err());
        assert!(Transform {
            format: Some("svg".into()),
            ..Default::default()
        }
        .validate()
        .is_err());
    }
    #[test]
    fn gif_preserves_artwork_without_exposing_nearly_transparent_pixels() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("artwork.png");
        let output = dir.join("artwork.gif");
        let mut artwork = image::RgbaImage::from_pixel(32, 20, image::Rgba([23, 91, 47, 1]));
        for y in 5..15 {
            for x in 8..24 {
                artwork.put_pixel(x, y, image::Rgba([117, 150, 255, 255]));
            }
        }
        artwork.save(&input).unwrap();
        for discord in [false, true] {
            child(
                &input,
                &output,
                &Transform {
                    format: Some("gif".into()),
                    discord: Some(discord),
                    ..Default::default()
                },
                false,
            )
            .unwrap();
            let decoder =
                image::codecs::gif::GifDecoder::new(BufReader::new(File::open(&output).unwrap()))
                    .unwrap();
            let frames = decoder.into_frames().collect_frames().unwrap();
            assert_eq!(frames.len(), if discord { 2 } else { 1 });
            for frame in frames {
                assert_eq!(frame.buffer().dimensions(), (32, 20));
                for (x, y, pixel) in frame.buffer().enumerate_pixels() {
                    if (8..24).contains(&x) && (5..15).contains(&y) {
                        assert_eq!(pixel.0, [117, 150, 255, 255]);
                    } else {
                        assert_eq!(
                            pixel.0[3], 0,
                            "Transparent background became visible at {x},{y}"
                        );
                    }
                }
            }
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn gif_is_real_and_static() {
        let p = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&p).unwrap();
        let input = p.join("in.png");
        DynamicImage::new_rgb8(16, 12).save(&input).unwrap();
        let out = p.join("out.gif");
        let m = child(
            &input,
            &out,
            &Transform {
                format: Some("gif".into()),
                discord: Some(true),
                ..Default::default()
            },
            false,
        )
        .unwrap();
        let bytes = std::fs::read(&out).unwrap();
        assert!(bytes.starts_with(b"GIF89a"));
        assert_eq!(m.frames, 2);
        let dec = image::codecs::gif::GifDecoder::new(BufReader::new(Cursor::new(bytes))).unwrap();
        let frames = dec.into_frames().collect_frames().unwrap();
        assert_eq!(frames[0].buffer(), frames[1].buffer());
        let still = p.join("still.gif");
        child(
            &input,
            &still,
            &Transform {
                format: Some("gif".into()),
                ..Default::default()
            },
            false,
        )
        .unwrap();
        let m = child(
            &still,
            &out,
            &Transform {
                format: Some("gif".into()),
                discord: Some(true),
                ..Default::default()
            },
            false,
        )
        .unwrap();
        assert_eq!(m.frames, 2);
        std::fs::remove_dir_all(p).unwrap();
    }
}

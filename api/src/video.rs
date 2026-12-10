//! Bounded ShareX recording conversion. Private file uploads remain byte-preserving.
use crate::{
    error::{Error, Result},
    state::App,
};
use std::{path::Path, process::Stdio, time::Duration};
use tokio::{io::AsyncReadExt, process::Command};

pub fn preset(value: &str) -> Option<(u32, u32)> {
    match value {
        "fast" => Some((480, 10)),
        "balanced" => Some((640, 15)),
        "detail" => Some((800, 20)),
        _ => None,
    }
}

// Do not inherit stdin or collect unbounded subprocess diagnostics/media.
async fn bounded_output(command: &mut Command, limit: u64) -> Result<Vec<u8>> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| {
            Error::bad("Recording conversion requires FFmpeg and FFprobe on the API server.")
        })?;
    let mut data = Vec::new();
    child
        .stdout
        .take()
        .ok_or_else(|| Error::bad("Could not read video processor output."))?
        .take(limit + 1)
        .read_to_end(&mut data)
        .await?;
    if data.len() as u64 > limit {
        return Err(Error::bad(
            "Recording output exceeds the limit. Choose Fast GIF or record a shorter clip.",
        ));
    }
    if !child.wait().await?.success() {
        return Err(Error::bad(
            "Could not decode this recording. Use a self-contained H.264 MP4.",
        ));
    }
    Ok(data)
}

fn input_options(command: &mut Command, input: &Path) {
    command
        .args([
            "-v",
            "error",
            "-max_alloc",
            "67108864",
            "-protocol_whitelist",
            "file,pipe",
            "-f",
            "mov",
            "-enable_drefs",
            "0",
            "-use_absolute_path",
            "0",
            "-threads",
            "2",
            "-i",
        ])
        .arg(input);
}

fn validate_probe(data: &[u8], input_pixels: u64) -> Result<(u32, u32, f64)> {
    let data: serde_json::Value =
        serde_json::from_slice(data).map_err(|_| Error::bad("Invalid recording metadata."))?;
    let stream = &data["streams"][0];
    let width = stream["width"].as_u64().unwrap_or(0);
    let height = stream["height"].as_u64().unwrap_or(0);
    let duration = data["format"]["duration"]
        .as_str()
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(0.0);
    if stream["codec_name"] != "h264"
        || width == 0
        || height == 0
        || width > 4096
        || height > 4096
        || width * height > input_pixels.min(16_000_000)
        || !duration.is_finite()
        || duration <= 0.0
        || duration > 30.0
    {
        return Err(Error::bad("Record an H.264 MP4 up to 30 seconds, 4096px per side and 16 megapixels. Longer videos can be trimmed in the Video & GIF editor."));
    }
    Ok((width as u32, height as u32, duration))
}

pub async fn convert(
    app: &App,
    input: &Path,
    output: &Path,
    mode: &str,
    max_bytes: u64,
) -> Result<()> {
    let _permit = tokio::time::timeout(Duration::from_secs(5), app.process.acquire())
        .await
        .map_err(|_| Error::bad("Video processing capacity is busy. Retry shortly."))?
        .map_err(Error::internal)?;
    transcode(input, output, mode, max_bytes, &app.config.processing).await
}

async fn transcode(
    input: &Path,
    output: &Path,
    mode: &str,
    max_bytes: u64,
    limits: &crate::config::Processing,
) -> Result<()> {
    let (edge, fps) =
        preset(mode).ok_or_else(|| Error::bad("MP4 conversion is disabled for this profile."))?;
    tokio::time::timeout(Duration::from_secs(limits.timeout_seconds), async {
        let mut probe = Command::new("ffprobe");
        input_options(&mut probe, input);
        probe.args(["-select_streams", "v:0", "-show_entries", "stream=codec_name,width,height:format=duration", "-of", "json"]);
        let (width, height, duration) = validate_probe(&bounded_output(&mut probe, 16384).await?, limits.input_pixels)?;
        let frames = (duration * fps as f64).ceil() as u64;
        if frames > limits.gif_max_frames as u64
            || frames * width as u64 * height as u64 > limits.gif_pixels {
            return Err(Error::bad("Recording exceeds the configured GIF work budget. Record a shorter or smaller clip."));
        }
        let scale = (edge as f64 / width.max(height) as f64).min(1.0);
        let out_w = (width as f64 * scale).round().max(1.0) as u32;
        let out_h = (height as f64 * scale).round().max(1.0) as u32;
        if out_w as u64 * out_h as u64 > limits.output_pixels {
            return Err(Error::bad("Recording output exceeds the configured pixel limit."));
        }
        let mut encoder = Command::new("ffmpeg");
        input_options(&mut encoder, input);
        // Fast uses a fixed palette and a single streaming filter pass. Balanced/detail
        // generate a palette per frame, avoiding a whole-clip palette buffer.
        let base = format!("fps={fps},scale={out_w}:{out_h}:flags=fast_bilinear");
        let filter = if mode == "fast" { format!("{base},format=rgb8") }
            else { format!("{base},split[a][b];[a]palettegen=stats_mode=single:max_colors=128[p];[b][p]paletteuse=new=1:dither=bayer") };
        encoder.args(["-map", "0:v:0", "-an", "-sn", "-dn", "-map_metadata", "-1", "-t", "30",
            "-frames:v", "600", "-filter_threads", "1", "-threads", "2", "-vf", &filter,
            "-loop", "0", "-f", "gif", "pipe:1"]);
        let bytes = bounded_output(&mut encoder, max_bytes.min(limits.output_bytes)).await?;
        tokio::fs::write(output, bytes).await?;
        Ok(())
    }).await.map_err(|_| Error::bad("Recording conversion timed out. Choose Fast GIF or record a shorter clip."))?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    #[ignore = "requires FFmpeg, FFprobe and the synthetic MP4 fixture"]
    async fn recording_transcode_preserves_motion_and_enforces_limits() {
        use image::AnimationDecoder;
        let input = std::env::var_os("LUMA_VIDEO_FIXTURE")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../web/tests/fixtures/video-test.mp4")
            });
        let dir = std::env::temp_dir().join(format!("luma-video-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).unwrap();
        let output = dir.join("clip.gif");
        let limits = crate::config::Processing::default();
        for mode in ["fast", "balanced", "detail"] {
            let started = std::time::Instant::now();
            transcode(&input, &output, mode, 20 * 1024 * 1024, &limits)
                .await
                .unwrap_or_else(|e| panic!("{}", e.1));
            let data = std::fs::read(&output).unwrap();
            assert!(data.starts_with(b"GIF89a"));
            let frames = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(data))
                .unwrap()
                .into_frames()
                .collect_frames()
                .unwrap();
            assert!(frames.len() >= 10);
            assert_eq!(frames[0].buffer().dimensions(), (160, 90));
            assert_ne!(
                frames[0].buffer().as_raw(),
                frames[frames.len() - 1].buffer().as_raw()
            );
            let millis: f64 = frames
                .iter()
                .map(|f| {
                    let (n, d) = f.delay().numer_denom_ms();
                    n as f64 / d as f64
                })
                .sum();
            assert!((1900.0..=2100.0).contains(&millis), "{millis}");
            let normalized = dir.join("normalized.gif");
            let meta = crate::processing::child(
                &output,
                &normalized,
                &crate::processing::Transform {
                    format: Some("gif".into()),
                    ..Default::default()
                },
                true,
            )
            .unwrap();
            assert_eq!(meta.frames as usize, frames.len());
            eprintln!(
                "{mode}: {:?}, {} bytes, {} frames (includes normalization)",
                started.elapsed(),
                meta.size,
                meta.frames
            );
        }
        assert!(transcode(&input, &output, "fast", 10, &limits)
            .await
            .is_err());
        assert!(
            transcode(&input, &output, "disabled", 20 * 1024 * 1024, &limits)
                .await
                .is_err()
        );
        let tiny = crate::config::Processing {
            gif_max_frames: 1,
            ..limits.clone()
        };
        assert!(transcode(&input, &output, "fast", 20 * 1024 * 1024, &tiny)
            .await
            .is_err());
        let invalid = dir.join("bad.mp4");
        std::fs::write(&invalid, b"\0\0\0\x18ftypmp42invalid").unwrap();
        assert!(
            transcode(&invalid, &output, "fast", 20 * 1024 * 1024, &limits)
                .await
                .is_err()
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn recording_metadata_and_presets_are_bounded() {
        let probe = |duration: &str, width: u32, codec: &str| {
            serde_json::to_vec(&serde_json::json!({
            "streams": [{"codec_name":codec,"width":width,"height":1080}], "format":{"duration":duration}
        })).unwrap()
        };
        assert!(validate_probe(&probe("10", 1920, "h264"), 24_000_000).is_ok());
        for data in [
            probe("31", 1920, "h264"),
            probe("NaN", 1920, "h264"),
            probe("-1", 1920, "h264"),
            probe("1", 8192, "h264"),
            probe("1", 1920, "hevc"),
        ] {
            assert!(validate_probe(&data, 24_000_000).is_err());
        }
        assert!(validate_probe(&probe("10", 1920, "h264"), 1_000_000).is_err());
        assert_eq!(preset("fast"), Some((480, 10)));
        assert!(preset("disabled").is_none());
        assert!(preset("arbitrary filter").is_none());
    }
}

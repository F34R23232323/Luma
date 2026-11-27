use crate::{
    error::{Error, Result},
    processing::{self, Transform},
    state::App,
    uploads::TempFile,
};
use image::DynamicImage;
use object_store::ObjectStoreExt;
use serde_json::{json, Value};
use std::collections::BTreeMap;
pub fn describe(
    image: &DynamicImage,
    exif: Option<Vec<u8>>,
    icc: Option<usize>,
) -> (Value, Vec<i32>, i64) {
    let sample = image
        .resize(
            image.width().min(48),
            image.height().min(48),
            image::imageops::FilterType::Nearest,
        )
        .to_rgba8();
    let mut bins = BTreeMap::<u16, (u64, u64, u64, u64)>::new();
    for pixel in sample.pixels() {
        let [r, g, b, a] = pixel.0;
        if a < 16 {
            continue;
        }
        let key = ((r as u16 >> 4) << 8) | ((g as u16 >> 4) << 4) | (b as u16 >> 4);
        let entry = bins.entry(key).or_default();
        entry.0 += 1;
        entry.1 += u64::from(r);
        entry.2 += u64::from(g);
        entry.3 += u64::from(b);
    }
    let mut bins: Vec<_> = bins.values().copied().collect();
    bins.sort_by_key(|v| std::cmp::Reverse(v.0));
    let palette: Vec<i32> = bins
        .iter()
        .take(6)
        .map(|(n, r, g, b)| (((r / n) as i32) << 16) | (((g / n) as i32) << 8) | (b / n) as i32)
        .collect();
    let gray = image
        .resize_exact(8, 8, image::imageops::FilterType::Triangle)
        .to_luma8();
    let mean = gray.pixels().map(|p| u32::from(p.0[0])).sum::<u32>() / 64;
    let mut phash = 0u64;
    for (i, p) in gray.pixels().enumerate() {
        if u32::from(p.0[0]) >= mean {
            phash |= 1 << i;
        }
    }
    let mut fields = serde_json::Map::new();
    if let Some(mut data) = exif.filter(|v| v.len() <= 256 * 1024) {
        if data.starts_with(b"Exif\0\0") {
            data.drain(..6);
        }
        if let Ok(exif) = exif::Reader::new().read_raw(data) {
            for field in exif.fields().take(80) {
                let tag = field.tag.to_string();
                if [
                    "Make",
                    "Model",
                    "LensModel",
                    "LensMake",
                    "DateTime",
                    "DateTimeOriginal",
                    "ExposureTime",
                    "FNumber",
                    "PhotographicSensitivity",
                    "ISOSpeed",
                    "FocalLength",
                    "FocalLengthIn35mmFilm",
                    "ExposureProgram",
                    "Flash",
                    "GPSLatitude",
                    "GPSLatitudeRef",
                    "GPSLongitude",
                    "GPSLongitudeRef",
                    "GPSAltitude",
                    "GPSAltitudeRef",
                    "Artist",
                    "Copyright",
                    "Software",
                    "Orientation",
                ]
                .contains(&tag.as_str())
                {
                    fields.insert(
                        tag,
                        json!(field
                            .display_value()
                            .with_unit(&exif)
                            .to_string()
                            .chars()
                            .take(1024)
                            .collect::<String>()),
                    );
                }
            }
        }
    }
    let metadata = json!({"alpha_channel":image.color().has_alpha(),"color_profile":icc.map(|n|format!("Embedded ICC ({n} bytes); removed on import")).unwrap_or("Not embedded".into()),"palette":palette.iter().map(|v|format!("#{v:06x}")).collect::<Vec<_>>(),"perceptual_hash":format!("{phash:016x}"),"hash_algorithm":"average-64","exif":fields});
    (metadata, palette, phash as i64)
}
pub async fn backfill(app: &App, id: &str, key: &str) -> Result<()> {
    let input = TempFile::new(app);
    let output = TempFile::new(app);
    let bytes = app
        .store
        .get(&object_store::path::Path::from(key))
        .await?
        .bytes()
        .await?;
    tokio::fs::write(&input.0, bytes).await?;
    let mut info =
        processing::process(app, &input.0, &output.0, &Transform::default(), true).await?;
    let policy = crate::identity::Policy::load(app).await?;
    if !policy.perceptual_hashing {
        info.perceptual_hash = None;
        info.metadata
            .as_object_mut()
            .map(|v| v.remove("perceptual_hash"));
    }
    sqlx::query("UPDATE images SET metadata=metadata||$1||jsonb_build_object('exif',COALESCE(metadata->'exif',$1->'exif','{}'::jsonb),'color_profile',COALESCE(metadata->'color_profile',$1->'color_profile')),palette=$2,perceptual_hash=$3 WHERE id=$4 AND NOT metadata_removed").bind(info.metadata).bind(info.palette).bind(info.perceptual_hash).bind(id).execute(&app.db).await?;
    Ok(())
}
pub async fn ocr(app: &App, id: &str, key: &str) -> Result<()> {
    if !crate::identity::Policy::load(app).await?.ocr {
        return Ok(());
    }
    let data = processing::variant(
        app,
        key,
        id,
        &Transform {
            w: Some(1600),
            format: Some("png".into()),
            ..Default::default()
        },
    )
    .await?;
    let input = TempFile::new(app);
    tokio::fs::write(&input.0, data).await?;
    let _permit = app.process.acquire().await.map_err(Error::internal)?;
    let mut command = tokio::process::Command::new("tesseract");
    command
        .arg(&input.0)
        .arg("stdout")
        .arg("-l")
        .arg("eng")
        .arg("--psm")
        .arg("11")
        .env("OMP_THREAD_LIMIT", "1")
        .kill_on_drop(true);
    let output = tokio::time::timeout(std::time::Duration::from_secs(20), command.output())
        .await
        .map_err(|_| Error::bad("OCR timed out."))?
        .map_err(|_| Error::bad("OCR executable is not installed."))?;
    if !output.status.success() {
        return Err(Error::bad("OCR could not analyze this image."));
    }
    let text = String::from_utf8_lossy(&output.stdout)
        .chars()
        .take(100000)
        .collect::<String>();
    sqlx::query("UPDATE images SET ocr_text=$1 WHERE id=$2 AND NOT metadata_removed")
        .bind(text)
        .bind(id)
        .execute(&app.db)
        .await?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn palette_and_hash_are_derived_from_pixels() {
        let image = DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            16,
            16,
            image::Rgb([40, 120, 200]),
        ));
        let (meta, palette, hash) = describe(&image, None, None);
        assert_eq!(palette, vec![0x2878c8]);
        assert_eq!(hash, -1);
        assert_eq!(meta["alpha_channel"], false);
    }
}

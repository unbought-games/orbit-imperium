use super::ArtError;
use image::{DynamicImage, ImageFormat, ImageReader, Limits};
use std::io::Cursor;

pub(super) const MAX_FILE_BYTES: usize = 8 * 1024 * 1024;

fn decode(bytes: &[u8]) -> Result<DynamicImage, ArtError> {
    if bytes.is_empty() || bytes.len() > MAX_FILE_BYTES {
        return Err(ArtError("press_art_raster_size"));
    }
    let format = image::guess_format(bytes).map_err(|_| ArtError("press_art_raster_format"))?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::WebP | ImageFormat::Gif | ImageFormat::Jpeg
    ) {
        return Err(ArtError("press_art_raster_format"));
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    reader
        .decode()
        .map_err(|_| ArtError("press_art_raster_decode"))
}

pub(super) fn publication_webp(bytes: &[u8]) -> Result<Vec<u8>, ArtError> {
    let image = decode(bytes)?;
    if (image.width(), image.height()) != (1536, 1024) {
        return Err(ArtError("press_art_provider_dimensions"));
    }
    // Re-encode the first raster frame. This drops provider metadata, embedded
    // thumbnails and animation, and guarantees the object matches its media type.
    let mut out = Cursor::new(Vec::new());
    image
        .write_to(&mut out, ImageFormat::WebP)
        .map_err(|_| ArtError("press_art_webp_encode"))?;
    let out = out.into_inner();
    if out.len() > MAX_FILE_BYTES {
        return Err(ArtError("press_art_output_size"));
    }
    Ok(out)
}

pub(super) fn caption_preview(bytes: &[u8]) -> Result<Vec<u8>, ArtError> {
    let image = decode(bytes)?.thumbnail(768, 512).to_rgb8();
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 85)
        .encode_image(&image)
        .map_err(|_| ArtError("press_caption_preview_encode"))?;
    Ok(jpeg)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn square_provider_image_cannot_replace_the_newspaper_landscape() {
        let mut encoded = Cursor::new(Vec::new());
        image::RgbImage::new(8, 8)
            .write_to(&mut encoded, ImageFormat::Png)
            .unwrap();
        let error = publication_webp(&encoded.into_inner()).unwrap_err();
        assert_eq!(error.0, "press_art_provider_dimensions");
    }
}

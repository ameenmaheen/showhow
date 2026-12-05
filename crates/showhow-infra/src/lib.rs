//! In-memory preview encoding for the capture port.

use image::{
    ExtendedColorType, ImageEncoder, RgbaImage, codecs::png::PngEncoder, imageops::thumbnail,
};
use showhow_core::{
    CaptureFailure, EncodedPreview, MAX_FRAME_SIDE, ScreenshotEncoder, ScreenshotFrame,
};

pub struct PngPreviewEncoder;

impl ScreenshotEncoder for PngPreviewEncoder {
    fn encode(&self, frame: ScreenshotFrame) -> Result<EncodedPreview, CaptureFailure> {
        if frame.width == 0
            || frame.height == 0
            || frame.width > MAX_FRAME_SIDE
            || frame.height > MAX_FRAME_SIDE
            || u64::from(frame.width) * u64::from(frame.height) > 8_388_608
        {
            return Err(CaptureFailure::Limit);
        }
        if frame.rgba.len() != frame.width as usize * frame.height as usize * 4 {
            return Err(CaptureFailure::Encoding);
        }
        let image = RgbaImage::from_raw(frame.width, frame.height, frame.rgba)
            .ok_or(CaptureFailure::Encoding)?;
        let scale = (640.0 / f64::from(frame.width))
            .min(360.0 / f64::from(frame.height))
            .min(1.0);
        let width = ((f64::from(frame.width) * scale) as u32).max(1);
        let height = ((f64::from(frame.height) * scale) as u32).max(1);
        let image = if (width, height) == image.dimensions() {
            image
        } else {
            thumbnail(&image, width, height)
        };
        let mut bytes = Vec::new();
        PngEncoder::new(&mut bytes)
            .write_image(image.as_raw(), width, height, ExtendedColorType::Rgba8)
            .map_err(|_| CaptureFailure::Encoding)?;
        Ok(EncodedPreview {
            bytes,
            width,
            height,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_bounded_png_and_rejects_malformed_buffers() {
        let encoder = PngPreviewEncoder;
        let preview = encoder
            .encode(ScreenshotFrame {
                width: 800,
                height: 400,
                rgba: vec![255; 800 * 400 * 4],
            })
            .unwrap();
        assert_eq!((preview.width, preview.height), (640, 320));
        assert_eq!(&preview.bytes[..8], b"\x89PNG\r\n\x1a\n");
        assert!(matches!(
            encoder.encode(ScreenshotFrame {
                width: 2,
                height: 2,
                rgba: vec![0; 20]
            }),
            Err(CaptureFailure::Encoding)
        ));
    }
}

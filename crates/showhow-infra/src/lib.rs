//! In-memory screenshot asset and thumbnail preparation.

use image::{
    ExtendedColorType, ImageEncoder, RgbaImage, codecs::png::PngEncoder, imageops::thumbnail,
};
use showhow_core::{
    AssetMetadata, CaptureFailure, EncodedPreview, ImageCoordinateSpace, MAX_ASSET_HEIGHT,
    MAX_ASSET_WIDTH, MAX_FRAME_SIDE, ScreenshotAsset, ScreenshotEncoder, ScreenshotFrame,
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
        if frame.dpi == 0 || frame.rgba.len() != frame.width as usize * frame.height as usize * 4 {
            return Err(CaptureFailure::Encoding);
        }
        let (source_width, source_height) = (frame.width, frame.height);
        let source = RgbaImage::from_raw(source_width, source_height, frame.rgba)
            .ok_or(CaptureFailure::Encoding)?;
        let (asset_width, asset_height) = fit(
            source_width,
            source_height,
            MAX_ASSET_WIDTH,
            MAX_ASSET_HEIGHT,
        );
        let asset = if (asset_width, asset_height) == source.dimensions() {
            source
        } else {
            thumbnail(&source, asset_width, asset_height)
        };
        let (width, height) = fit(asset_width, asset_height, 640, 360);
        let mut bytes = Vec::new();
        if (width, height) == asset.dimensions() {
            encode_png(&asset, &mut bytes)?;
        } else {
            encode_png(&thumbnail(&asset, width, height), &mut bytes)?;
        }
        Ok(EncodedPreview {
            bytes,
            width,
            height,
            asset: ScreenshotAsset {
                rgba: asset.into_raw(),
                metadata: AssetMetadata {
                    width: asset_width,
                    height: asset_height,
                    source_width,
                    source_height,
                    dpi: frame.dpi,
                    coordinate_space: ImageCoordinateSpace::TargetWindowPixels,
                },
            },
        })
    }
}

fn fit(width: u32, height: u32, max_width: u32, max_height: u32) -> (u32, u32) {
    let scale = (f64::from(max_width) / f64::from(width))
        .min(f64::from(max_height) / f64::from(height))
        .min(1.0);
    (
        ((f64::from(width) * scale) as u32).max(1),
        ((f64::from(height) * scale) as u32).max(1),
    )
}

fn encode_png(image: &RgbaImage, bytes: &mut Vec<u8>) -> Result<(), CaptureFailure> {
    PngEncoder::new(bytes)
        .write_image(
            image.as_raw(),
            image.width(),
            image.height(),
            ExtendedColorType::Rgba8,
        )
        .map_err(|_| CaptureFailure::Encoding)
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
                dpi: 120,
                rgba: vec![255; 800 * 400 * 4],
            })
            .unwrap();
        assert_eq!((preview.width, preview.height), (640, 320));
        assert_eq!(&preview.bytes[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(preview.asset.metadata.width, 800);
        assert_eq!(preview.asset.metadata.height, 400);
        assert_eq!(preview.asset.metadata.dpi, 120);
        assert_eq!(preview.asset.rgba.len(), 800 * 400 * 4);
        assert!(matches!(
            encoder.encode(ScreenshotFrame {
                width: 2,
                height: 2,
                dpi: 96,
                rgba: vec![0; 20],
            }),
            Err(CaptureFailure::Encoding)
        ));
    }

    #[test]
    fn large_asset_is_bounded_and_small_images_are_not_upscaled() {
        let encoder = PngPreviewEncoder;
        let large = encoder
            .encode(ScreenshotFrame {
                width: 2048,
                height: 1152,
                dpi: 96,
                rgba: vec![0; 2048 * 1152 * 4],
            })
            .unwrap();
        assert_eq!(
            (large.asset.metadata.width, large.asset.metadata.height),
            (1920, 1080)
        );
        assert_eq!(large.asset.metadata.source_width, 2048);
        assert_eq!(large.asset.metadata.source_height, 1152);
        let small = encoder
            .encode(ScreenshotFrame {
                width: 2,
                height: 1,
                dpi: 96,
                rgba: vec![255; 8],
            })
            .unwrap();
        assert_eq!((small.width, small.height), (2, 1));
        assert_eq!(
            (small.asset.metadata.width, small.asset.metadata.height),
            (2, 1)
        );
    }
}

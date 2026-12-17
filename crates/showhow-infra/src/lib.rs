//! In-memory screenshot asset and thumbnail preparation.

use image::{
    ExtendedColorType, ImageBuffer, ImageEncoder, Rgba, RgbaImage, codecs::png::PngEncoder,
    imageops::thumbnail,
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
        let asset = ScreenshotAsset {
            rgba: asset.into_raw(),
            metadata: AssetMetadata {
                click_marker: frame.click_marker,
                width: asset_width,
                height: asset_height,
                source_width,
                source_height,
                dpi: frame.dpi,
                coordinate_space: ImageCoordinateSpace::TargetWindowPixels,
            },
        };
        let bytes = self.thumbnail(&asset, width, height)?;
        Ok(EncodedPreview {
            bytes,
            width,
            height,
            asset,
        })
    }

    fn thumbnail(
        &self,
        asset: &ScreenshotAsset,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, CaptureFailure> {
        let source = asset.metadata;
        if source.width > MAX_ASSET_WIDTH
            || source.height > MAX_ASSET_HEIGHT
            || !(1..=640.min(source.width)).contains(&width)
            || !(1..=360.min(source.height)).contains(&height)
            || asset.rgba.len() != source.width as usize * source.height as usize * 4
        {
            return Err(CaptureFailure::Encoding);
        }
        let mut bytes = Vec::new();
        if (width, height) == (source.width, source.height) {
            encode_png(&asset.rgba, width, height, &mut bytes)?;
        } else {
            let image =
                ImageBuffer::<Rgba<u8>, &[u8]>::from_raw(source.width, source.height, &asset.rgba)
                    .ok_or(CaptureFailure::Encoding)?;
            let scaled = thumbnail(&image, width, height);
            encode_png(scaled.as_raw(), width, height, &mut bytes)?;
        }
        Ok(bytes)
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

fn encode_png(
    rgba: &[u8],
    width: u32,
    height: u32,
    bytes: &mut Vec<u8>,
) -> Result<(), CaptureFailure> {
    PngEncoder::new(bytes)
        .write_image(rgba, width, height, ExtendedColorType::Rgba8)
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
                click_marker: None,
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
                click_marker: None,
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
                click_marker: None,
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
                click_marker: None,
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

#[cfg(test)]
mod redacted_preview_tests {
    use super::*;

    #[test]
    fn sanitized_png_decodes_to_exact_rgba_including_region_edges_and_alpha() {
        let (width, height) = (9, 7);
        let baseline: Vec<u8> = (0..width * height)
            .flat_map(|i| [i as u8, 70, 150, (100 + i) as u8])
            .collect();
        let is_masked = |x, y| {
            ((2..7).contains(&x) && (1..5).contains(&y))
                || ((0..4).contains(&x) && (3..7).contains(&y))
        };
        let mut asset = ScreenshotAsset {
            rgba: baseline.clone(),
            metadata: AssetMetadata {
                click_marker: None,
                width,
                height,
                source_width: width,
                source_height: height,
                dpi: 144,
                coordinate_space: ImageCoordinateSpace::TargetWindowPixels,
            },
        };
        for y in 0..height {
            for x in 0..width {
                if is_masked(x, y) {
                    let index = ((y * width + x) * 4) as usize;
                    asset.rgba[index..index + 4].copy_from_slice(&[0, 0, 0, 255]);
                }
            }
        }
        let bytes = PngPreviewEncoder.thumbnail(&asset, width, height).unwrap();
        let decoded = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
            .unwrap()
            .to_rgba8();
        assert_eq!(decoded.dimensions(), (width, height));
        for (x, y, pixel) in decoded.enumerate_pixels() {
            let index = ((y * width + x) * 4) as usize;
            let expected: &[u8] = if is_masked(x, y) {
                &[0, 0, 0, 255]
            } else {
                &baseline[index..index + 4]
            };
            assert_eq!(pixel.0.as_slice(), expected, "pixel ({x}, {y})");
        }
    }

    #[test]
    fn scaled_png_is_generated_from_the_sanitized_asset() {
        let (width, height) = (800, 400);
        let mut asset = ScreenshotAsset {
            rgba: vec![255; (width * height * 4) as usize],
            metadata: AssetMetadata {
                click_marker: None,
                width,
                height,
                source_width: width,
                source_height: height,
                dpi: 96,
                coordinate_space: ImageCoordinateSpace::TargetWindowPixels,
            },
        };
        for row in asset.rgba.chunks_exact_mut((width * 4) as usize) {
            row[..(width * 2) as usize]
                .as_chunks_mut::<4>()
                .0
                .fill([0, 0, 0, 255]);
        }
        let bytes = PngPreviewEncoder.thumbnail(&asset, 400, 200).unwrap();
        let decoded = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
            .unwrap()
            .to_rgba8();
        assert_eq!(decoded.dimensions(), (400, 200));
        for (_, _, pixel) in decoded.enumerate_pixels().filter(|(x, _, _)| *x < 199) {
            assert_eq!(pixel.0, [0, 0, 0, 255]);
        }
        assert_eq!(decoded.get_pixel(399, 199).0, [255; 4]);
    }
}

mod package;
mod pdf;
pub use package::{export_package, read_package};
mod workflow_store;
pub use pdf::{render_pdf, save_pdf};
pub use workflow_store::FileWorkflowRepository;

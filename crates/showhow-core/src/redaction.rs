use crate::{AppError, ScreenshotAsset, SessionId, workflow::StepId};
use serde::Deserialize;

const MAX_VIEWPORT_SIDE: f64 = 16_384.0;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RedactionCommand {
    pub(crate) session_id: SessionId,
    pub(crate) content_revision: u64,
    pub(crate) step_id: StepId,
    pub(crate) image_id: String,
    pub(crate) confirmed: bool,
    pub(crate) selection: Selection,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Selection {
    pub(crate) viewport: Viewport,
    pub(crate) start: Point,
    pub(crate) end: Point,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Viewport {
    pub(crate) width: f64,
    pub(crate) height: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Point {
    pub(crate) x: f64,
    pub(crate) y: f64,
}

#[derive(Debug, PartialEq, Eq)]
struct PixelRect {
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
}

pub(crate) struct PreparedRedaction {
    pub asset: ScreenshotAsset,
    pub preview_width: u32,
    pub preview_height: u32,
    rect: PixelRect,
}

impl PreparedRedaction {
    pub(crate) fn new(
        selection: &Selection,
        asset: &ScreenshotAsset,
        preview_width: u32,
        preview_height: u32,
    ) -> Result<Self, AppError> {
        if !asset.valid() || preview_width == 0 || preview_height == 0 {
            return Err(AppError::INVALID_REDACTION);
        }
        let rect = selection.map(
            preview_width,
            preview_height,
            asset.metadata.width,
            asset.metadata.height,
        )?;
        Ok(Self {
            asset: asset.clone(),
            preview_width,
            preview_height,
            rect,
        })
    }

    pub(crate) fn apply(&mut self) {
        let stride = self.asset.metadata.width as usize * 4;
        for y in self.rect.top..self.rect.bottom {
            let row = &mut self.asset.rgba
                [y * stride + self.rect.left * 4..y * stride + self.rect.right * 4];
            row.as_chunks_mut::<4>().0.fill([0, 0, 0, 255]);
        }
    }
}

impl Selection {
    fn map(
        &self,
        preview_width: u32,
        preview_height: u32,
        asset_width: u32,
        asset_height: u32,
    ) -> Result<PixelRect, AppError> {
        let Viewport { width, height } = self.viewport;
        if ![width, height]
            .into_iter()
            .all(|side| side.is_finite() && side > 0.0 && side <= MAX_VIEWPORT_SIDE)
            || ![self.start.x, self.end.x, self.start.y, self.end.y]
                .into_iter()
                .all(f64::is_finite)
        {
            return Err(AppError::INVALID_REDACTION);
        }

        // The preview is centered in an object-fit: contain surface. Both the
        // pointer offsets and viewport are CSS pixels, including at high DPI.
        let scale = (width / f64::from(preview_width)).min(height / f64::from(preview_height));
        let image_width = f64::from(preview_width) * scale;
        let image_height = f64::from(preview_height) * scale;
        let left = (width - image_width) / 2.0;
        let top = (height - image_height) / 2.0;
        let x0 = self.start.x.min(self.end.x);
        let x1 = self.start.x.max(self.end.x);
        let y0 = self.start.y.min(self.end.y);
        let y1 = self.start.y.max(self.end.y);
        if !(image_width > 0.0
            && image_height > 0.0
            && left <= x0
            && x0 < x1
            && x1 <= left + image_width
            && top <= y0
            && y0 < y1
            && y1 <= top + image_height)
        {
            return Err(AppError::INVALID_REDACTION);
        }

        let x = |point: f64| {
            ((point - left) / image_width * f64::from(asset_width))
                .clamp(0.0, f64::from(asset_width))
        };
        let y = |point: f64| {
            ((point - top) / image_height * f64::from(asset_height))
                .clamp(0.0, f64::from(asset_height))
        };
        let rect = PixelRect {
            left: x(x0).floor() as usize,
            top: y(y0).floor() as usize,
            right: x(x1).ceil() as usize,
            bottom: y(y1).ceil() as usize,
        };
        if rect.left == rect.right || rect.top == rect.bottom {
            return Err(AppError::INVALID_REDACTION);
        }
        Ok(rect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selection(start: (f64, f64), end: (f64, f64)) -> Selection {
        Selection {
            viewport: Viewport {
                width: 320.0,
                height: 240.0,
            },
            start: Point {
                x: start.0,
                y: start.1,
            },
            end: Point { x: end.0, y: end.1 },
        }
    }

    #[test]
    fn reverse_drag_maps_fractional_edges_through_letterboxing_and_scale() {
        let expected = PixelRect {
            left: 0,
            top: 0,
            right: 639,
            bottom: 319,
        };
        assert_eq!(
            selection((319.1, 199.1), (0.2, 40.2)).map(160, 80, 640, 320),
            Ok(expected)
        );
        assert_eq!(
            selection((0.0, 40.0), (320.0, 200.0)).map(160, 80, 640, 320),
            Ok(PixelRect {
                left: 0,
                top: 0,
                right: 640,
                bottom: 320
            })
        );
        assert_eq!(
            selection((39.0, 0.0), (280.0, 240.0)).map(100, 100, 200, 200),
            Err(AppError::INVALID_REDACTION)
        );
    }

    #[test]
    fn rejects_empty_nonfinite_letterbox_and_out_of_bounds_coordinates() {
        for (start, end) in [
            ((1.0, 80.0), (1.0, 90.0)),
            ((1.0, 39.0), (5.0, 80.0)),
            ((-1.0, 80.0), (10.0, 90.0)),
            ((10.0, 80.0), (321.0, 90.0)),
            ((10.0, 80.0), (20.0, 201.0)),
            ((f64::NAN, 80.0), (20.0, 90.0)),
        ] {
            assert_eq!(
                selection(start, end).map(160, 80, 640, 320),
                Err(AppError::INVALID_REDACTION)
            );
        }
    }
}

use showhow_core::{
    AssetMetadata, ExportControl, ExportSnapshot, ExportStep, ImageCoordinateSpace, ScreenshotAsset,
};

fn main() -> std::process::ExitCode {
    let Some(path) = std::env::args_os().nth(1).map(std::path::PathBuf::from) else {
        eprintln!("Supply an absolute path to a new PDF file.");
        return std::process::ExitCode::FAILURE;
    };
    let mut pixels = Vec::new();
    for y in 0..390 {
        for x in 0..760 {
            let color = match (x, y) {
                (0..760, 0..46) => [24, 55, 69, 255],
                (36..380, 86..159) => [0, 0, 0, 255],
                (36..724, 188..242) => [145, 202, 196, 255],
                (36..570, 267..312) => [186, 216, 236, 255],
                _ => [241, 247, 250, 255],
            };
            pixels.extend_from_slice(&color);
        }
    }
    let workflow = ExportSnapshot {
        title: "Review a sample workspace".into(),
        description: "Synthetic example for offline review. The fixture uses geometric shapes and contains no personal data.".into(),
        steps: vec![
            ExportStep {
                instruction: "Open the sample workspace. Confirm the synthetic token region is covered by the permanent black rectangle. Keep the colored status rows visible.".into(),
                image: Some(ScreenshotAsset {
                    rgba: pixels,
                    metadata: AssetMetadata {
                click_marker: None, width: 760, height: 390, source_width: 760, source_height: 390, dpi: 96, coordinate_space: ImageCoordinateSpace::TargetWindowPixels }
                }),
            },
            ExportStep {
                instruction: "Review the documentation-only checklist. Unicode example: Café, Καλημέρα, Привет.".into(),
                image: None,
            },
            ExportStep {
                instruction: format!("{}\nFinish the review once each item has been checked.",
                    "Check that the instructions are legible, the page margins stay consistent, and the guide preserves the order of the workflow. ".repeat(12)),
                image: None,
            },
        ],
    };
    let control = ExportControl::default();
    match showhow_infra::render_pdf(&workflow, &control, |_, _| {})
        .and_then(|bytes| showhow_infra::save_pdf(&path, &bytes, &control))
    {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{}: {}", error.code, error.message);
            std::process::ExitCode::FAILURE
        }
    }
}

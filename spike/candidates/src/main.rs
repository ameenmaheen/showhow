use image::{ImageFormat, Rgba, RgbaImage};
use printpdf::{
    BuiltinFont, Mm, Op, PdfDocument, PdfFontHandle, PdfPage, PdfSaveOptions, Point, Pt, RawImage,
    TextItem, XObjectTransform,
};
use std::{error::Error, fs, io::Cursor, path::Path};

#[cfg(windows)]
mod external;
#[cfg(windows)]
mod recorder;
#[cfg(windows)]
#[path = "../../windows_probe_lock.rs"]
mod windows_probe_lock;

const MARKER: Rgba<u8> = Rgba([232, 60, 171, 255]);
const MARKER_RGB_TOLERANCE: u8 = 2;
const BLACK: Rgba<u8> = Rgba([0, 0, 0, 255]);

fn matches_marker(pixel: &Rgba<u8>) -> bool {
    pixel[3] == MARKER[3]
        && (0..3).all(|channel| pixel[channel].abs_diff(MARKER[channel]) <= MARKER_RGB_TOLERANCE)
}

fn capture_fixture(window: &xcap::Window, folder: &Path) -> Result<RgbaImage, Box<dyn Error>> {
    println!(
        "XCap bounds: x={:?} y={:?} width={:?} height={:?} minimized={:?}",
        window.x(),
        window.y(),
        window.width(),
        window.height(),
        window.is_minimized()
    );
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::{
            HiDpi::GetDpiForWindow,
            WindowsAndMessaging::{GetWindowInfo, WINDOWINFO},
        };
        let hwnd = window.id()? as usize as _;
        let mut info = WINDOWINFO {
            cbSize: std::mem::size_of::<WINDOWINFO>() as u32,
            ..Default::default()
        };
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        if unsafe { GetWindowInfo(hwnd, &mut info) } != 0 {
            let outer = info.rcWindow;
            let client = info.rcClient;
            println!(
                "Win32 window DPI={dpi}; outer=({}, {}, {}, {}); client=({}, {}, {}, {})",
                outer.left,
                outer.top,
                outer.right,
                outer.bottom,
                client.left,
                client.top,
                client.right,
                client.bottom
            );
        } else {
            println!(
                "Win32 window DPI={dpi}; GetWindowInfo failed: {}",
                std::io::Error::last_os_error()
            );
        }
    }
    let image = window.capture_image()?;
    fs::create_dir_all(folder)?;
    let diagnostic = folder.join("synthetic-capture-diagnostic.png");
    image.save_with_format(&diagnostic, ImageFormat::Png)?;
    let (width, height) = image.dimensions();
    let mut exact = 0;
    let mut rgb_only = 0;
    let mut candidates = 0;
    let mut nearest: Option<(u16, u32, u32, [u8; 4])> = None;
    for (x, y, pixel) in image.enumerate_pixels() {
        let distance = (0..3)
            .map(|channel| u16::from(pixel[channel].abs_diff(MARKER[channel])))
            .sum::<u16>();
        if nearest.is_none_or(|(best, ..)| distance < best) {
            nearest = Some((distance, x, y, pixel.0));
        }
        if *pixel == MARKER {
            exact += 1;
        } else if distance == 0 {
            rgb_only += 1;
        }
        candidates += usize::from(matches_marker(pixel));
    }
    println!(
        "Captured {width}x{height}; diagnostic: {}",
        diagnostic.display()
    );
    println!(
        "Marker RGBA={:?}; exact={exact}; RGB-only={rgb_only}; candidates={candidates} at tolerance ±{MARKER_RGB_TOLERANCE} per RGB channel; closest RGB (distance, x, y, RGBA)={nearest:?}; region limits right<={} bottom<={} marker_width<={} marker_height<={}",
        MARKER.0,
        width / 2,
        height / 2,
        width / 5,
        height / 5
    );
    Ok(image)
}

fn redact(image: &RgbaImage) -> Result<(RgbaImage, [u32; 4]), &'static str> {
    let (width, height) = image.dimensions();
    let mut bounds = [width, height, 0, 0];
    let mut candidates = 0u64;
    for (x, y, _) in image
        .enumerate_pixels()
        .filter(|(_, _, pixel)| matches_marker(pixel))
    {
        candidates += 1;
        bounds = [
            bounds[0].min(x),
            bounds[1].min(y),
            bounds[2].max(x + 1),
            bounds[3].max(y + 1),
        ];
    }
    let [left, top, right, bottom] = bounds;
    if left >= right
        || top >= bottom
        || right > width / 2
        || bottom > height / 2
        || right - left > width / 5
        || bottom - top > height / 5
    {
        return Err("Synthetic marker missing or outside the small northwest test region");
    }
    if right - left < 2
        || bottom - top < 2
        || candidates != u64::from(right - left) * u64::from(bottom - top)
    {
        return Err("Synthetic marker is ambiguous: expected one solid rectangle");
    }
    let mut redacted = image.clone();
    for y in top..bottom {
        for x in left..right {
            redacted.put_pixel(x, y, BLACK);
        }
    }
    Ok((redacted, bounds))
}

fn fixture() -> RgbaImage {
    let colors = [
        [201, 235, 255, 255],
        [201, 242, 189, 255],
        [255, 241, 166, 255],
        [241, 209, 255, 255],
    ];
    RgbaImage::from_fn(320, 200, |x, y| {
        if (52..92).contains(&x) && (28..52).contains(&y) {
            return MARKER;
        }
        Rgba(colors[usize::from(x >= 160) + 2 * usize::from(y >= 100)])
    })
}

fn export(original: RgbaImage, folder: &Path) -> Result<(), Box<dyn Error>> {
    let (image, [left, top, right, bottom]) = redact(&original)?;
    let (width, height) = image.dimensions();
    let mut png = Cursor::new(Vec::new());
    image.write_to(&mut png, ImageFormat::Png)?;
    let decoded =
        image::load_from_memory_with_format(png.get_ref(), ImageFormat::Png)?.into_rgba8();
    if decoded.dimensions() != original.dimensions()
        || decoded.enumerate_pixels().any(|(x, y, p)| {
            let inside = (left..right).contains(&x) && (top..bottom).contains(&y);
            *p != if inside {
                BLACK
            } else {
                *original.get_pixel(x, y)
            }
        })
    {
        return Err("Redacted PNG pixel verification failed".into());
    }
    println!(
        "Pixel verification PASS: rectangle [{left}, {top}, {right}, {bottom}) is opaque black; all outside pixels unchanged."
    );
    let mut warnings = Vec::new();
    let raw = RawImage::decode_from_bytes(png.get_ref(), &mut warnings)?;
    let mut doc = PdfDocument::new("ShowHow feasibility guide");
    let id = doc.add_image(&raw);
    let ops = vec![
        Op::StartTextSection,
        Op::SetFont {
            font: PdfFontHandle::Builtin(BuiltinFont::Helvetica),
            size: Pt(16.0),
        },
        Op::SetTextCursor {
            pos: Point::new(Mm(15.0), Mm(270.0)),
        },
        Op::ShowText {
            items: vec![TextItem::Text(
                "Step 1. Review the redacted test image.".into(),
            )],
        },
        Op::EndTextSection,
        Op::UseXobject {
            id,
            transform: XObjectTransform {
                translate_x: Some(Pt(42.0)),
                translate_y: Some(Pt(200.0)),
                dpi: Some((width as f32).max(height as f32) / 6.0),
                ..Default::default()
            },
        },
    ];
    let pdf = doc
        .with_pages(vec![PdfPage::new(Mm(210.0), Mm(297.0), ops)])
        .save(&PdfSaveOptions::default(), &mut warnings);
    if !pdf.starts_with(b"%PDF-") {
        return Err("PDF export failed".into());
    }
    fs::create_dir_all(folder)?;
    original.save_with_format(folder.join("unredacted.png"), ImageFormat::Png)?;
    fs::write(folder.join("redacted.png"), png.into_inner())?;
    fs::write(folder.join("guide.pdf"), pdf)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let mut folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/feasibility-output");
    let image =
        match (args.next().as_deref(), args.next(), args.next()) {
            (Some("--fixture"), None, None) => fixture(),
            #[cfg(windows)]
            (Some("--external-replay"), None, None) => return external::replay(),
            #[cfg(windows)]
            (Some("--external-target"), Some(token), None) => return external::target(&token),
            (Some(mode @ ("--capture" | "--record")), Some(pid), None) => {
                let pid = pid.parse()?;
                let windows = xcap::Window::all()?;
                let window = windows
                    .iter()
                    .find(|window| {
                        window.pid().ok() == Some(pid)
                            && window.title().is_ok_and(|title| {
                                title
                                    == if mode == "--capture" {
                                        "ShowHow Synthetic Capture Fixture"
                                    } else {
                                        "ShowHow Feasibility Spike"
                                    }
                            })
                    })
                    .ok_or("ShowHow test window not found for that PID")?;
                #[cfg(windows)]
                if mode == "--record" {
                    return recorder::record(window.clone(), &folder);
                }
                if mode != "--capture" {
                    return Err("global recording requires Windows".into());
                }
                folder = folder.join("live-capture");
                capture_fixture(window, &folder)?
            }
            _ => return Err(
                "use --fixture, --capture <test PID>, --record <test PID>, or --external-replay"
                    .into(),
            ),
        };
    export(image, &folder)?;
    println!(
        "Wrote unredacted.png, redacted.png and guide.pdf to {}",
        folder.display()
    );
    Ok(())
}

#[cfg(test)]
#[test]
fn redaction_rejects_missing_and_out_of_region_markers() {
    let mut image = RgbaImage::from_pixel(320, 200, BLACK);
    image.put_pixel(10, 10, Rgba([232, 60, 171, 254]));
    assert!(redact(&image).is_err());
    image.put_pixel(160, 20, MARKER);
    assert!(redact(&image).is_err());
    image.put_pixel(160, 20, BLACK);
    for x in 10..75 {
        image.put_pixel(x, 20, MARKER);
    }
    assert!(redact(&image).is_err());
}

#[cfg(test)]
#[test]
fn redaction_accepts_observed_windows_marker_colors() {
    let bounds = [41, 81, 102, 102];
    let original = RgbaImage::from_fn(795, 628, |x, y| {
        if (41..102).contains(&x) && (81..102).contains(&y) {
            if x == 41 {
                Rgba([230, 59, 169, 255])
            } else {
                Rgba([230, 61, 170, 255])
            }
        } else {
            Rgba([229, 60, 171, 255])
        }
    });
    let (redacted, actual) = redact(&original).unwrap();
    assert_eq!(actual, bounds);
    for (x, y, pixel) in redacted.enumerate_pixels() {
        let inside = (41..102).contains(&x) && (81..102).contains(&y);
        assert_eq!(
            *pixel,
            if inside {
                BLACK
            } else {
                *original.get_pixel(x, y)
            }
        );
    }
}

#[cfg(test)]
#[test]
fn redaction_rejects_multiple_candidates_and_translucent_holes() {
    let mut image = fixture();
    image.put_pixel(100, 45, Rgba([230, 61, 170, 255]));
    assert_eq!(
        redact(&image).unwrap_err(),
        "Synthetic marker is ambiguous: expected one solid rectangle"
    );
    image.put_pixel(100, 45, BLACK);
    image.put_pixel(55, 35, Rgba([230, 61, 170, 254]));
    assert_eq!(
        redact(&image).unwrap_err(),
        "Synthetic marker is ambiguous: expected one solid rectangle"
    );
}

#[cfg(all(test, windows))]
#[test]
fn desktop_probe_lock_rejects_concurrent_recording_or_replay() {
    use windows_probe_lock::DesktopProbeLock;
    let active = DesktopProbeLock::acquire().expect("fixture lock available");
    assert!(
        std::thread::spawn(|| DesktopProbeLock::acquire().is_err())
            .join()
            .unwrap()
    );
    drop(active);
    assert!(DesktopProbeLock::acquire().is_ok());
}

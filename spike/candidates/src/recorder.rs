use rdev::{Button, EventType, Key};
use showhow_candidate_probe::{Action, Phase, Session, pack, to_string};
use std::{error::Error, fs, path::Path, sync::Mutex, time::Instant};
use windows_sys::Win32::{
    Foundation::POINT,
    UI::WindowsAndMessaging::{
        GA_ROOT, GetAncestor, GetCursorPos, GetForegroundWindow, WindowFromPoint,
    },
};

pub fn record(window: xcap::Window, folder: &Path) -> Result<(), Box<dyn Error>> {
    let _probe = crate::windows_probe_lock::DesktopProbeLock::acquire()?;
    let id = window.id()?;
    fs::create_dir_all(folder)?;
    let folder = folder.to_path_buf();
    let mut session = Session::new();
    session.change(Phase::Recording);
    let state = Mutex::new(session);
    let started = Instant::now();
    println!("RECORDING. F6 pauses, F7 resumes, F9 stops. Focus the ShowHow test window.");
    rdev::listen(move |event| {
        let mut session = state.lock().unwrap();
        match event.event_type {
            EventType::KeyPress(Key::F9) => {
                let before = session.phase();
                session.change(Phase::Reviewing);
                println!("+{}ms F9 {before:?} -> {:?}", started.elapsed().as_millis(), session.phase());
                let result = (|| -> Result<(), Box<dyn Error>> {
                    let workflow = session.reviewed_workflow().ok_or("recording unavailable")?;
                    fs::write(folder.join("recording.json"), to_string(&workflow)?)?;
                    fs::write(folder.join("recording.showhow"), pack(&workflow)?)?;
                    Ok(())
                })();
                if let Err(error) = result {
                    eprintln!("Recording export failed: {error}");
                    std::process::exit(1);
                }
                println!("STOPPED. Review recording.json in {}", folder.display());
                std::process::exit(0);
            }
            EventType::KeyPress(key @ (Key::F6 | Key::F7)) => {
                let before = session.phase();
                session.change(if key == Key::F6 { Phase::Paused } else { Phase::Recording });
                println!("+{}ms {key:?} {before:?} -> {:?}", started.elapsed().as_millis(), session.phase());
            }
            EventType::KeyPress(Key::F8) | EventType::ButtonPress(Button::Left) => {
                let click = matches!(event.event_type, EventType::ButtonPress(_));
                let action = if click { Action::ClickTarget {} } else { Action::F8 {} };
                let (foreground_matches, hit_target) = target_matches(id, click);
                let accepted = foreground_matches && hit_target.unwrap_or(true) && session.capture(action);
                println!("+{}ms {action:?} state={:?} foreground_matches={foreground_matches} hit_target={hit_target:?} accepted={accepted}", started.elapsed().as_millis(), session.phase());
            }
            _ => {}
        }
    })
    .map_err(|error| format!("global input listener failed: {error:?}").into())
}

fn target_matches(id: u32, click: bool) -> (bool, Option<bool>) {
    // Read-only Win32 queries against the selected test window.
    unsafe {
        let foreground = GetForegroundWindow();
        let foreground_matches = !foreground.is_null() && foreground as usize as u32 == id;
        let mut point = POINT { x: 0, y: 0 };
        let hit = click.then(|| {
            GetCursorPos(&mut point) != 0
                && GetAncestor(WindowFromPoint(point), GA_ROOT) as usize as u32 == id
        });
        (foreground_matches, hit)
    }
}

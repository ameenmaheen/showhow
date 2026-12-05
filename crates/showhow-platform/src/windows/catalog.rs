use showhow_core::{AppError, RecordingTarget, TargetId, WindowCatalog};
use std::{path::Path, sync::Mutex};
use windows_sys::Win32::{
    Foundation::{CloseHandle, FILETIME, HANDLE, HWND, LPARAM, RECT, WAIT_TIMEOUT},
    System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW, SYNCHRONIZATION_SYNCHRONIZE, WaitForSingleObject,
    },
    UI::WindowsAndMessaging::{
        EnumWindows, GWL_EXSTYLE, GetClientRect, GetWindowLongPtrW, GetWindowThreadProcessId,
        IsWindowVisible, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    },
};

const MAX_TARGETS: usize = 128;
const MAX_VISITED: usize = 512;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Identity {
    handle: usize,
    pub pid: u32,
    pub thread: u32,
    created: u64,
}

impl Identity {
    pub fn hwnd(self) -> HWND {
        self.handle as HWND
    }

    pub fn matches(self) -> bool {
        let mut pid = 0;
        // Win32 uses the HWND as an opaque value and writes to the local PID.
        let thread = unsafe { GetWindowThreadProcessId(self.hwnd(), &mut pid) };
        thread == self.thread && pid == self.pid
    }

    pub fn open_process(self) -> Result<TargetProcess, AppError> {
        // Open a query-and-wait handle to pin the process identity for this session.
        let handle = unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZATION_SYNCHRONIZE,
                0,
                self.pid,
            )
        };
        if handle.is_null() {
            return Err(AppError::INVALID_TARGET);
        }
        let process = TargetProcess(handle);
        if creation_time(handle) != Some(self.created) || !process.alive() {
            return Err(AppError::INVALID_TARGET);
        }
        self.validate()?;
        Ok(process)
    }

    pub fn validate(self) -> Result<(), AppError> {
        if self.matches()
            // The handle is opaque. Win32 validates it before querying visibility.
            && unsafe { IsWindowVisible(self.hwnd()) != 0 }
        {
            Ok(())
        } else {
            Err(AppError::INVALID_TARGET)
        }
    }
}

pub(super) struct TargetProcess(HANDLE);

impl TargetProcess {
    pub fn alive(&self) -> bool {
        // A zero-time wait on the retained process handle never blocks the worker.
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_TIMEOUT }
    }
}

impl Drop for TargetProcess {
    fn drop(&mut self) {
        // This owner holds exactly one process handle.
        unsafe { CloseHandle(self.0) };
    }
}

#[derive(Default)]
struct Catalog {
    generation: u64,
    identities: Vec<Identity>,
}

#[derive(Default)]
pub struct WindowsRecording {
    catalog: Mutex<Catalog>,
}

impl WindowsRecording {
    pub(super) fn resolve(&self, id: &TargetId) -> Result<Identity, AppError> {
        let (generation, index) = id.0.split_once('-').ok_or(AppError::INVALID_TARGET)?;
        let generation = generation
            .parse::<u64>()
            .map_err(|_| AppError::INVALID_TARGET)?;
        let index = index
            .parse::<usize>()
            .map_err(|_| AppError::INVALID_TARGET)?;
        let identity = {
            let catalog = self.catalog.lock().map_err(|_| AppError::INTERNAL)?;
            if catalog.generation != generation {
                return Err(AppError::INVALID_TARGET);
            }
            *catalog
                .identities
                .get(index)
                .ok_or(AppError::INVALID_TARGET)?
        };
        identity.validate()?;
        Ok(identity)
    }
}

#[derive(Default)]
struct Discovery {
    items: Vec<(Identity, String)>,
    visited: usize,
    capped: bool,
}

impl WindowCatalog for WindowsRecording {
    fn discover(&self) -> Result<Vec<RecordingTarget>, AppError> {
        let mut found = Discovery::default();
        // EnumWindows invokes the callback synchronously with this live stack pointer.
        let ok = unsafe { EnumWindows(Some(visit), (&mut found as *mut Discovery) as LPARAM) };
        if ok == 0 && !found.capped {
            return Err(AppError::DISCOVERY);
        }
        let mut catalog = self.catalog.lock().map_err(|_| AppError::INTERNAL)?;
        catalog.generation += 1;
        let generation = catalog.generation;
        catalog.identities.clear();
        Ok(found
            .items
            .into_iter()
            .enumerate()
            .map(|(index, (identity, label))| {
                catalog.identities.push(identity);
                RecordingTarget {
                    id: TargetId(format!("{generation}-{index}")),
                    display_name: format!("{label} (window {})", index + 1),
                }
            })
            .collect())
    }
}

unsafe extern "system" fn visit(hwnd: HWND, context: LPARAM) -> i32 {
    // Only EnumWindows calls this with the exclusive pointer supplied above.
    let found = unsafe { &mut *(context as *mut Discovery) };
    found.visited += 1;
    if found.visited > MAX_VISITED || found.items.len() >= MAX_TARGETS {
        found.capped = true;
        return 0;
    }
    if let Some(item) = inspect(hwnd) {
        found.items.push(item);
    }
    1
}

fn inspect(hwnd: HWND) -> Option<(Identity, String)> {
    let mut pid = 0;
    let mut rect = RECT::default();
    // Read-only queries using local output pointers.
    let thread = unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if thread == 0 || pid == std::process::id() {
        return None;
    }
    let suitable = unsafe {
        IsWindowVisible(hwnd) != 0
            && GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) as isize
                == 0
            && GetClientRect(hwnd, &mut rect) != 0
    };
    if !suitable || rect.right <= 0 || rect.bottom <= 0 {
        return None;
    }
    let (created, label) = process_info(pid)?;
    if label.eq_ignore_ascii_case("showhow-app.exe") {
        return None;
    }
    Some((
        Identity {
            handle: hwnd as usize,
            pid,
            thread,
            created,
        },
        label,
    ))
}

fn creation_time(handle: HANDLE) -> Option<u64> {
    let mut created = FILETIME::default();
    let mut exited = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // GetProcessTimes writes only to the four initialized local outputs.
    let ok = unsafe { GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user) };
    (ok != 0)
        .then_some((u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime))
}

fn process_info(pid: u32) -> Option<(u64, String)> {
    let mut buffer = [0u16; 1024];
    let mut len = buffer.len() as u32;
    // Query-only access. All output buffers are local and the handle is closed on both paths.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let process = TargetProcess(handle);
    let created = creation_time(process.0)?;
    if unsafe { QueryFullProcessImageNameW(process.0, 0, buffer.as_mut_ptr(), &mut len) } == 0 {
        return None;
    }
    let path = String::from_utf16_lossy(buffer.get(..len as usize)?);
    let label = Path::new(&path).file_name()?.to_str()?;
    let label: String = label.chars().filter(|c| !c.is_control()).take(80).collect();
    Some((created, label))
}

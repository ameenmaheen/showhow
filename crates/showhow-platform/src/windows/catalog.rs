use showhow_core::{AppError, ClickProfile, RecordingTarget, TargetId, WindowCatalog};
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

/// Backend-only identity captured by the external replay catalog.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ExternalReplayTarget {
    identity: Identity,
    calculator_child: Option<Identity>,
    #[cfg(test)]
    fixture: bool,
}

#[derive(Default)]
struct ReplaySelections {
    generation: u64,
    targets: Vec<ExternalReplayTarget>,
}

#[derive(Default)]
pub struct ReplayCatalog(Mutex<ReplaySelections>);

impl ReplayCatalog {
    pub fn discover(&self) -> Result<Vec<RecordingTarget>, AppError> {
        let mut catalog = self.0.lock().map_err(|_| AppError::INTERNAL)?;
        catalog.generation = catalog
            .generation
            .checked_add(1)
            .ok_or(AppError::INTERNAL)?;
        catalog.targets.clear();
        for profile in [
            ClickProfile::ExcelWorksheet,
            ClickProfile::WindowsCalculator,
        ] {
            catalog.targets.extend(qualified_window(profile)?);
        }
        Ok(catalog
            .targets
            .iter()
            .map(|target| RecordingTarget {
                id: target.selection_id(catalog.generation),
                display_name: target.display_name().into(),
            })
            .collect())
    }

    pub fn resolve(&self, id: &TargetId) -> Result<ExternalReplayTarget, AppError> {
        let catalog = self.0.lock().map_err(|_| AppError::INTERNAL)?;
        let target = catalog
            .targets
            .iter()
            .copied()
            .find(|target| target.selection_id(catalog.generation) == *id)
            .ok_or(AppError::STALE)?;
        target.validate_selection()?;
        Ok(target)
    }
}

impl ExternalReplayTarget {
    pub fn profile(self) -> ClickProfile {
        if self.calculator_child.is_some() {
            ClickProfile::WindowsCalculator
        } else {
            ClickProfile::ExcelWorksheet
        }
    }

    pub fn display_name(self) -> &'static str {
        match self.profile() {
            ClickProfile::WindowsCalculator => "Windows Calculator",
            _ => "Microsoft Excel (single workbook window)",
        }
    }

    fn selection_id(self, generation: u64) -> TargetId {
        let kind = if self.calculator_child.is_some() {
            "calculator"
        } else {
            "excel"
        };
        TargetId(format!("external-{kind}-{generation}"))
    }

    pub(super) fn calculator_content(self) -> Option<HWND> {
        self.calculator_child.map(Identity::hwnd)
    }

    #[cfg(test)]
    pub(super) fn fixture(hwnd: HWND) -> Option<Self> {
        Some(Self {
            identity: inspect(hwnd)?.0,
            calculator_child: None,
            fixture: true,
        })
    }

    #[cfg(test)]
    pub(super) fn is_fixture(self) -> bool {
        self.fixture
    }

    pub(super) fn hwnd(self) -> HWND {
        self.identity.hwnd()
    }

    pub(super) fn thread_identity(self) -> (u32, u32) {
        (self.identity.pid, self.identity.thread)
    }

    pub(super) fn matches_content(self) -> bool {
        self.identity.matches() && self.calculator_child.is_none_or(Identity::matches)
    }

    pub(super) fn open(self) -> Result<TargetProcess, AppError> {
        #[cfg(test)]
        if self.fixture {
            return self.identity.open_process();
        }
        self.validate_selection()?;
        self.identity.open_process()
    }

    pub(super) fn validate(self) -> bool {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let hwnd = self.hwnd();
        #[cfg(test)]
        if self.fixture {
            return self.identity.validate().is_ok();
        }
        self.identity.validate().is_ok()
            && self.calculator_child.map_or_else(
                || excel_class(hwnd),
                |child| calculator_child(hwnd) == Some(child),
            )
            && unsafe {
                GetAncestor(hwnd, GA_ROOT) == hwnd
                    && GetWindow(hwnd, GW_OWNER).is_null()
                    && IsIconic(hwnd) == 0
                    && windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(hwnd) != 0
            }
    }

    fn validate_selection(self) -> Result<(), AppError> {
        if qualified_window(self.profile())? == Some(self) && self.validate() {
            Ok(())
        } else {
            Err(AppError::INVALID_TARGET)
        }
    }
}

fn qualified_window(profile: ClickProfile) -> Result<Option<ExternalReplayTarget>, AppError> {
    let mut found = Discovery::default();
    // EnumWindows calls the callback synchronously with the live stack pointer.
    let ok = unsafe { EnumWindows(Some(visit), (&mut found as *mut Discovery) as LPARAM) };
    if ok == 0 || found.capped {
        return Err(AppError::DISCOVERY);
    }
    let mut candidates = found.items.into_iter().filter_map(|(identity, label)| {
        let calculator_child = match profile {
            ClickProfile::ExcelWorksheet
                if label.eq_ignore_ascii_case("EXCEL.EXE") && excel_class(identity.hwnd()) =>
            {
                None
            }
            ClickProfile::WindowsCalculator
                if label.eq_ignore_ascii_case("ApplicationFrameHost.exe") =>
            {
                Some(calculator_child(identity.hwnd())?)
            }
            _ => return None,
        };
        Some(ExternalReplayTarget {
            identity,
            calculator_child,
            #[cfg(test)]
            fixture: false,
        })
    });
    let Some(target) = candidates.next() else {
        return Ok(None);
    };
    if candidates.next().is_some() {
        return Ok(None);
    }
    let Ok(process) = target.identity.open_process() else {
        return Ok(None);
    };
    let profile_matches = match profile {
        ClickProfile::ExcelWorksheet => excel_profile(&process),
        ClickProfile::WindowsCalculator => calculator_frame_host(&process),
        ClickProfile::Unknown => false,
    };
    Ok((target.validate() && profile_matches && standard_integrity(&process)).then_some(target))
}

pub(super) fn recording_profile(identity: Identity) -> Option<ExternalReplayTarget> {
    [
        ClickProfile::ExcelWorksheet,
        ClickProfile::WindowsCalculator,
    ]
    .into_iter()
    .filter_map(|profile| qualified_window(profile).ok().flatten())
    .find(|target| target.identity == identity)
}

fn calculator_child(root: HWND) -> Option<Identity> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowExW, GA_ROOT, GetAncestor};
    let class: Vec<u16> = "Windows.UI.Core.CoreWindow"
        .encode_utf16()
        .chain([0])
        .collect();
    let child =
        unsafe { FindWindowExW(root, std::ptr::null_mut(), class.as_ptr(), std::ptr::null()) };
    if child.is_null()
        || unsafe {
            !FindWindowExW(root, child, class.as_ptr(), std::ptr::null()).is_null()
                || GetAncestor(child, GA_ROOT) != root
                || IsWindowVisible(child) == 0
        }
    {
        return None;
    }
    let mut pid = 0;
    let thread = unsafe { GetWindowThreadProcessId(child, &mut pid) };
    if thread == 0 {
        return None;
    }
    let (created, _) = process_info(pid)?;
    let identity = Identity {
        handle: child as usize,
        pid,
        thread,
        created,
    };
    let process = identity.open_process().ok()?;
    let mut name = [0u16; 128];
    let mut len = name.len() as u32;
    let result = unsafe {
        windows_sys::Win32::Storage::Packaging::Appx::GetApplicationUserModelId(
            process.0,
            &mut len,
            name.as_mut_ptr(),
        )
    };
    if result != 0
        || !name.get(..len as usize)?.iter().copied().eq(
            "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"
                .encode_utf16()
                .chain([0]),
        )
        || !integrity_allowed(&process, true)
    {
        return None;
    }
    Some(identity)
}

fn calculator_frame_host(process: &TargetProcess) -> bool {
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
    let mut system = [0u16; 260];
    let len = unsafe { GetSystemDirectoryW(system.as_mut_ptr(), system.len() as u32) };
    if len == 0 || len as usize >= system.len() {
        return false;
    }
    let mut image = [0u16; 1024];
    let mut image_len = image.len() as u32;
    if unsafe { QueryFullProcessImageNameW(process.0, 0, image.as_mut_ptr(), &mut image_len) } == 0
    {
        return false;
    }
    String::from_utf16_lossy(&image[..image_len as usize]).eq_ignore_ascii_case(&format!(
        "{}\\ApplicationFrameHost.exe",
        String::from_utf16_lossy(&system[..len as usize])
    ))
}

fn excel_class(hwnd: HWND) -> bool {
    let mut class = [0u16; 32];
    let count = unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::GetClassNameW(
            hwnd,
            class.as_mut_ptr(),
            class.len() as i32,
        )
    };
    count == 6 && class[..6].iter().copied().eq("XLMAIN".encode_utf16())
}

fn excel_profile(process: &TargetProcess) -> bool {
    use windows_sys::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;
    let mut windows = [0u16; 260];
    let len = unsafe { GetSystemWindowsDirectoryW(windows.as_mut_ptr(), windows.len() as u32) };
    let Some(windows) = windows.get(..len as usize) else {
        return false;
    };
    let windows = String::from_utf16_lossy(windows);
    let Some(drive) = windows.get(..2).filter(|p| p.ends_with(':')) else {
        return false;
    };
    let mut image = [0u16; 1024];
    let mut len = image.len() as u32;
    if unsafe { QueryFullProcessImageNameW(process.0, 0, image.as_mut_ptr(), &mut len) } == 0 {
        return false;
    }
    let Some(image) = image.get(..len as usize) else {
        return false;
    };
    let image = String::from_utf16_lossy(image);
    ["Program Files", "Program Files (x86)"]
        .iter()
        .any(|directory| {
            image.eq_ignore_ascii_case(&format!(
                r"{drive}\{directory}\Microsoft Office\root\Office16\EXCEL.EXE"
            ))
        })
}

fn standard_integrity(process: &TargetProcess) -> bool {
    integrity_allowed(process, false)
}

fn integrity_allowed(process: &TargetProcess, allow_low: bool) -> bool {
    use std::ptr::null_mut;
    use windows_sys::Win32::{Security::*, System::Threading::OpenProcessToken};
    let mut token = null_mut();
    if unsafe { OpenProcessToken(process.0, TOKEN_QUERY, &mut token) } == 0 {
        return false;
    }
    let token = TargetProcess(token);
    // usize storage gives TOKEN_MANDATORY_LABEL native alignment. The returned
    // SID pointer is owned by this live output buffer on successful query.
    let mut buffer = [0usize; 32];
    let mut returned = 0;
    unsafe {
        if GetTokenInformation(
            token.0,
            TokenIntegrityLevel,
            buffer.as_mut_ptr().cast(),
            size_of_val(&buffer) as u32,
            &mut returned,
        ) == 0
        {
            return false;
        }
        let label = &*buffer.as_ptr().cast::<TOKEN_MANDATORY_LABEL>();
        if label.Label.Sid.is_null() || IsValidSid(label.Label.Sid) == 0 {
            return false;
        }
        let count = *GetSidSubAuthorityCount(label.Label.Sid);
        if count == 0 {
            return false;
        }
        let level = *GetSidSubAuthority(label.Label.Sid, u32::from(count - 1));
        level == 0x2000 || (allow_low && level == 0x1000)
    }
}

#[cfg(test)]
mod replay_tests {
    use super::*;

    #[test]
    #[ignore = "requires a single Windows Calculator window on the interactive desktop"]
    fn live_calculator_discovery_resolves_packaged_content() {
        let catalog = ReplayCatalog::default();
        let targets = catalog.discover().unwrap();
        let calculator = targets
            .iter()
            .find(|target| target.display_name == "Windows Calculator")
            .expect("open one standard Calculator window");
        let target = catalog.resolve(&calculator.id).unwrap();
        assert_eq!(target.profile(), ClickProfile::WindowsCalculator);
        assert!(target.calculator_content().is_some());
        assert!(target.validate());
        let _ = catalog.discover().unwrap();
        assert!(catalog.resolve(&calculator.id).is_err());
    }
}

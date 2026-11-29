use std::ptr::null;
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0},
    System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject},
};

pub struct DesktopProbeLock(HANDLE);

impl DesktopProbeLock {
    pub fn acquire() -> Result<Self, String> {
        let name: Vec<u16> = "Local\\ShowHowFeasibilityInputProbe"
            .encode_utf16()
            .chain([0])
            .collect();
        let handle = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
        if handle.is_null() {
            return Err("Could not create the desktop probe lock".into());
        }
        match unsafe { WaitForSingleObject(handle, 0) } {
            WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Self(handle)),
            _ => {
                unsafe { CloseHandle(handle) };
                Err("A ShowHow recording or replay probe is already active".into())
            }
        }
    }
}

impl Drop for DesktopProbeLock {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}

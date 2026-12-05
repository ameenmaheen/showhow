use showhow_core::{AppError, SessionLease, SessionLock};
use std::ptr::null;
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject},
};

pub struct WindowsSessionLock;

struct Lease {
    handle: HANDLE,
    owned: bool,
}

impl SessionLock for WindowsSessionLock {
    fn acquire(&self) -> Result<Box<dyn SessionLease>, AppError> {
        let name: Vec<u16> = "Local\\ShowHow.Production.DesktopSession"
            .encode_utf16()
            .chain([0])
            .collect();
        // The name is NUL terminated; acquisition and release run on the same worker.
        let handle = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
        if handle.is_null() {
            return Err(AppError::LOCK_FAILED);
        }
        let mut lease = Lease {
            handle,
            owned: false,
        };
        match unsafe { WaitForSingleObject(handle, 0) } {
            WAIT_OBJECT_0 => {
                lease.owned = true;
                Ok(Box::new(lease))
            }
            WAIT_ABANDONED => {
                lease.owned = true;
                lease.release()?;
                Err(AppError::LOCK_ABANDONED)
            }
            WAIT_TIMEOUT => Err(AppError::LOCK_BUSY),
            _ => Err(AppError::LOCK_FAILED),
        }
    }
}

impl SessionLease for Lease {
    fn release(&mut self) -> Result<(), AppError> {
        // The worker acquired this mutex. Retry is safe after ownership has been released.
        if self.owned && unsafe { ReleaseMutex(self.handle) } == 0 {
            return Err(AppError::CLEANUP);
        }
        self.owned = false;
        Ok(())
    }

    fn abandon(&mut self) {
        // On process shutdown, leave failed ownership for the OS to reclaim.
        self.owned = false;
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        let _ = self.release();
        // Each successful CreateMutexW owns one handle.
        unsafe { CloseHandle(self.handle) };
    }
}

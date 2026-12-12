use showhow_core::ReplayError;
use std::ptr::null_mut;
use windows_sys::Win32::{
    Devices::Display::*,
    Foundation::{ERROR_SUCCESS, HWND, LUID},
    UI::{
        HiDpi::{GetDpiForSystem, GetDpiForWindow},
        WindowsAndMessaging::{GetSystemMetrics, SM_CMONITORS, SM_CXSCREEN, SM_CYSCREEN},
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DisplayConfiguration {
    pub(super) size: (i32, i32),
    dpi: (u32, u32),
    source: ((u32, i32), u32),
    target: ((u32, i32), u32),
    signal_size: (u32, u32),
    orientation: (i32, i32),
    refresh: (u32, u32),
    output: i32,
}

impl DisplayConfiguration {
    pub(super) fn read(hwnd: HWND) -> Result<Self, ReplayError> {
        let size = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        let dpi = unsafe { (GetDpiForWindow(hwnd), GetDpiForSystem()) };
        if unsafe { GetSystemMetrics(SM_CMONITORS) } != 1
            || !(1..=65_536).contains(&size.0)
            || !(1..=65_536).contains(&size.1)
            || dpi.0 == 0
            || dpi.1 == 0
        {
            return Err(ReplayError::TargetChanged);
        }

        // One supported active path. Larger or unstable configurations fail
        // closed. The mode buffer is fixed and no user-supplied index is used.
        let mut paths = [DISPLAYCONFIG_PATH_INFO::default(); 1];
        let mut modes = [DISPLAYCONFIG_MODE_INFO::default(); 4];
        let mut path_count = paths.len() as u32;
        let mut mode_count = modes.len() as u32;
        let result = unsafe {
            QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut path_count,
                paths.as_mut_ptr(),
                &mut mode_count,
                modes.as_mut_ptr(),
                null_mut(),
            )
        };
        if result != ERROR_SUCCESS || path_count != 1 || mode_count as usize > modes.len() {
            return Err(ReplayError::TargetChanged);
        }
        let path = paths[0];
        let source = path.sourceInfo;
        let target = path.targetInfo;
        let modes = &modes[..mode_count as usize];
        // These are full indices because QDC_VIRTUAL_MODE_AWARE is absent.
        let source_mode = modes
            .get(unsafe { source.Anonymous.modeInfoIdx } as usize)
            .filter(|m| {
                m.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE
                    && m.id == source.id
                    && adapter(m.adapterId) == adapter(source.adapterId)
            })
            .ok_or(ReplayError::TargetChanged)?;
        let target_mode = modes
            .get(unsafe { target.Anonymous.modeInfoIdx } as usize)
            .filter(|m| {
                m.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_TARGET
                    && m.id == target.id
                    && adapter(m.adapterId) == adapter(target.adapterId)
            })
            .ok_or(ReplayError::TargetChanged)?;
        // The type, adapter, and ID tests above validate the union variants.
        let desktop = unsafe { source_mode.Anonymous.sourceMode };
        let signal = unsafe {
            target_mode
                .Anonymous
                .targetMode
                .targetVideoSignalInfo
                .activeSize
        };
        if target.targetAvailable == 0
            || desktop.position.x != 0
            || desktop.position.y != 0
            || (desktop.width, desktop.height) != (size.0 as u32, size.1 as u32)
            || signal.cx == 0
            || signal.cy == 0
        {
            return Err(ReplayError::TargetChanged);
        }
        Ok(Self {
            size,
            dpi,
            source: (adapter(source.adapterId), source.id),
            target: (adapter(target.adapterId), target.id),
            signal_size: (signal.cx, signal.cy),
            orientation: (target.rotation, target.scaling),
            refresh: (target.refreshRate.Numerator, target.refreshRate.Denominator),
            output: target.outputTechnology,
        })
    }
}

fn adapter(id: LUID) -> (u32, i32) {
    (id.LowPart, id.HighPart)
}

pub(super) fn observe_configuration(
    expected: DisplayConfiguration,
    actual: Result<DisplayConfiguration, ReplayError>,
) -> Option<showhow_core::ReplayMonitorEvent> {
    (actual != Ok(expected)).then_some(showhow_core::ReplayMonitorEvent::DisplayChanged)
}

#[cfg(test)]
mod tests {
    use super::*;
    use showhow_core::{ReplayIntervention, ReplayMonitorPhase};

    #[test]
    fn changed_display_or_unavailable_query_latches_with_no_receiver_geometry_input() {
        let expected = DisplayConfiguration {
            size: (1920, 1080),
            dpi: (96, 96),
            source: ((1, 0), 0),
            target: ((1, 0), 1),
            signal_size: (1920, 1080),
            orientation: (1, 1),
            refresh: (60, 1),
            output: 5,
        };
        assert_eq!(observe_configuration(expected, Ok(expected)), None);
        let changes = [
            Ok(DisplayConfiguration {
                size: (1600, 900),
                ..expected
            }),
            Ok(DisplayConfiguration {
                target: ((1, 0), 2),
                ..expected
            }),
            Ok(DisplayConfiguration {
                dpi: (96, 120),
                ..expected
            }),
            Ok(DisplayConfiguration {
                orientation: (2, 1),
                ..expected
            }),
            Err(ReplayError::TargetChanged),
        ];
        for phase in [
            ReplayMonitorPhase::Interactive,
            ReplayMonitorPhase::Dispatching,
        ] {
            for actual in changes {
                let latch = ReplayIntervention::default();
                latch.observe(phase, observe_configuration(expected, actual).unwrap());
                assert!(matches!(latch.check(), Err(ReplayError::Interrupted(_))));
            }
        }
    }
}

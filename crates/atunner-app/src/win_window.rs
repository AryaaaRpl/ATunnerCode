//! Windows-specific window helpers: immersive dark titlebar + DPI-aware primary work-area geometry.

const TOAST_MARGIN_LOGICAL: f32 = 14.0;
const TOAST_MIN_INSET_LOGICAL: f32 = 8.0;

/// Compute logical bottom-right window coordinates from physical work-area RECT pixels
/// and a DPI scale factor (`>= 1.0`).
///
/// Under `PerMonitorV2`, `SPI_GETWORKAREA` returns physical pixels, while
/// `iced::window::Position::Specific(Point)` converts into `winit::dpi::LogicalPosition`.
pub fn work_area_bottom_right_logical(
    left_px: i32,
    top_px: i32,
    right_px: i32,
    bottom_px: i32,
    dpi_scale: f32,
    win_w: f32,
    win_h: f32,
) -> (f32, f32) {
    let scale = if dpi_scale.is_finite() {
        dpi_scale.max(1.0)
    } else {
        1.0
    };
    let left = left_px as f32 / scale;
    let top = top_px as f32 / scale;
    let right = right_px as f32 / scale;
    let bottom = bottom_px as f32 / scale;

    let x = (right - win_w - TOAST_MARGIN_LOGICAL).max(left + TOAST_MIN_INSET_LOGICAL);
    let y = (bottom - win_h - TOAST_MARGIN_LOGICAL).max(top + TOAST_MIN_INSET_LOGICAL);
    (x, y)
}

#[cfg(windows)]
fn primary_monitor_dpi_scale() -> f32 {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTOPRIMARY};
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForSystem, MDT_EFFECTIVE_DPI};

    let mut dpi_x: u32 = 0;
    let mut dpi_y: u32 = 0;
    let monitor = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
    let dpi = if !monitor.is_invalid()
        && unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) }.is_ok()
        && dpi_x > 0
    {
        dpi_x
    } else {
        unsafe { GetDpiForSystem() }
    };

    if dpi > 0 {
        (dpi as f32 / 96.0).max(1.0)
    } else {
        1.0
    }
}

#[cfg(windows)]
pub fn primary_work_area_bottom_right(win_w: f32, win_h: f32) -> (f32, f32) {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };

    let mut rect = RECT::default();
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut rect as *mut RECT as *mut core::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
    };
    if ok {
        let scale = primary_monitor_dpi_scale();
        work_area_bottom_right_logical(
            rect.left,
            rect.top,
            rect.right,
            rect.bottom,
            scale,
            win_w,
            win_h,
        )
    } else {
        (1200.0, 620.0)
    }
}

#[cfg(not(windows))]
pub fn primary_work_area_bottom_right(_win_w: f32, _win_h: f32) -> (f32, f32) {
    (1200.0, 620.0)
}

#[cfg(windows)]
pub fn apply_dark_titlebar_by_title(title: &str) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
    };
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;

    let wide: Vec<u16> = OsStr::new(title)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        if let Ok(hwnd) = FindWindowW(PCWSTR::null(), PCWSTR(wide.as_ptr())) {
            let enabled: i32 = 1;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &enabled as *const i32 as *const core::ffi::c_void,
                std::mem::size_of::<i32>() as u32,
            );
            // Pure pitch-black #000000 titlebar caption, #FFFFFF text, subtle dark border (Win11+)
            let caption_black: u32 = 0x0000_0000;
            let text_white: u32 = 0x00FF_FFFF;
            let border_dark: u32 = 0x0016_1616;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_CAPTION_COLOR,
                &caption_black as *const u32 as *const core::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_TEXT_COLOR,
                &text_white as *const u32 as *const core::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                &border_dark as *const u32 as *const core::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            );
        }
    }
}

#[cfg(windows)]
pub fn apply_toast_window_style(title: &str) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    };
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;

    let wide: Vec<u16> = OsStr::new(title)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        if let Ok(hwnd) = FindWindowW(PCWSTR::null(), PCWSTR(wide.as_ptr())) {
            // Native Windows 11 rounded corners + subtle obsidian hairline border (zero black square!)
            let pref: i32 = DWMWCP_ROUND.0;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &pref as *const i32 as *const core::ffi::c_void,
                std::mem::size_of::<i32>() as u32,
            );
            let border_col: u32 = 0x002E_2626;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                &border_col as *const u32 as *const core::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            );
        }
    }
}

#[cfg(not(windows))]
pub fn apply_toast_window_style(_title: &str) {}

#[cfg(not(windows))]
pub fn apply_dark_titlebar_by_title(_title: &str) {}

#[cfg(test)]
mod tests {
    use super::*;

    const TOAST_W: f32 = 388.0;
    const TOAST_H: f32 = 114.0;

    #[test]
    fn toast_position_stays_inside_1080p_work_area_at_100_125_150_dpi() {
        let (left_px, top_px, right_px, bottom_px) = (0, 0, 1920, 1040);

        for scale in [1.0_f32, 1.25, 1.50] {
            let (x, y) = work_area_bottom_right_logical(
                left_px, top_px, right_px, bottom_px, scale, TOAST_W, TOAST_H,
            );
            let logical_w = right_px as f32 / scale;
            let logical_h = bottom_px as f32 / scale;

            assert!(
                x >= 0.0 && x <= logical_w - TOAST_W,
                "scale={scale}: logical x={x} out of [0, {}]",
                logical_w - TOAST_W
            );
            assert!(
                y >= 0.0 && y <= logical_h - TOAST_H,
                "scale={scale}: logical y={y} out of [0, {}]",
                logical_h - TOAST_H
            );

            // Physical right/bottom edges must remain strictly inside physical work area.
            assert!((x + TOAST_W) * scale <= right_px as f32);
            assert!((y + TOAST_H) * scale <= bottom_px as f32);
        }
    }

    #[test]
    fn toast_position_exact_logical_values_and_invalid_scale_clamp() {
        // 1080p @ 150%: 1920/1.5 = 1280, 1040/1.5 = 693.333...
        let (x150, y150) =
            work_area_bottom_right_logical(0, 0, 1920, 1040, 1.50, TOAST_W, TOAST_H);
        assert!((x150 - 878.0).abs() < 0.01);
        assert!((y150 - (1040.0 / 1.50 - 114.0 - 14.0)).abs() < 0.01);

        // 1080p @ 125%: 1920/1.25 = 1536, 1040/1.25 = 832
        let (x125, y125) =
            work_area_bottom_right_logical(0, 0, 1920, 1040, 1.25, TOAST_W, TOAST_H);
        assert!((x125 - 1134.0).abs() < 0.01);
        assert!((y125 - 704.0).abs() < 0.01);

        // Invalid/sub-1.0 DPI scale clamps safely to 1.0
        assert_eq!(
            work_area_bottom_right_logical(0, 0, 1920, 1040, 0.5, TOAST_W, TOAST_H),
            work_area_bottom_right_logical(0, 0, 1920, 1040, 1.0, TOAST_W, TOAST_H)
        );
        assert_eq!(
            work_area_bottom_right_logical(0, 0, 1920, 1040, f32::NAN, TOAST_W, TOAST_H),
            work_area_bottom_right_logical(0, 0, 1920, 1040, 1.0, TOAST_W, TOAST_H)
        );
    }
}

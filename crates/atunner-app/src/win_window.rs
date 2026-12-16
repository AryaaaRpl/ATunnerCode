//! Windows-specific window helpers: immersive dark titlebar + primary work-area geometry.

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
        let x = (rect.right as f32 - win_w - 14.0).max(rect.left as f32 + 8.0);
        let y = (rect.bottom as f32 - win_h - 14.0).max(rect.top as f32 + 8.0);
        (x, y)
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
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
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
        }
    }
}

#[cfg(not(windows))]
pub fn apply_dark_titlebar_by_title(_title: &str) {}

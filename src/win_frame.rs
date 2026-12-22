use crate::theme::ThemeMode;

/// Synchronizes the native Windows 11 titlebar theme, caption color, and outer border color
/// with the active Dark / Light mode using `dwmapi.dll` (`DwmSetWindowAttribute`).
#[cfg(target_os = "windows")]
pub fn apply_window_theme(mode: ThemeMode) {
    use std::ffi::c_void;

    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMWA_CAPTION_COLOR: u32 = 35;

    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class_name: *const u16, window_name: *const u16) -> *mut c_void;
        fn GetActiveWindow() -> *mut c_void;
    }

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut c_void,
            attribute: u32,
            value: *const c_void,
            value_size: u32,
        ) -> i32;
    }

    // Windows COLORREF is 0x00BBGGRR
    const fn colorref(r: u8, g: u8, b: u8) -> u32 {
        ((b as u32) << 16) | ((g as u32) << 8) | (r as u32)
    }

    let title_wide: Vec<u16> = "QuickCanvas\0".encode_utf16().collect();
    unsafe {
        let mut hwnd = FindWindowW(std::ptr::null(), title_wide.as_ptr());
        if hwnd.is_null() {
            hwnd = GetActiveWindow();
        }
        if hwnd.is_null() {
            return;
        }

        let dark_flag: u32 = match mode {
            ThemeMode::Dark => 1,
            ThemeMode::Light => 0,
        };
        let caption_color: u32 = match mode {
            ThemeMode::Dark => colorref(0x16, 0x18, 0x1E),
            ThemeMode::Light => colorref(0xF5, 0xF4, 0xF0),
        };
        // Subtle dark/neutral border with zero white halo
        let border_color: u32 = match mode {
            ThemeMode::Dark => colorref(0x23, 0x26, 0x30),
            ThemeMode::Light => colorref(0xD8, 0xDC, 0xE4),
        };

        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark_flag as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR,
            (&caption_color as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&border_color as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
    }
}

#[cfg(not(target_os = "windows"))]
pub fn apply_window_theme(_mode: ThemeMode) {}

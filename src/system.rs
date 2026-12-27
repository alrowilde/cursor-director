#[cfg(windows)]
mod windows {
    use std::{io, os::windows::ffi::OsStrExt, ptr::{null, null_mut}};
    use windows_sys::Win32::{
        Foundation::{CloseHandle, GetLastError, HANDLE, HWND},
        System::Registry::*,
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::{FindWindowW, PostMessageW, SW_SHOWNORMAL, SW_RESTORE, ShowWindow, SetForegroundWindow, IsWindowVisible, IsIconic, GetForegroundWindow, GetWindowThreadProcessId}},
    };

    const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const VALUE_NAME: &str = "CursorDirector";

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }
    fn command() -> io::Result<Vec<u16>> {
        let exe = std::env::current_exe()?;
        let mut value = vec![b'"' as u16];
        value.extend(exe.as_os_str().encode_wide());
        value.extend(wide("\" --startup"));
        Ok(value)
    }
    pub fn autostart_enabled() -> io::Result<bool> {
        let mut bytes = 0u32;
        let result = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, wide(RUN_KEY).as_ptr(), wide(VALUE_NAME).as_ptr(),
                RRF_RT_REG_SZ, null_mut(), null_mut(), &mut bytes)
        };
        match result {
            0 => Ok(true),
            2 => Ok(false),
            e => Err(io::Error::from_raw_os_error(e as i32)),
        }
    }
    pub fn set_autostart(enabled: bool) -> io::Result<()> {
        let key = wide(RUN_KEY);
        let value = wide(VALUE_NAME);
        let result = if enabled {
            let data = command()?;
            unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), value.as_ptr(),
                REG_SZ, data.as_ptr().cast(), (data.len() * 2) as u32) }
        } else {
            unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), value.as_ptr()) }
        };
        if result == 0 || (!enabled && result == 2) { Ok(()) }
        else { Err(io::Error::from_raw_os_error(result as i32)) }
    }
    pub fn open_url(url: &str) -> bool {
        unsafe {
            ShellExecuteW(null_mut(), wide("open").as_ptr(), wide(url).as_ptr(),
                null(), null(), SW_SHOWNORMAL) as isize > 32
        }
    }

    fn settings_window() -> HWND {
        unsafe { FindWindowW(null(), wide("Cursor Director").as_ptr()) }
    }
    pub fn raise_settings() {
        let hwnd = settings_window();
        if !hwnd.is_null() {
            unsafe {
                if IsIconic(hwnd) != 0 { ShowWindow(hwnd, SW_RESTORE); }
                SetForegroundWindow(hwnd);
            }
        }
    }
    pub fn settings_foreground() -> bool {
        let hwnd = settings_window();
        if hwnd.is_null() { return false; }
        unsafe {
            if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 { return false; }
            let foreground = GetForegroundWindow();
            if foreground.is_null() { return false; }
            if foreground == hwnd { return true; }
            // Native popup menus and other Slint-owned popup windows can have
            // a different HWND; identify them by their owning process.
            let mut settings_pid = 0u32;
            let mut foreground_pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut settings_pid);
            GetWindowThreadProcessId(foreground, &mut foreground_pid);
            settings_pid != 0 && settings_pid == foreground_pid
        }
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(attributes: *const std::ffi::c_void, owner: i32, name: *const u16) -> HANDLE;
    }
    pub struct Instance(HANDLE);
    impl Drop for Instance {
        fn drop(&mut self) { unsafe { CloseHandle(self.0); } }
    }
    pub fn single_instance() -> io::Result<Option<Instance>> {
        // Session-local name: different logged-in users do not block one another.
        let h = unsafe { CreateMutexW(null(), 0, wide("Local\\CursorDirector.SingleInstance").as_ptr()) };
        let error = unsafe { GetLastError() };
        if h.is_null() { return Err(io::Error::from_raw_os_error(error as i32)); }
        let guard = Instance(h);
        if error == 183 {
            // Bring the existing settings window back instead of creating a second overlay.
            for _ in 0..20 {
                let mut hwnd = unsafe { FindWindowW(wide("CursorDirectorTrayHost").as_ptr(), null()) };
                if hwnd.is_null() {
                    hwnd = unsafe { FindWindowW(wide("CursorDirectorOverlayV1").as_ptr(), null()) };
                }
                if !hwnd.is_null() {
                    unsafe { PostMessageW(hwnd, crate::tray::SHOW_SETTINGS, 0, 0); }
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            return Ok(None);
        }
        Ok(Some(guard))
    }
}

#[cfg(windows)]
pub use windows::*;
#[cfg(not(windows))]
pub fn autostart_enabled() -> std::io::Result<bool> { Ok(false) }
#[cfg(not(windows))]
pub fn set_autostart(_: bool) -> std::io::Result<()> {
    Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "Requires Windows"))
}
#[cfg(not(windows))]
pub fn open_url(url: &str) -> bool {
    let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    std::process::Command::new(opener).arg(url).spawn().is_ok()
}

#[cfg(not(windows))]
pub fn raise_settings() {}

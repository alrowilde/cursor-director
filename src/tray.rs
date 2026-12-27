use crate::Event;
use std::{
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    sync::atomic::{AtomicU32, Ordering},
};
use windows_sys::Win32::{
    Foundation::*,
    UI::{Shell::*, WindowsAndMessaging::*},
};
const CALLBACK: u32 = WM_APP + 19;
pub const SHOW_SETTINGS: u32 = WM_APP + 20;
const RELAY: u32 = WM_APP + 21;
const RESTORE: u32 = WM_APP + 22;
const SHELL_SELECT: u32 = WM_USER;
const SHELL_KEY_SELECT: u32 = WM_USER + 1;
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

// Shell notifications can arrive as sent messages, bypassing PeekMessage.
// Relay them from the actual window procedure to the worker queue.
unsafe extern "system" fn tray_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == CALLBACK || msg == SHOW_SETTINGS {
        PostMessageW(hwnd, RELAY, msg as WPARAM, l);
        return 0;
    }
    let taskbar = TASKBAR_CREATED.load(Ordering::Relaxed);
    if taskbar != 0 && msg == taskbar {
        PostMessageW(hwnd, RESTORE, 0, 0);
        return 0;
    }
    DefWindowProcW(hwnd, msg, w, l)
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub struct Tray {
    pub hwnd: HWND,
    instance: HINSTANCE,
    class: Vec<u16>,
    icon: HICON,
    owned_icon: bool,
    taskbar_created: u32,
    pub active: bool,
}
impl Tray {
    pub unsafe fn new(instance: HINSTANCE) -> Option<Self> {
        let class = wide("CursorDirectorTrayHost");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(tray_proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..zeroed()
        };
        if RegisterClassW(&wc) == 0 {
            return None;
        }
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class.as_ptr(),
            class.as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            UnregisterClassW(class.as_ptr(), instance);
            return None;
        }
        let custom = LoadImageW(instance, 101usize as *const u16, IMAGE_ICON, 32, 32, 0) as HICON;
        let owned_icon = !custom.is_null();
        let icon = if owned_icon {
            custom
        } else {
            LoadIconW(null_mut(), IDI_APPLICATION)
        };
        let taskbar_created = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
        TASKBAR_CREATED.store(taskbar_created, Ordering::Relaxed);
        let mut tray = Self {
            hwnd,
            instance,
            class,
            icon,
            owned_icon,
            taskbar_created,
            active: false,
        };
        tray.add();
        Some(tray)
    }
    unsafe fn data(&self) -> NOTIFYICONDATAW {
        let mut d: NOTIFYICONDATAW = zeroed();
        d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        d.hWnd = self.hwnd;
        d.uID = 1;
        d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        d.uCallbackMessage = CALLBACK;
        d.hIcon = self.icon;
        for (a, b) in d.szTip.iter_mut().zip("Cursor Director".encode_utf16()) {
            *a = b;
        }
        d
    }
    pub unsafe fn add(&mut self) {
        // Without NIM_SETVERSION the Shell uses legacy notifications. The
        // handler also accepts the lower-word version-4 event codes.
        self.active = Shell_NotifyIconW(NIM_ADD, &self.data()) != 0;
    }
    unsafe fn menu(&self, enabled: bool, language: usize) -> Option<Event> {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return None;
        }
        let [settings, pause, resume, exit] = crate::ui_packs::UiPacks::tray(language);
        AppendMenuW(menu, MF_STRING, 1, wide(settings).as_ptr());
        AppendMenuW(
            menu,
            MF_STRING,
            2,
            wide(if enabled { pause } else { resume }).as_ptr(),
        );
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, 3, wide(exit).as_ptr());
        let mut p: POINT = zeroed();
        GetCursorPos(&mut p);
        SetForegroundWindow(self.hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            p.x,
            p.y,
            0,
            self.hwnd,
            null(),
        );
        PostMessageW(self.hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        match cmd {
            1 => Some(Event::ShowSettings),
            2 => Some(Event::Toggle),
            3 => Some(Event::Quit),
            _ => None,
        }
    }
    pub unsafe fn message(&mut self, msg: &MSG, enabled: bool, language: usize) -> Option<Event> {
        if msg.hwnd != self.hwnd {
            return None;
        }
        if msg.message == RESTORE || (self.taskbar_created != 0 && msg.message == self.taskbar_created) {
            self.add();
            return Some(Event::Tray(self.active));
        }
        if msg.message == SHOW_SETTINGS || (msg.message == RELAY && msg.wParam == SHOW_SETTINGS as usize) {
            return Some(Event::ShowSettings);
        }
        if msg.message != CALLBACK && !(msg.message == RELAY && msg.wParam == CALLBACK as usize) {
            return None;
        }
        match (msg.lParam as u32) & 0xffff {
            WM_LBUTTONUP | SHELL_SELECT | SHELL_KEY_SELECT => Some(Event::ShowSettings),
            WM_RBUTTONUP | WM_CONTEXTMENU => self.menu(enabled, language),
            _ => None,
        }
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            if self.active {
                Shell_NotifyIconW(NIM_DELETE, &self.data());
            }
            DestroyWindow(self.hwnd);
            if self.owned_icon {
                DestroyIcon(self.icon);
            }
            UnregisterClassW(self.class.as_ptr(), self.instance);
        }
    }
}

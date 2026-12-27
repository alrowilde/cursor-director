use crate::{
    art::{Bounds, Renderer},
    motion::{CursorFrame, CursorVisibility, Input, Motion, Options, Pose, Screen, V},
    Event,
};
use std::{
    ffi::c_void,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        mpsc::Sender,
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
static LEFT_PRESSES: AtomicU64 = AtomicU64::new(0);
static RIGHT_PRESSES: AtomicU64 = AtomicU64::new(0);
pub fn init_dpi() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_SETCURSOR => 1, // Never let DefWindowProc change the native cursor.
        WM_ERASEBKGND => 1,
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}
unsafe extern "system" fn mouse_hook(n: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if n >= 0 {
        match w as u32 {
            WM_LBUTTONDOWN => {
                LEFT_PRESSES.fetch_add(1, Ordering::Relaxed);
            }
            WM_RBUTTONDOWN => {
                RIGHT_PRESSES.fetch_add(1, Ordering::Relaxed);
            }
            _ => {}
        }
    }
    CallNextHookEx(null_mut(), n, w, l)
}
// Mouse input runs on a different thread from rasterization, so drawing never blocks the hook.
struct Hook {
    tid: u32,
    join: Option<thread::JoinHandle<()>>,
    active: bool,
}
impl Hook {
    fn start() -> Self {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let join = thread::spawn(move || unsafe {
            let mut msg: MSG = zeroed();
            PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);
            let tid = GetCurrentThreadId();
            let hook =
                SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), GetModuleHandleW(null()), 0);
            let active = !hook.is_null();
            let _ = tx.send((tid, active));
            if active {
                while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                UnhookWindowsHookEx(hook);
            }
        });
        let (tid, active) = rx.recv().unwrap_or((0, false));
        Self {
            tid,
            active,
            join: Some(join),
        }
    }
}
impl Drop for Hook {
    fn drop(&mut self) {
        if self.active {
            unsafe {
                PostThreadMessageW(self.tid, WM_QUIT, 0, 0);
            }
        }
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}
struct Dib {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    w: u32,
    h: u32,
}
impl Dib {
    unsafe fn new(w: u32, h: u32) -> Option<Self> {
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return None;
        }
        let mut info: BITMAPINFO = zeroed();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = w as i32;
        info.bmiHeader.biHeight = -(h as i32);
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let mut bits: *mut c_void = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bitmap.is_null() || bits.is_null() {
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
            DeleteDC(dc);
            return None;
        }
        let old = SelectObject(dc, bitmap);
        if old.is_null() || old as isize == -1 {
            DeleteObject(bitmap);
            DeleteDC(dc);
            return None;
        }
        Some(Self {
            dc,
            bitmap,
            old,
            bits: bits.cast(),
            w,
            h,
        })
    }
    unsafe fn present(
        &mut self,
        hwnd: HWND,
        b: Bounds,
        pix: &tiny_skia::Pixmap,
        alpha: f32,
    ) -> bool {
        // tiny-skia exports premultiplied RGBA. UpdateLayeredWindow expects premultiplied BGRA.
        let dst = std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize);
        for (d, s) in dst.chunks_exact_mut(4).zip(pix.data().chunks_exact(4)) {
            d.copy_from_slice(&[s[2], s[1], s[0], s[3]]);
        }
        let at = POINT { x: b.x, y: b.y };
        let size = SIZE {
            cx: b.w as i32,
            cy: b.h as i32,
        };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (alpha.clamp(0., 1.) * 255.) as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        UpdateLayeredWindow(
            hwnd,
            null_mut(),
            &at,
            &size,
            self.dc,
            &src,
            0,
            &blend,
            ULW_ALPHA,
        ) != 0
    }
}
impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}
unsafe fn monitor(pt: POINT) -> Option<Screen> {
    let m = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
    let mut info: MONITORINFO = zeroed();
    info.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(m, &mut info) == 0 {
        return None;
    }
    // Respect app bars on each monitor, including left/right/top taskbars.
    // Invalid work area: keep the last valid frame via the visibility gate,
    // rather than falling back to a full-screen overlay over the taskbar.
    let work = info.rcWork;
    let full = info.rcMonitor;
    let left = work.left.max(full.left);
    let top = work.top.max(full.top);
    let right = work.right.min(full.right);
    let bottom = work.bottom.min(full.bottom);
    if right <= left || bottom <= top {
        return None;
    }
    Some(Screen {
        x: left,
        y: top,
        w: right - left,
        h: bottom - top,
    })
}
fn down(k: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(k as i32) < 0 }
}
pub fn run(opts: Arc<Mutex<Options>>, stop: Arc<AtomicBool>, language: Arc<AtomicUsize>, events: Sender<Event>) {
    unsafe {
        let class = wide("CursorDirectorOverlayV1");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..zeroed()
        };
        if RegisterClassW(&wc) == 0 {
            let _ = events.send(Event::Status(7));
            return;
        }
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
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
            let _ = events.send(Event::Status(7));
            return;
        }
        let hook = Hook::start();
        if !hook.active { let _ = events.send(Event::Status(8)); }
        let mut tray = crate::tray::Tray::new(instance);
        let _ = events.send(Event::Tray(tray.as_ref().is_some_and(|t| t.active)));
        let mut last_tray_retry = Instant::now();
        let mut renderer = Renderer::new();
        let mut motion = Motion::default();
        let mut dib: Option<Dib> = None;
        let mut shown = false;
        let mut visibility = CursorVisibility::default();
        let mut last_drawn: Option<(Pose, i32, f32)> = None;
        let mut previous_left = false;
        let mut previous_right = false;
        let mut last = Instant::now();
        let mut error_reported = false;
        while !stop.load(Ordering::Relaxed) {
            let frame = Instant::now();
            let mut msg: MSG = zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if let Some(t) = tray.as_mut() {
                    let enabled = opts.lock().map(|o| o.enabled).unwrap_or(true);
                    if let Some(event) = t.message(&msg, enabled, language.load(Ordering::Relaxed)) {
                        let _ = events.send(event);
                        continue;
                    }
                }
                if msg.message == crate::tray::SHOW_SETTINGS {
                    let _ = events.send(Event::ShowSettings);
                } else {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            if last_tray_retry.elapsed() >= Duration::from_secs(2) {
                last_tray_retry = Instant::now();
                if let Some(t) = tray.as_mut() {
                    if !t.active {
                        t.add();
                        if t.active { let _ = events.send(Event::Tray(true)); }
                    }
                } else {
                    tray = crate::tray::Tray::new(instance);
                    if tray.as_ref().is_some_and(|t| t.active) {
                        let _ = events.send(Event::Tray(true));
                    }
                }
            }
            let options = opts.lock().map(|o| *o).unwrap_or_default();
            let mut ci: CURSORINFO = zeroed();
            ci.cbSize = size_of::<CURSORINFO>() as u32;
            let left = down(VK_LBUTTON);
            let right = down(VK_RBUTTON);
            if !hook.active {
                if left && !previous_left {
                    LEFT_PRESSES.fetch_add(1, Ordering::Relaxed);
                }
                if right && !previous_right {
                    RIGHT_PRESSES.fetch_add(1, Ordering::Relaxed);
                }
            }
            previous_left = left;
            previous_right = right;
            // A single snapshot supplies both visibility and the real screen hotspot.
            let sample = if GetCursorInfo(&mut ci) != 0 && ci.flags & CURSOR_SHOWING != 0 {
                monitor(ci.ptScreenPos).map(|screen| (screen, ci.ptScreenPos))
            } else {
                None
            };
            let dt = frame.duration_since(last).as_secs_f32();
            let editing_settings = crate::system::settings_foreground();
            let decision = visibility.update(options.enabled && !editing_settings, sample.is_some(), dt);
            // A brief missing cursor sample holds the previous overlay instead of
            // issuing a Hide/Show pair and racing Windows' cursor compositor.
            let mut rendered = matches!(decision, CursorFrame::Hold) && shown;
            if decision == CursorFrame::Draw {
                if let Some((screen, pt)) = sample {
                    let input = Input {
                        cursor: V::new(pt.x as f32, pt.y as f32),
                        left,
                        left_presses: LEFT_PRESSES.load(Ordering::Relaxed),
                        right_presses: RIGHT_PRESSES.load(Ordering::Relaxed),
                    };
                    let p = motion.update(screen, input, options, dt);
                    let key = (p, options.style, options.opacity);
                    if shown && last_drawn == Some(key) {
                        // Stationary cue and fully still paws require no layered-window update.
                        rendered = true;
                    } else if let Some((bounds, pix)) = renderer.draw(&p, options.style) {
                        // Keep the native window's top edge exact, without allocating a
                        // new GDI bitmap for every one-pixel vertical cursor move.
                        let capacity_h = bounds.h.div_ceil(64) * 64;
                        if dib.as_ref().map(|d| (d.w, d.h)) != Some((bounds.w, capacity_h)) {
                            dib = Dib::new(bounds.w, capacity_h);
                        }
                        if let Some(d) = dib.as_mut() {
                            if d.present(hwnd, bounds, pix, options.opacity) {
                                if !shown {
                                    ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                                    shown = true;
                                }
                                last_drawn = Some(key);
                                rendered = true;
                            } else if !error_reported {
                                error_reported = true;
                                let _ =
                                    events.send(Event::Status(7));
                            }
                        }
                    }
                }
            }
            last = frame;
            if shown && !rendered {
                ShowWindow(hwnd, SW_HIDE);
                shown = false;
                last_drawn = None;
            }
            if !options.enabled || editing_settings {
                motion = Motion::default();
                motion.sync_buttons(
                    left,
                    LEFT_PRESSES.load(Ordering::Relaxed),
                    RIGHT_PRESSES.load(Ordering::Relaxed),
                );
            }
            let interval = if options.enabled {
                Duration::from_millis(16)
            } else {
                Duration::from_millis(50)
            };
            thread::sleep(interval.saturating_sub(frame.elapsed()));
        }
        DestroyWindow(hwnd);
        UnregisterClassW(class.as_ptr(), instance);
    }
}

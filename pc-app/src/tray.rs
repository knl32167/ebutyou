//! Native single-process Win32 System Tray icon helper for EbutYou PC v2.0.0.
//! Directly restores/focuses the native winit HWND via Win32 `ShowWindow` + `SetForegroundWindow`
//! so restoring from tray works instantaneously even when `eframe`'s `App::update` is paused while hidden.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    ShowWindow,
    ToggleMute,
    QuitApp,
}

#[cfg(target_os = "windows")]
mod native_imp {
    use super::TrayEvent;
    use eframe::egui;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::Sender;
    use std::sync::{Mutex, OnceLock};

    const WM_APP: u32 = 0x8000;
    const WM_TRAYICON: u32 = WM_APP + 11;
    const WM_SHOW_EXISTING: u32 = WM_APP + 12;
    const WM_COMMAND: u32 = 0x0111;
    const WM_CLOSE: u32 = 0x0010;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_RBUTTONUP: u32 = 0x0205;
    const WM_DESTROY: u32 = 0x0002;

    const NIM_ADD: u32 = 0x0000_0000;
    const NIM_DELETE: u32 = 0x0000_0002;
    const NIF_MESSAGE: u32 = 0x0000_0001;
    const NIF_ICON: u32 = 0x0000_0002;
    const NIF_TIP: u32 = 0x0000_0004;

    const MF_STRING: u32 = 0x0000_0000;
    const MF_SEPARATOR: u32 = 0x0000_0800;
    const TPM_BOTTOMALIGN: u32 = 0x0020;
    const TPM_LEFTALIGN: u32 = 0x0000;

    const SW_SHOWNOACTIVATE: i32 = 4;
    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOZORDER: u32 = 0x0004;
    const MONITOR_DEFAULTTONULL: u32 = 0;
    const ASFW_ANY: u32 = u32::MAX;

    const ID_OPEN: usize = 2001;
    const ID_MUTE: usize = 2002;
    const ID_QUIT: usize = 2003;

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct Msg {
        hwnd: *mut c_void,
        message: u32,
        w_param: usize,
        l_param: isize,
        time: u32,
        pt: Point,
    }

    #[repr(C)]
    struct WndClassW {
        style: u32,
        wnd_proc: extern "system" fn(*mut c_void, u32, usize, isize) -> isize,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: *mut c_void,
        h_icon: *mut c_void,
        h_cursor: *mut c_void,
        hbr_background: *mut c_void,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
    }

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[repr(C)]
    struct NotifyIconDataW {
        cb_size: u32,
        hwnd: *mut c_void,
        u_id: u32,
        u_flags: u32,
        u_callback_message: u32,
        h_icon: *mut c_void,
        sz_tip: [u16; 128],
        dw_state: u32,
        dw_state_mask: u32,
        sz_info: [u16; 256],
        u_timeout_or_version: u32,
        sz_info_title: [u16; 64],
        dw_info_flags: u32,
        guid_item: Guid,
        h_balloon_icon: *mut c_void,
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassW(wc: *const WndClassW) -> u16;
        fn CreateWindowExW(
            ex: u32,
            cls: *const u16,
            title: *const u16,
            style: u32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            parent: *mut c_void,
            menu: *mut c_void,
            inst: *mut c_void,
            param: *mut c_void,
        ) -> *mut c_void;
        fn DefWindowProcW(hwnd: *mut c_void, msg: u32, w: usize, l: isize) -> isize;
        fn GetMessageW(msg: *mut Msg, hwnd: *mut c_void, min: u32, max: u32) -> i32;
        fn TranslateMessage(msg: *const Msg) -> i32;
        fn DispatchMessageW(msg: *const Msg) -> isize;
        fn PostQuitMessage(code: i32);
        fn PostMessageW(hwnd: *mut c_void, msg: u32, w: usize, l: isize) -> i32;
        fn FindWindowW(cls: *const u16, title: *const u16) -> *mut c_void;
        fn LoadIconW(inst: *mut c_void, name: *const u16) -> *mut c_void;
        fn CreatePopupMenu() -> *mut c_void;
        fn AppendMenuW(menu: *mut c_void, flags: u32, id: usize, text: *const u16) -> i32;
        fn DestroyMenu(menu: *mut c_void) -> i32;
        fn TrackPopupMenu(menu: *mut c_void, flags: u32, x: i32, y: i32, res: i32, hwnd: *mut c_void, r: *const c_void) -> i32;
        fn GetCursorPos(pt: *mut Point) -> i32;
        fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
        fn BringWindowToTop(hwnd: *mut c_void) -> i32;
        fn ShowWindow(hwnd: *mut c_void, cmd: i32) -> i32;
        fn IsIconic(hwnd: *mut c_void) -> i32;
        fn SetWindowPos(hwnd: *mut c_void, after: *mut c_void, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
        fn MonitorFromWindow(hwnd: *mut c_void, flags: u32) -> *mut c_void;
        fn InvalidateRect(hwnd: *mut c_void, rect: *const c_void, erase: i32) -> i32;
        fn UpdateWindow(hwnd: *mut c_void) -> i32;
        fn AllowSetForegroundWindow(pid: u32) -> i32;
        fn EnumWindows(cb: extern "system" fn(*mut c_void, isize) -> i32, l_param: isize) -> i32;
        fn GetWindowThreadProcessId(hwnd: *mut c_void, pid: *mut u32) -> u32;
        fn GetClassNameW(hwnd: *mut c_void, buf: *mut u16, max: i32) -> i32;
        fn GetWindowTextW(hwnd: *mut c_void, buf: *mut u16, max: i32) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(name: *const u16) -> *mut c_void;
        fn GetCurrentProcessId() -> u32;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn Shell_NotifyIconW(msg: u32, data: *mut NotifyIconDataW) -> i32;
    }

    struct TrayState {
        tx: Sender<TrayEvent>,
        ctx: egui::Context,
    }

    static TRAY_STATE: OnceLock<Mutex<TrayState>> = OnceLock::new();
    static FORCE_QUIT: AtomicBool = AtomicBool::new(false);

    struct TrayGuard {
        nid: NotifyIconDataW,
    }

    impl Drop for TrayGuard {
        fn drop(&mut self) {
            unsafe {
                Shell_NotifyIconW(NIM_DELETE, &mut self.nid);
            }
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn emit(ev: TrayEvent) {
        if let Some(m) = TRAY_STATE.get() {
            if let Ok(st) = m.lock() {
                let _ = st.tx.send(ev);
                st.ctx.request_repaint();
            }
        }
    }

    pub fn is_force_quit_requested() -> bool {
        FORCE_QUIT.load(Ordering::SeqCst)
    }

    struct FindCtx {
        target_pid: u32,
        found_hwnd: *mut c_void,
    }

    extern "system" fn enum_find_main_cb(hwnd: *mut c_void, l_param: isize) -> i32 {
        let res = std::panic::catch_unwind(|| unsafe {
            let ctx = &mut *(l_param as *mut FindCtx);
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid != ctx.target_pid {
                return 1;
            }
            let mut cls_buf = [0u16; 128];
            let cn = GetClassNameW(hwnd, cls_buf.as_mut_ptr(), 127);
            let cls = if cn > 0 {
                String::from_utf16_lossy(&cls_buf[..cn as usize])
            } else {
                String::new()
            };
            if cls == "EbutYouNativeTrayClass"
                || cls == "Winit Thread Event Target"
                || cls == "IME"
                || cls == "MSCTFIME UI"
            {
                return 1;
            }
            let mut title_buf = [0u16; 128];
            let tn = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), 127);
            let title = if tn > 0 {
                String::from_utf16_lossy(&title_buf[..tn as usize])
            } else {
                String::new()
            };
            if title == "EbutYou PC" || cls == "Window Class" {
                ctx.found_hwnd = hwnd;
                return 0;
            }
            1
        });
        res.unwrap_or(1)
    }

    fn find_own_main_window() -> *mut c_void {
        unsafe {
            let mut fctx = FindCtx {
                target_pid: GetCurrentProcessId(),
                found_hwnd: std::ptr::null_mut(),
            };
            EnumWindows(enum_find_main_cb, (&mut fctx as *mut FindCtx) as isize);
            fctx.found_hwnd
        }
    }

    pub fn show_own_main_window() {
        let hwnd = find_own_main_window();
        if hwnd.is_null() {
            return;
        }
        unsafe {
            // Pull back onto primary monitor if saved coordinates went offscreen (e.g. unplugged monitor).
            let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL);
            if mon.is_null() {
                SetWindowPos(hwnd, std::ptr::null_mut(), 120, 80, 0, 0, SWP_NOSIZE | SWP_NOZORDER);
            }
            ShowWindow(hwnd, SW_SHOW);
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            }
            BringWindowToTop(hwnd);
            SetForegroundWindow(hwnd);
            InvalidateRect(hwnd, std::ptr::null(), 1);
            UpdateWindow(hwnd);
        }
    }

    pub fn wake_existing_instance() -> bool {
        let cls = wide("EbutYouNativeTrayClass");
        let title = wide("EbutYouNativeTray");
        unsafe {
            AllowSetForegroundWindow(ASFW_ANY);
            let hwnd = FindWindowW(cls.as_ptr(), title.as_ptr());
            if hwnd.is_null() {
                return false;
            }
            PostMessageW(hwnd, WM_SHOW_EXISTING, 0, 0) != 0
        }
    }

    extern "system" fn wnd_proc(hwnd: *mut c_void, msg: u32, w_param: usize, l_param: isize) -> isize {
        match msg {
            WM_SHOW_EXISTING => {
                show_own_main_window();
                emit(TrayEvent::ShowWindow);
                0
            }
            WM_TRAYICON => {
                let kind = (l_param as u32) & 0xFFFF;
                if kind == WM_LBUTTONUP {
                    show_own_main_window();
                    emit(TrayEvent::ShowWindow);
                } else if kind == WM_RBUTTONUP {
                    unsafe {
                        let menu = CreatePopupMenu();
                        if !menu.is_null() {
                            let s_open = wide("Mở EbutYou / Show Window");
                            let s_mute = wide("Tắt / Bật tiếng / Mute");
                            let s_quit = wide("Thoát hoàn toàn / Quit");
                            AppendMenuW(menu, MF_STRING, ID_OPEN, s_open.as_ptr());
                            AppendMenuW(menu, MF_STRING, ID_MUTE, s_mute.as_ptr());
                            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
                            AppendMenuW(menu, MF_STRING, ID_QUIT, s_quit.as_ptr());
                            let mut pt = Point { x: 0, y: 0 };
                            GetCursorPos(&mut pt);
                            SetForegroundWindow(hwnd);
                            TrackPopupMenu(menu, TPM_BOTTOMALIGN | TPM_LEFTALIGN, pt.x, pt.y, 0, hwnd, std::ptr::null());
                            DestroyMenu(menu);
                        }
                    }
                }
                0
            }
            WM_COMMAND => {
                match w_param & 0xFFFF {
                    ID_OPEN => {
                        show_own_main_window();
                        emit(TrayEvent::ShowWindow);
                    }
                    ID_MUTE => emit(TrayEvent::ToggleMute),
                    ID_QUIT => {
                        FORCE_QUIT.store(true, Ordering::SeqCst);
                        emit(TrayEvent::QuitApp);
                        let main_hwnd = find_own_main_window();
                        if !main_hwnd.is_null() {
                            unsafe {
                                // Wake hidden eframe window without stealing focus so App::update processes QuitApp cleanly.
                                ShowWindow(main_hwnd, SW_SHOWNOACTIVATE);
                                InvalidateRect(main_hwnd, std::ptr::null(), 0);
                                UpdateWindow(main_hwnd);
                                PostMessageW(main_hwnd, WM_CLOSE, 0, 0);
                            }
                        }
                    }
                    _ => {}
                }
                0
            }
            WM_DESTROY => {
                unsafe { PostQuitMessage(0) };
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
        }
    }

    pub fn spawn_native_tray(tx: Sender<TrayEvent>, ctx: egui::Context) {
        let _ = TRAY_STATE.set(Mutex::new(TrayState { tx, ctx }));
        std::thread::Builder::new()
            .name("ebut-native-tray".to_string())
            .spawn(|| unsafe {
                let hinst = GetModuleHandleW(std::ptr::null());
                let cls = wide("EbutYouNativeTrayClass");
                let wc = WndClassW {
                    style: 0,
                    wnd_proc,
                    cb_cls_extra: 0,
                    cb_wnd_extra: 0,
                    h_instance: hinst,
                    h_icon: std::ptr::null_mut(),
                    h_cursor: std::ptr::null_mut(),
                    hbr_background: std::ptr::null_mut(),
                    lpsz_menu_name: std::ptr::null(),
                    lpsz_class_name: cls.as_ptr(),
                };
                RegisterClassW(&wc);
                let title = wide("EbutYouNativeTray");
                let hwnd = CreateWindowExW(
                    0,
                    cls.as_ptr(),
                    title.as_ptr(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    hinst,
                    std::ptr::null_mut(),
                );
                if hwnd.is_null() {
                    return;
                }
                let mut tip = [0u16; 128];
                for (i, ch) in wide("EbutYou PC v2.0").iter().take(127).enumerate() {
                    tip[i] = *ch;
                }
                let mut h_icon = LoadIconW(hinst, 1usize as *const u16);
                if h_icon.is_null() {
                    h_icon = LoadIconW(std::ptr::null_mut(), 32512usize as *const u16);
                }
                let mut nid = NotifyIconDataW {
                    cb_size: std::mem::size_of::<NotifyIconDataW>() as u32,
                    hwnd,
                    u_id: 1,
                    u_flags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                    u_callback_message: WM_TRAYICON,
                    h_icon,
                    sz_tip: tip,
                    dw_state: 0,
                    dw_state_mask: 0,
                    sz_info: [0u16; 256],
                    u_timeout_or_version: 0,
                    sz_info_title: [0u16; 64],
                    dw_info_flags: 0,
                    guid_item: Guid {
                        data1: 0,
                        data2: 0,
                        data3: 0,
                        data4: [0u8; 8],
                    },
                    h_balloon_icon: std::ptr::null_mut(),
                };
                Shell_NotifyIconW(NIM_ADD, &mut nid);
                let _guard = TrayGuard { nid };

                let mut msg = Msg {
                    hwnd: std::ptr::null_mut(),
                    message: 0,
                    w_param: 0,
                    l_param: 0,
                    time: 0,
                    pt: Point { x: 0, y: 0 },
                };
                // Ensure window is visible right after startup even if Winit starts hidden on slow machines.
                show_own_main_window();
                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            })
            .ok();
    }
    #[cfg(test)]
    mod tests {
        use super::NotifyIconDataW;

        #[cfg(target_arch = "x86_64")]
        #[test]
        fn test_notify_icon_data_w_v4_size() {
            assert_eq!(std::mem::size_of::<NotifyIconDataW>(), 976);
        }
    }
}

#[cfg(target_os = "windows")]
pub use native_imp::{is_force_quit_requested, spawn_native_tray, wake_existing_instance};

#[cfg(not(target_os = "windows"))]
pub fn spawn_native_tray(_tx: std::sync::mpsc::Sender<TrayEvent>, _ctx: eframe::egui::Context) {}
#[cfg(not(target_os = "windows"))]
pub fn show_own_main_window() {}
#[cfg(not(target_os = "windows"))]
pub fn wake_existing_instance() -> bool { false }
#[cfg(not(target_os = "windows"))]
pub fn is_force_quit_requested() -> bool { false }

// Legacy stubs kept so headless server.rs compiles unchanged with zero warnings.
#[allow(dead_code)]
pub fn hide_app_window() {}
#[allow(dead_code)]
pub fn close_app_window() {}
#[allow(dead_code)]
pub fn notify_bg_playing() {}

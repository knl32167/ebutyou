//! Safe dynamic `libmpv-2.dll` player & OpenGL offscreen FBO renderer for `egui_glow`.
//! Zero `.unwrap()` / `.expect()` in production code; every `extern "C"` callback is wrapped in `catch_unwind`.

use eframe::egui;
use eframe::glow::{self, HasContext};
use libloading::Library;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

const MPV_FORMAT_FLAG: c_int = 3;
const MPV_FORMAT_INT64: c_int = 4;
const MPV_FORMAT_DOUBLE: c_int = 5;

const MPV_EVENT_SHUTDOWN: c_int = 1;
const MPV_EVENT_START_FILE: c_int = 6;
const MPV_EVENT_END_FILE: c_int = 7;
const MPV_EVENT_FILE_LOADED: c_int = 8;
const MPV_EVENT_PROPERTY_CHANGE: c_int = 22;

const MPV_RENDER_PARAM_API_TYPE: c_int = 1;
const MPV_RENDER_PARAM_OPENGL_INIT_PARAMS: c_int = 2;
const MPV_RENDER_PARAM_OPENGL_FBO: c_int = 3;
const MPV_RENDER_PARAM_FLIP_Y: c_int = 4;
const MPV_OPENGL_FBO_FLIP_Y: c_int = 1;
const MPV_RENDER_UPDATE_FRAME: u64 = 1;

const MPV_END_FILE_REASON_ERROR: c_int = 4;

type MpvCreateFn = unsafe extern "C" fn() -> *mut c_void;
type MpvInitializeFn = unsafe extern "C" fn(*mut c_void) -> c_int;
type MpvTerminateDestroyFn = unsafe extern "C" fn(*mut c_void);
type MpvSetOptionStringFn = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int;
type MpvSetPropertyStringFn = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int;
type MpvSetPropertyFn = unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut c_void) -> c_int;
type MpvGetPropertyFn = unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut c_void) -> c_int;
type MpvCommandFn = unsafe extern "C" fn(*mut c_void, *const *const c_char) -> c_int;
type MpvObservePropertyFn = unsafe extern "C" fn(*mut c_void, u64, *const c_char, c_int) -> c_int;
type MpvWaitEventFn = unsafe extern "C" fn(*mut c_void, f64) -> *mut MpvEvent;
type MpvWakeupFn = unsafe extern "C" fn(*mut c_void);
type MpvRenderCtxCreateFn = unsafe extern "C" fn(*mut *mut c_void, *mut c_void, *mut MpvRenderParam) -> c_int;
type MpvRenderCtxSetUpdateCbFn = unsafe extern "C" fn(*mut c_void, Option<unsafe extern "C" fn(*mut c_void)>, *mut c_void);
type MpvRenderCtxUpdateFn = unsafe extern "C" fn(*mut c_void) -> u64;
type MpvRenderCtxRenderFn = unsafe extern "C" fn(*mut c_void, *mut MpvRenderParam) -> c_int;
type MpvRenderCtxFreeFn = unsafe extern "C" fn(*mut c_void);

#[repr(C)]
struct MpvEvent {
    event_id: c_int,
    error: c_int,
    reply_userdata: u64,
    data: *mut c_void,
}

#[repr(C)]
struct MpvEventProperty {
    name: *const c_char,
    format: c_int,
    data: *mut c_void,
}

#[repr(C)]
struct MpvEventEndFile {
    reason: c_int,
    error: c_int,
    playlist_entry_id: i64,
    playlist_insert_id: i64,
    playlist_insert_num_entries: c_int,
}

#[repr(C)]
struct MpvRenderParam {
    kind: c_int,
    data: *mut c_void,
}

#[repr(C)]
struct MpvOpenglInitParams {
    get_proc_address: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
    get_proc_address_ctx: *mut c_void,
}

#[repr(C)]
struct MpvOpenglFbo {
    fbo: c_int,
    w: c_int,
    h: c_int,
    internal_format: c_int,
}

#[derive(Clone, Debug, Default)]
pub struct PlayerTelemetry {
    pub position_sec: f64,
    pub duration_sec: f64,
    pub paused: bool,
    pub buffering: bool,
    pub eof_reached: bool,
    pub volume: f64,
    pub muted: bool,
    pub video_w: i64,
    pub video_h: i64,
    pub error_msg: String,
    pub has_media: bool,
}

#[derive(Clone)]
struct MpvApi {
    _lib: Arc<Library>,
    mpv_create: MpvCreateFn,
    mpv_initialize: MpvInitializeFn,
    mpv_terminate_destroy: MpvTerminateDestroyFn,
    mpv_set_option_string: MpvSetOptionStringFn,
    mpv_set_property_string: MpvSetPropertyStringFn,
    mpv_set_property: MpvSetPropertyFn,
    mpv_get_property: MpvGetPropertyFn,
    mpv_command: MpvCommandFn,
    mpv_observe_property: MpvObservePropertyFn,
    mpv_wait_event: MpvWaitEventFn,
    mpv_wakeup: MpvWakeupFn,
    mpv_render_context_create: MpvRenderCtxCreateFn,
    mpv_render_context_set_update_callback: MpvRenderCtxSetUpdateCbFn,
    mpv_render_context_update: MpvRenderCtxUpdateFn,
    mpv_render_context_render: MpvRenderCtxRenderFn,
    mpv_render_context_free: MpvRenderCtxFreeFn,
}

// Raw function pointers are immutable and thread-safe; mpv handles themselves are documented thread-safe.
unsafe impl Send for MpvApi {}
unsafe impl Sync for MpvApi {}

impl MpvApi {
    fn load(data_dir: &Path) -> Result<Self, String> {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("libmpv-2.dll"));
                candidates.push(dir.join("runtime").join("libmpv-2.dll"));
                candidates.push(dir.join("..").join("..").join("runtime").join("libmpv-2.dll"));
            }
        }
        candidates.push(data_dir.join("runtime").join("libmpv-2.dll"));
        candidates.push(PathBuf::from("pc-app/runtime/libmpv-2.dll"));
        candidates.push(PathBuf::from("runtime/libmpv-2.dll"));
        candidates.push(PathBuf::from("libmpv-2.dll"));

        let mut last_err = String::from("libmpv-2.dll not found");
        let mut loaded: Option<Library> = None;
        for c in candidates {
            if c == Path::new("libmpv-2.dll") || c.is_file() {
                match unsafe { Library::new(&c) } {
                    Ok(lib) => {
                        loaded = Some(lib);
                        break;
                    }
                    Err(e) => last_err = format!("{}: {e}", c.display()),
                }
            }
        }
        let lib = loaded.ok_or(last_err)?;

        macro_rules! sym {
            ($name:expr, $ty:ty) => {
                *unsafe { lib.get::<$ty>($name) }
                    .map_err(|e| format!("missing symbol {}: {e}", String::from_utf8_lossy($name)))?
            };
        }

        let api = Self {
            mpv_create: sym!(b"mpv_create\0", MpvCreateFn),
            mpv_initialize: sym!(b"mpv_initialize\0", MpvInitializeFn),
            mpv_terminate_destroy: sym!(b"mpv_terminate_destroy\0", MpvTerminateDestroyFn),
            mpv_set_option_string: sym!(b"mpv_set_option_string\0", MpvSetOptionStringFn),
            mpv_set_property_string: sym!(b"mpv_set_property_string\0", MpvSetPropertyStringFn),
            mpv_set_property: sym!(b"mpv_set_property\0", MpvSetPropertyFn),
            mpv_get_property: sym!(b"mpv_get_property\0", MpvGetPropertyFn),
            mpv_command: sym!(b"mpv_command\0", MpvCommandFn),
            mpv_observe_property: sym!(b"mpv_observe_property\0", MpvObservePropertyFn),
            mpv_wait_event: sym!(b"mpv_wait_event\0", MpvWaitEventFn),
            mpv_wakeup: sym!(b"mpv_wakeup\0", MpvWakeupFn),
            mpv_render_context_create: sym!(b"mpv_render_context_create\0", MpvRenderCtxCreateFn),
            mpv_render_context_set_update_callback: sym!(
                b"mpv_render_context_set_update_callback\0",
                MpvRenderCtxSetUpdateCbFn
            ),
            mpv_render_context_update: sym!(b"mpv_render_context_update\0", MpvRenderCtxUpdateFn),
            mpv_render_context_render: sym!(b"mpv_render_context_render\0", MpvRenderCtxRenderFn),
            mpv_render_context_free: sym!(b"mpv_render_context_free\0", MpvRenderCtxFreeFn),
            _lib: Arc::new(lib),
        };
        Ok(api)
    }
}

struct SendPtr(*mut c_void);
unsafe impl Send for SendPtr {}
unsafe impl Sync for SendPtr {}

pub struct MpvPlayer {
    api: MpvApi,
    handle: *mut c_void,
    telemetry: Arc<Mutex<PlayerTelemetry>>,
    load_gen: Arc<AtomicU64>,
    stop_flag: Arc<AtomicBool>,
    event_thread: Option<std::thread::JoinHandle<()>>,
}

unsafe impl Send for MpvPlayer {}
unsafe impl Sync for MpvPlayer {}

impl MpvPlayer {
    pub fn new(data_dir: &Path) -> Result<Self, String> {
        let api = MpvApi::load(data_dir)?;
        let handle = unsafe { (api.mpv_create)() };
        if handle.is_null() {
            return Err("mpv_create returned null".to_string());
        }

        let set_opt = |k: &str, v: &str| {
            if let (Ok(ck), Ok(cv)) = (CString::new(k), CString::new(v)) {
                unsafe { (api.mpv_set_option_string)(handle, ck.as_ptr(), cv.as_ptr()) };
            }
        };

        set_opt("vo", "libmpv");
        set_opt("hwdec", "auto-safe");
        set_opt("keepaspect", "yes");
        set_opt("keepaspect-window", "no");
        set_opt("video-aspect-override", "-1");
        set_opt("panscan", "0");
        set_opt("background-color", "#000000");
        set_opt("keep-open", "yes");
        set_opt("ytdl", "no");
        set_opt("cache", "yes");
        set_opt("demuxer-max-bytes", "24MiB");
        set_opt("demuxer-max-back-bytes", "8MiB");
        set_opt("demuxer-readahead-secs", "20");
        set_opt("volume", "100");
        set_opt("volume-max", "150");
        set_opt("audio-client-name", "EbutYou");
        set_opt("network-timeout", "15");
        set_opt("user-agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/128.0.0.0 Safari/537.36");
        set_opt("force-window", "no");
        set_opt("idle", "yes");

        let rc = unsafe { (api.mpv_initialize)(handle) };
        if rc < 0 {
            unsafe { (api.mpv_terminate_destroy)(handle) };
            return Err(format!("mpv_initialize failed (rc={rc})"));
        }

        let telemetry = Arc::new(Mutex::new(PlayerTelemetry {
            volume: 100.0,
            paused: true,
            ..PlayerTelemetry::default()
        }));

        for (id, prop, fmt) in [
            (1u64, "time-pos", MPV_FORMAT_DOUBLE),
            (2u64, "duration", MPV_FORMAT_DOUBLE),
            (3u64, "pause", MPV_FORMAT_FLAG),
            (4u64, "paused-for-cache", MPV_FORMAT_FLAG),
            (5u64, "eof-reached", MPV_FORMAT_FLAG),
            (6u64, "volume", MPV_FORMAT_DOUBLE),
            (7u64, "mute", MPV_FORMAT_FLAG),
            (8u64, "dwidth", MPV_FORMAT_INT64),
            (9u64, "dheight", MPV_FORMAT_INT64),
        ] {
            if let Ok(cp) = CString::new(prop) {
                unsafe { (api.mpv_observe_property)(handle, id, cp.as_ptr(), fmt) };
            }
        }

        let load_gen = Arc::new(AtomicU64::new(0));
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_c = stop_flag.clone();
        let tel_c = telemetry.clone();
        let gen_c = load_gen.clone();
        let api_c = api.clone();
        let h_wrap = SendPtr(handle);

        let event_thread = std::thread::Builder::new()
            .name("ebut-mpv-events".to_string())
            .spawn(move || {
                let h_send = h_wrap;
                let h = h_send.0;
                while !stop_c.load(Ordering::SeqCst) {
                    let ev = unsafe { (api_c.mpv_wait_event)(h, 0.2) };
                    if ev.is_null() {
                        continue;
                    }
                    let ev_ref = unsafe { &*ev };
                    match ev_ref.event_id {
                        MPV_EVENT_SHUTDOWN => break,
                        MPV_EVENT_START_FILE => {
                            let _ = gen_c.load(Ordering::Acquire);
                            if let Ok(mut t) = tel_c.lock() {
                                t.buffering = true;
                            }
                        }
                        MPV_EVENT_FILE_LOADED => {
                            if let Ok(mut t) = tel_c.lock() {
                                t.error_msg.clear();
                                t.buffering = false;
                            }
                        }
                        MPV_EVENT_END_FILE => {
                            if !ev_ref.data.is_null() {
                                let ef = unsafe { &*(ev_ref.data as *const MpvEventEndFile) };
                                if ef.reason == MPV_END_FILE_REASON_ERROR {
                                    if let Ok(mut t) = tel_c.lock() {
                                        t.error_msg = format!("libmpv playback error ({})", ef.error);
                                        t.buffering = false;
                                    }
                                }
                            }
                        }
                        MPV_EVENT_PROPERTY_CHANGE => {
                            if ev_ref.data.is_null() {
                                continue;
                            }
                            let prop = unsafe { &*(ev_ref.data as *const MpvEventProperty) };
                            if prop.name.is_null() || prop.data.is_null() {
                                continue;
                            }
                            let name = unsafe { CStr::from_ptr(prop.name) }.to_string_lossy();
                            if let Ok(mut t) = tel_c.lock() {
                                match (name.as_ref(), prop.format) {
                                    ("time-pos", MPV_FORMAT_DOUBLE) => {
                                        t.position_sec = unsafe { *(prop.data as *const f64) }.max(0.0);
                                    }
                                    ("duration", MPV_FORMAT_DOUBLE) => {
                                        t.duration_sec = unsafe { *(prop.data as *const f64) }.max(0.0);
                                    }
                                    ("pause", MPV_FORMAT_FLAG) => {
                                        t.paused = unsafe { *(prop.data as *const c_int) } != 0;
                                    }
                                    ("paused-for-cache", MPV_FORMAT_FLAG) => {
                                        t.buffering = unsafe { *(prop.data as *const c_int) } != 0;
                                    }
                                    ("eof-reached", MPV_FORMAT_FLAG) => {
                                        t.eof_reached = unsafe { *(prop.data as *const c_int) } != 0;
                                    }
                                    ("volume", MPV_FORMAT_DOUBLE) => {
                                        t.volume = unsafe { *(prop.data as *const f64) };
                                    }
                                    ("mute", MPV_FORMAT_FLAG) => {
                                        t.muted = unsafe { *(prop.data as *const c_int) } != 0;
                                    }
                                    ("dwidth", MPV_FORMAT_INT64) => {
                                        t.video_w = unsafe { *(prop.data as *const i64) }.max(0);
                                    }
                                    ("dheight", MPV_FORMAT_INT64) => {
                                        t.video_h = unsafe { *(prop.data as *const i64) }.max(0);
                                    }
                                    _ => {}
                                }
                            }
                        }
                        _ => {}
                    }
                }
            })
            .ok();

        Ok(Self {
            api,
            handle,
            telemetry,
            load_gen,
            stop_flag,
            event_thread,
        })
    }

    pub fn telemetry(&self) -> PlayerTelemetry {
        self.telemetry.lock().map(|t| t.clone()).unwrap_or_default()
    }

    pub fn clear_error(&self) {
        if let Ok(mut t) = self.telemetry.lock() {
            t.error_msg.clear();
        }
    }

    pub fn set_prop_str(&self, key: &str, val: &str) {
        if let (Ok(ck), Ok(cv)) = (CString::new(key), CString::new(val)) {
            unsafe { (self.api.mpv_set_property_string)(self.handle, ck.as_ptr(), cv.as_ptr()) };
        }
    }

    pub fn set_prop_flag(&self, key: &str, val: bool) {
        if let Ok(ck) = CString::new(key) {
            let mut v: c_int = if val { 1 } else { 0 };
            unsafe {
                (self.api.mpv_set_property)(
                    self.handle,
                    ck.as_ptr(),
                    MPV_FORMAT_FLAG,
                    (&mut v as *mut c_int).cast(),
                )
            };
        }
    }

    pub fn set_prop_f64(&self, key: &str, mut val: f64) {
        if let Ok(ck) = CString::new(key) {
            unsafe {
                (self.api.mpv_set_property)(
                    self.handle,
                    ck.as_ptr(),
                    MPV_FORMAT_DOUBLE,
                    (&mut val as *mut f64).cast(),
                )
            };
        }
    }

    #[allow(dead_code)]
    pub fn get_prop_f64(&self, key: &str) -> Option<f64> {
        let ck = CString::new(key).ok()?;
        let mut out = 0.0f64;
        let rc = unsafe {
            (self.api.mpv_get_property)(
                self.handle,
                ck.as_ptr(),
                MPV_FORMAT_DOUBLE,
                (&mut out as *mut f64).cast(),
            )
        };
        if rc >= 0 {
            Some(out)
        } else {
            None
        }
    }

    fn command(&self, args: &[&str]) -> bool {
        let cstrings: Vec<CString> = match args.iter().map(|s| CString::new(*s)).collect() {
            Ok(v) => v,
            Err(_) => return false,
        };
        let mut ptrs: Vec<*const c_char> = cstrings.iter().map(|s| s.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        unsafe { (self.api.mpv_command)(self.handle, ptrs.as_ptr()) >= 0 }
    }

    pub fn load_media(&self, video_url: &str, audio_url: Option<&str>, audio_only: bool, start_sec: f64) {
        self.load_gen.fetch_add(1, Ordering::Release);
        if let Ok(mut t) = self.telemetry.lock() {
            t.error_msg.clear();
            t.eof_reached = false;
            t.position_sec = start_sec.max(0.0);
            t.duration_sec = 0.0;
            t.buffering = true;
            t.paused = false;
            t.video_w = 0;
            t.video_h = 0;
            t.has_media = true;
        }
        // In audio-only mode set vid=no so 0 video bytes are decoded/buffered.
        self.set_prop_str("vid", if audio_only { "no" } else { "auto" });
        let start_s = if start_sec > 0.5 {
            format!("{start_sec:.2}")
        } else {
            "0".to_string()
        };
        self.set_prop_str("start", &start_s);
        if let Some(a) = audio_url.filter(|s| !s.is_empty()) {
            self.set_prop_str("audio-files", a);
        } else {
            self.set_prop_str("audio-files", "");
        }
        self.command(&["loadfile", video_url, "replace"]);
        self.set_prop_flag("pause", false);
    }

    pub fn stop(&self) {
        self.load_gen.fetch_add(1, Ordering::Release);
        self.command(&["stop"]);
        self.set_prop_str("audio-files", "");
        if let Ok(mut t) = self.telemetry.lock() {
            t.has_media = false;
            t.paused = true;
            t.buffering = false;
            t.position_sec = 0.0;
            t.duration_sec = 0.0;
            t.video_w = 0;
            t.video_h = 0;
            t.eof_reached = false;
        }
    }

    pub fn toggle_pause(&self) {
        let paused = self.telemetry().paused;
        self.set_prop_flag("pause", !paused);
    }

    #[allow(dead_code)]
    pub fn set_pause(&self, pause: bool) {
        self.set_prop_flag("pause", pause);
    }

    pub fn seek_abs(&self, sec: f64) {
        let target = sec.max(0.0);
        self.command(&["seek", &format!("{target:.2}"), "absolute"]);
    }

    pub fn seek_rel(&self, delta: f64) {
        self.command(&["seek", &format!("{delta:.2}"), "relative"]);
    }

    pub fn set_volume(&self, vol: f64) {
        self.set_prop_f64("volume", vol.clamp(0.0, 150.0));
    }

    pub fn set_mute(&self, muted: bool) {
        self.set_prop_flag("mute", muted);
    }

    pub fn set_speed(&self, speed: f64) {
        self.set_prop_f64("speed", speed.clamp(0.25, 4.0));
    }

    pub fn set_panscan(&self, fill: bool) {
        self.set_prop_f64("panscan", if fill { 1.0 } else { 0.0 });
    }
}

impl Drop for MpvPlayer {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        unsafe { (self.api.mpv_wakeup)(self.handle) };
        if let Some(jh) = self.event_thread.take() {
            let _ = jh.join();
        }
        if !self.handle.is_null() {
            unsafe { (self.api.mpv_terminate_destroy)(self.handle) };
            self.handle = std::ptr::null_mut();
        }
    }
}

struct WakeupState {
    needs_render: Arc<AtomicBool>,
    egui_ctx: egui::Context,
}

unsafe extern "C" fn mpv_render_update_cb(ctx: *mut c_void) {
    let _ = std::panic::catch_unwind(|| {
        if ctx.is_null() {
            return;
        }
        let st = unsafe { &*(ctx as *const WakeupState) };
        st.needs_render.store(true, Ordering::Release);
        st.egui_ctx.request_repaint();
    });
}

#[cfg(target_os = "windows")]
unsafe extern "C" fn gl_get_proc_address(_ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    std::panic::catch_unwind(|| {
        if name.is_null() {
            return std::ptr::null_mut();
        }
        #[link(name = "opengl32")]
        extern "system" {
            fn wglGetProcAddress(proc_name: *const c_char) -> *mut c_void;
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetModuleHandleA(lp_module_name: *const c_char) -> *mut c_void;
            fn GetProcAddress(h_module: *mut c_void, lp_proc_name: *const c_char) -> *mut c_void;
        }
        let p = unsafe { wglGetProcAddress(name) };
        let pv = p as usize;
        if pv != 0 && pv != 1 && pv != 2 && pv != 3 && pv != usize::MAX {
            return p;
        }
        let mod_name = b"opengl32.dll\0";
        let h = unsafe { GetModuleHandleA(mod_name.as_ptr().cast()) };
        if h.is_null() {
            std::ptr::null_mut()
        } else {
            unsafe { GetProcAddress(h, name) }
        }
    })
    .unwrap_or(std::ptr::null_mut())
}

#[cfg(not(target_os = "windows"))]
unsafe extern "C" fn gl_get_proc_address(_ctx: *mut c_void, _name: *const c_char) -> *mut c_void {
    std::ptr::null_mut()
}

pub struct MpvGlRenderer {
    api: MpvApi,
    render_ctx: *mut c_void,
    wakeup_box: *mut WakeupState,
    needs_render: Arc<AtomicBool>,
    force_redraw: bool,
    fbo: Option<glow::Framebuffer>,
    gl_tex: Option<glow::Texture>,
    width: i32,
    height: i32,
    gl: Arc<glow::Context>,
}

unsafe impl Send for MpvGlRenderer {}
unsafe impl Sync for MpvGlRenderer {}

impl MpvGlRenderer {
    pub fn new(
        player: &MpvPlayer,
        gl: Arc<glow::Context>,
        egui_ctx: egui::Context,
    ) -> Result<Self, String> {
        let mut opengl_init = MpvOpenglInitParams {
            get_proc_address: gl_get_proc_address,
            get_proc_address_ctx: std::ptr::null_mut(),
        };
        let api_type = b"opengl\0";
        let mut params = [
            MpvRenderParam {
                kind: MPV_RENDER_PARAM_API_TYPE,
                data: api_type.as_ptr() as *mut c_void,
            },
            MpvRenderParam {
                kind: MPV_RENDER_PARAM_OPENGL_INIT_PARAMS,
                data: (&mut opengl_init as *mut MpvOpenglInitParams).cast(),
            },
            MpvRenderParam {
                kind: 0,
                data: std::ptr::null_mut(),
            },
        ];

        let mut render_ctx: *mut c_void = std::ptr::null_mut();
        let rc = unsafe {
            (player.api.mpv_render_context_create)(
                &mut render_ctx,
                player.handle,
                params.as_mut_ptr(),
            )
        };
        if rc < 0 || render_ctx.is_null() {
            return Err(format!("mpv_render_context_create failed (rc={rc})"));
        }

        let needs_render = Arc::new(AtomicBool::new(true));
        let wakeup_box = Box::into_raw(Box::new(WakeupState {
            needs_render: needs_render.clone(),
            egui_ctx,
        }));
        unsafe {
            (player.api.mpv_render_context_set_update_callback)(
                render_ctx,
                Some(mpv_render_update_cb),
                wakeup_box.cast(),
            );
        }

        Ok(Self {
            api: player.api.clone(),
            render_ctx,
            wakeup_box,
            needs_render,
            force_redraw: true,
            fbo: None,
            gl_tex: None,
            width: 0,
            height: 0,
            gl,
        })
    }

    /// Forces the next render pass to redraw the full offscreen FBO (e.g. after switching audio→video or restoring view).
    pub fn mark_dirty(&mut self) {
        self.force_redraw = true;
        self.needs_render.store(true, Ordering::Release);
    }

    pub fn render_to_viewport(
        &mut self,
        _painter: &eframe::egui_glow::Painter,
        vp: [i32; 4],
        clip: [i32; 4],
    ) {
        let [dst_x, dst_y, dst_w, dst_h] = vp;
        if dst_w <= 0 || dst_h <= 0 || clip[2] <= 0 || clip[3] <= 0 {
            self.force_redraw = true;
            return;
        }
        let w = dst_w.clamp(16, 3840);
        let h = dst_h.clamp(16, 2160);

        let resized = w != self.width || h != self.height || self.fbo.is_none() || self.gl_tex.is_none();
        if resized {
            self.recreate_target(w, h);
        }

        let should_draw = resized || self.force_redraw || self.needs_render.swap(false, Ordering::AcqRel);
        let Some(fbo) = self.fbo else { return };

        // Preserve egui_glow's GL viewport before rendering mpv into the offscreen FBO.
        let mut prev_vp = [0i32; 4];
        unsafe {
            self.gl.get_parameter_i32_slice(glow::VIEWPORT, &mut prev_vp);
        }

        if should_draw {
            let flags = unsafe { (self.api.mpv_render_context_update)(self.render_ctx) };
            if resized || self.force_redraw || (flags & MPV_RENDER_UPDATE_FRAME) != 0 {
                // Strictly disable SCISSOR_TEST & SRGB and bind the full FBO viewport before mpv renders
                // so scrolling never slices black scissor streaks into the offscreen video texture.
                unsafe {
                    self.gl.disable(glow::SCISSOR_TEST);
                    self.gl.disable(glow::FRAMEBUFFER_SRGB);
                    self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
                    self.gl.viewport(0, 0, self.width, self.height);
                    if resized || self.force_redraw {
                        self.gl.clear_color(0.0, 0.0, 0.0, 1.0);
                        self.gl.clear(glow::COLOR_BUFFER_BIT);
                    }
                }
                let fbo_id = fbo.0.get() as c_int;
                let mut mpv_fbo = MpvOpenglFbo {
                    fbo: fbo_id,
                    w: self.width,
                    h: self.height,
                    internal_format: glow::RGBA8 as c_int,
                };
                let mut flip_y: c_int = MPV_OPENGL_FBO_FLIP_Y;
                let mut params = [
                    MpvRenderParam {
                        kind: MPV_RENDER_PARAM_OPENGL_FBO,
                        data: (&mut mpv_fbo as *mut MpvOpenglFbo).cast(),
                    },
                    MpvRenderParam {
                        kind: MPV_RENDER_PARAM_FLIP_Y,
                        data: (&mut flip_y as *mut c_int).cast(),
                    },
                    MpvRenderParam {
                        kind: 0,
                        data: std::ptr::null_mut(),
                    },
                ];
                unsafe {
                    (self.api.mpv_render_context_render)(self.render_ctx, params.as_mut_ptr());
                }
                self.force_redraw = false;
            }
        }

        // Blit offscreen FBO cleanly into egui's viewport rect respecting scissor & color space
        unsafe {
            self.gl.viewport(prev_vp[0], prev_vp[1], prev_vp[2].max(1), prev_vp[3].max(1));
            self.gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(fbo));
            self.gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, None);
            self.gl.disable(glow::FRAMEBUFFER_SRGB);
            self.gl.enable(glow::SCISSOR_TEST);
            self.gl.scissor(clip[0], clip[1], clip[2].max(0), clip[3].max(0));
            self.gl.blit_framebuffer(
                0,
                0,
                self.width,
                self.height,
                dst_x,
                dst_y,
                dst_x + dst_w,
                dst_y + dst_h,
                glow::COLOR_BUFFER_BIT,
                glow::LINEAR,
            );
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            self.gl.disable(glow::SCISSOR_TEST);
        }
    }

    fn recreate_target(&mut self, w: i32, h: i32) {
        unsafe {
            if let Some(f) = self.fbo.take() {
                self.gl.delete_framebuffer(f);
            }
            if let Some(t) = self.gl_tex.take() {
                self.gl.delete_texture(t);
            }
            let Ok(tex) = self.gl.create_texture() else { return };
            let Ok(fbo) = self.gl.create_framebuffer() else {
                self.gl.delete_texture(tex);
                return;
            };
            self.gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            self.gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            self.gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            self.gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            self.gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
            self.gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                w,
                h,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                None,
            );
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            self.gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(tex),
                0,
            );
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            self.gl.bind_texture(glow::TEXTURE_2D, None);

            self.gl_tex = Some(tex);
            self.fbo = Some(fbo);
            self.width = w;
            self.height = h;
        }
    }
}

impl Drop for MpvGlRenderer {
    fn drop(&mut self) {
        if !self.render_ctx.is_null() {
            unsafe {
                (self.api.mpv_render_context_set_update_callback)(self.render_ctx, None, std::ptr::null_mut());
                (self.api.mpv_render_context_free)(self.render_ctx);
            }
            self.render_ctx = std::ptr::null_mut();
        }
        unsafe {
            if let Some(f) = self.fbo.take() {
                self.gl.delete_framebuffer(f);
            }
            if let Some(t) = self.gl_tex.take() {
                self.gl.delete_texture(t);
            }
        }
        if !self.wakeup_box.is_null() {
            unsafe {
                drop(Box::from_raw(self.wakeup_box));
            }
            self.wakeup_box = std::ptr::null_mut();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mpv_opengl_fbo_flip_y_is_enabled() {
        assert_eq!(MPV_OPENGL_FBO_FLIP_Y, 1);
    }

    #[test]
    fn test_mpv_dll_load_and_init() {
        let dll = Path::new("runtime/libmpv-2.dll");
        if !dll.is_file() {
            return;
        }
        let player = MpvPlayer::new(Path::new(".")).expect("MpvPlayer::new should succeed");
        player.set_volume(75.0);
        player.set_mute(true);
        player.set_speed(1.25);
        std::thread::sleep(std::time::Duration::from_millis(80));
        let vol = player.get_prop_f64("volume").unwrap_or(-1.0);
        assert!((vol - 75.0).abs() < 1.0, "expected volume ~75, got {vol}");
        player.stop();
        drop(player);
    }
}

#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod auth;
mod db;
mod download_mgr;
mod mirrors;
mod models;
mod mp4_muxer;
mod mpv_player;
mod pairing;
mod parsers;
mod repository;
mod server;
mod stream_proxy;
mod tray;
mod ui;

use anyhow::Result;
use db::LibraryDb;
use download_mgr::DownloadManager;
use pairing::PairingManager;
use repository::MediaRepository;
use server::{build_router, AppState};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use stream_proxy::StreamProxy;
use tokio::net::TcpListener;
use tokio::sync::Notify;

struct CliArgs {
    headless: bool,
    port: u16,
    data_dir: Option<PathBuf>,
    open_video_id: Option<String>,
}

fn parse_cli() -> CliArgs {
    let mut headless = false;
    let mut port = 0u16;
    let mut data_dir = None;
    let mut open_video_id = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--headless" => headless = true,
            "--port" => {
                if let Some(p) = args.next() {
                    port = p.parse().unwrap_or(0);
                }
            }
            "--data-dir" => {
                if let Some(d) = args.next() {
                    data_dir = Some(PathBuf::from(d));
                }
            }
            "--watch" => {
                if let Some(v) = args.next() {
                    let trimmed = v.trim().to_string();
                    if trimmed.len() == 11 {
                        open_video_id = Some(trimmed);
                    }
                }
            }
            _ => {}
        }
    }
    CliArgs { headless, port, data_dir, open_video_id }
}

fn resolve_data_dir(override_dir: Option<&Path>) -> PathBuf {
    if let Some(d) = override_dir {
        let _ = std::fs::create_dir_all(d);
        return d.to_path_buf();
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join("data");
            if std::fs::create_dir_all(&candidate).is_ok() {
                let probe = candidate.join(".write_test");
                if std::fs::write(&probe, b"ok").is_ok() {
                    let _ = std::fs::remove_file(&probe);
                    return candidate;
                }
            }
        }
    }
    let fallback = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("EbutYouPC")
        .join("data");
    let _ = std::fs::create_dir_all(&fallback);
    fallback
}

#[cfg(target_os = "windows")]
fn acquire_single_instance(name: &str) -> bool {
    use std::ffi::c_void;
    const ERROR_ALREADY_EXISTS: u32 = 183;
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(attrs: *const c_void, owner: i32, name: *const u16) -> *mut c_void;
        fn GetLastError() -> u32;
    }
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let h = CreateMutexW(std::ptr::null(), 0, wide.as_ptr());
        if h.is_null() {
            return true;
        }
        GetLastError() != ERROR_ALREADY_EXISTS
    }
}

fn main() -> Result<()> {
    let cli = parse_cli();

    #[cfg(target_os = "windows")]
    if !cli.headless && !acquire_single_instance("Local\\EbutYouPC_SingleInstance_v2") {
        tray::wake_existing_instance();
        return Ok(());
    }

    let data_dir = resolve_data_dir(cli.data_dir.as_deref());
    let db = LibraryDb::open(&data_dir.join("ebutyou_pc.db"))?;
    let settings = db.get_settings();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let _rt_guard = rt.enter();

    let client = reqwest::Client::builder()
        .pool_max_idle_per_host(8)
        .connect_timeout(std::time::Duration::from_secs(8))
        .tcp_keepalive(Some(std::time::Duration::from_secs(30)))
        .build()?;

    let repo = MediaRepository::new(client.clone());
    repo.set_auth_cookie(&db.get_auth_cookie());
    repo.set_custom_mirror(&settings.custom_mirror_url);

    let downloads = DownloadManager::new(repo.clone(), db.clone());
    let stream_proxy = StreamProxy::new(client);
    let pairing = PairingManager::new();
    let shutdown = Arc::new(Notify::new());
    let playback = Arc::new(std::sync::Mutex::new(models::PlaybackSnapshot::default()));

    let state = AppState {
        db,
        repo,
        stream_proxy,
        downloads,
        pairing: pairing.clone(),
        shutdown: shutdown.clone(),
        playback,
        video_cache: Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
    };

    let (listener, local_port) = rt.block_on(async {
        let addr = SocketAddr::from(([127, 0, 0, 1], cli.port));
        let l = TcpListener::bind(addr).await?;
        let p = l.local_addr()?.port();
        Ok::<_, anyhow::Error>((l, p))
    })?;

    if cli.headless {
        println!("EBUTYOU_PC_READY http://127.0.0.1:{local_port}");
        let router = build_router(state);
        rt.block_on(async move {
            axum::serve(listener, router)
                .with_graceful_shutdown(async move {
                    shutdown.notified().await;
                    pairing.stop();
                })
                .await
        })?;
        return Ok(());
    }

    // Background localhost proxy (127.0.0.1 only) for StreamProxy + /api/thumb fallback
    let router = build_router(state.clone());
    let shutdown_srv = shutdown.clone();
    let pairing_srv = pairing.clone();
    rt.spawn(async move {
        let _ = axum::serve(listener, router)
            .with_graceful_shutdown(async move {
                shutdown_srv.notified().await;
                pairing_srv.stop();
            })
            .await;
    });

    let res = ui::run_native_app(state, rt.handle().clone(), local_port, data_dir, cli.open_video_id);
    shutdown.notify_waiters();
    res
}

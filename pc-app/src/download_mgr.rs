use crate::db::LibraryDb;
use crate::models::{DownloadedMedia, StreamOption};
use crate::repository::MediaRepository;
use anyhow::{anyhow, Result};
use axum::http::header;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::Semaphore;

const MAX_CONCURRENT_JOBS: usize = 2;
const CHUNK_BYTES: usize = 1024 * 1024;
const PARALLEL_WORKERS: usize = 4;
const MAX_STORED_JOBS: usize = 60;

#[derive(Debug, Clone, Deserialize)]
pub struct DownloadRequestItem {
    pub video_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub channel: String,
    #[serde(default = "default_media_type")]
    pub media_type: String,
    #[serde(default = "default_quality")]
    pub quality: String,
    #[serde(default)]
    pub playlist_name: String,
    #[serde(default)]
    pub group_by_playlist: Option<bool>,
    #[serde(default)]
    pub episode_index: Option<usize>,
}

fn default_media_type() -> String {
    "video".to_string()
}

fn default_quality() -> String {
    "720p".to_string()
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadJob {
    pub id: String,
    pub video_id: String,
    pub title: String,
    pub channel: String,
    pub media_type: String,
    pub quality: String,
    pub resolved_quality: String,
    pub playlist_name: String,
    pub status: String,
    pub progress: u8,
    pub downloaded_mb: f64,
    pub total_mb: f64,
    pub output_path: String,
    pub error_msg: String,
    pub created_at_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadsSnapshot {
    pub active: usize,
    pub done: usize,
    pub total: usize,
    pub jobs: Vec<DownloadJob>,
}

struct JobEntry {
    job: DownloadJob,
    cancel: Arc<AtomicBool>,
}

#[derive(Clone)]
pub struct DownloadManager {
    repo: MediaRepository,
    db: LibraryDb,
    jobs: Arc<Mutex<Vec<JobEntry>>>,
    seq: Arc<AtomicU64>,
    sem: Arc<Semaphore>,
}

impl DownloadManager {
    pub fn new(repo: MediaRepository, db: LibraryDb) -> Self {
        Self {
            repo,
            db,
            jobs: Arc::new(Mutex::new(Vec::new())),
            seq: Arc::new(AtomicU64::new(1)),
            sem: Arc::new(Semaphore::new(MAX_CONCURRENT_JOBS)),
        }
    }

    pub fn enqueue(&self, items: Vec<DownloadRequestItem>) -> Vec<DownloadJob> {
        let mut created = Vec::new();
        for item in items {
            let vid = item.video_id.trim().to_string();
            if vid.is_empty() {
                continue;
            }
            let seq_id = self.seq.fetch_add(1, Ordering::Relaxed);
            let id = format!("dl{seq_id}");
            let media_type = if item.media_type.eq_ignore_ascii_case("audio") {
                "audio".to_string()
            } else {
                "video".to_string()
            };
            let quality = item.quality.trim().to_ascii_lowercase();
            let norm_q = if quality.is_empty() {
                if media_type == "audio" {
                    "opus".to_string()
                } else {
                    "720p".to_string()
                }
            } else {
                quality
            };
            let title = if item.title.trim().is_empty() {
                vid.clone()
            } else {
                item.title.trim().to_string()
            };
            let playlist_name = item.playlist_name.trim().to_string();
            let job = DownloadJob {
                id: id.clone(),
                video_id: vid,
                title,
                channel: item.channel.trim().to_string(),
                media_type,
                quality: norm_q,
                resolved_quality: String::new(),
                playlist_name: playlist_name.clone(),
                status: "queued".to_string(),
                progress: 0,
                downloaded_mb: 0.0,
                total_mb: 0.0,
                output_path: String::new(),
                error_msg: String::new(),
                created_at_ms: now_ms(),
            };
            let cancel = Arc::new(AtomicBool::new(false));
            if let Ok(mut list) = self.jobs.lock() {
                list.insert(
                    0,
                    JobEntry {
                        job: job.clone(),
                        cancel: cancel.clone(),
                    },
                );
                if list.len() > MAX_STORED_JOBS {
                    list.retain(|e| {
                        !matches!(e.job.status.as_str(), "done" | "error" | "cancelled")
                    });
                }
            }
            created.push(job.clone());
            let mgr = self.clone();
            let grp_ov = item.group_by_playlist;
            let ep_idx = item.episode_index;
            tokio::spawn(async move {
                mgr.run_job(id, cancel, playlist_name, grp_ov, ep_idx).await;
            });
        }
        created
    }

    /// Lightweight lock-only active count (avoids cloning job Vec on every UI frame).
    pub fn active_count(&self) -> usize {
        let Ok(list) = self.jobs.lock() else { return 0 };
        list.iter()
            .filter(|e| matches!(e.job.status.as_str(), "queued" | "resolving" | "downloading" | "muxing"))
            .count()
    }

    pub fn snapshot(&self) -> DownloadsSnapshot {
        let Ok(list) = self.jobs.lock() else {
            return DownloadsSnapshot {
                active: 0,
                done: 0,
                total: 0,
                jobs: Vec::new(),
            };
        };
        let mut active = 0usize;
        let mut done = 0usize;
        let mut out = Vec::with_capacity(list.len());
        for entry in list.iter() {
            match entry.job.status.as_str() {
                "queued" | "resolving" | "downloading" | "muxing" => active += 1,
                "done" => done += 1,
                _ => {}
            }
            out.push(entry.job.clone());
        }
        DownloadsSnapshot {
            active,
            done,
            total: out.len(),
            jobs: out,
        }
    }

    pub fn cancel(&self, id: &str) -> bool {
        let Ok(mut list) = self.jobs.lock() else {
            return false;
        };
        if let Some(entry) = list.iter_mut().find(|e| e.job.id == id) {
            entry.cancel.store(true, Ordering::SeqCst);
            if matches!(
                entry.job.status.as_str(),
                "queued" | "resolving" | "downloading" | "muxing"
            ) {
                entry.job.status = "cancelled".to_string();
                entry.job.error_msg = "Đã huỷ bởi người dùng".to_string();
            }
            return true;
        }
        false
    }

    pub fn retry(&self, id: &str) -> Option<DownloadJob> {
        let req = {
            let list = self.jobs.lock().ok()?;
            let entry = list.iter().find(|e| e.job.id == id)?;
            if !matches!(entry.job.status.as_str(), "error" | "cancelled") {
                return None;
            }
            DownloadRequestItem {
                video_id: entry.job.video_id.clone(),
                title: entry.job.title.clone(),
                channel: entry.job.channel.clone(),
                media_type: entry.job.media_type.clone(),
                quality: entry.job.quality.clone(),
                playlist_name: entry.job.playlist_name.clone(),
                group_by_playlist: None,
                episode_index: None,
            }
        };
        self.enqueue(vec![req]).into_iter().next()
    }

    pub fn clear_finished(&self) -> usize {
        let Ok(mut list) = self.jobs.lock() else {
            return 0;
        };
        let before = list.len();
        list.retain(|e| {
            !matches!(e.job.status.as_str(), "done" | "error" | "cancelled")
        });
        before.saturating_sub(list.len())
    }

    pub fn default_download_dir() -> PathBuf {
        let dir = std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("Downloads")
            .join("EbutYou");
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    pub fn open_output_location(&self, path_opt: Option<&str>) {
        #[cfg(target_os = "windows")]
        {
            use std::process::Command;
            if let Some(p) = path_opt {
                let trimmed = p.trim();
                if !trimmed.is_empty() && Path::new(trimmed).exists() {
                    let _ = Command::new("explorer.exe")
                        .arg(format!("/select,{trimmed}"))
                        .spawn();
                    return;
                }
            }
            let dir = self.configured_base_dir();
            let _ = Command::new("explorer.exe").arg(dir).spawn();
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = path_opt;
        }
    }

    pub fn configured_base_dir(&self) -> PathBuf {
        let cfg = self.db.get_settings().download_dir;
        let trimmed = cfg.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if std::fs::create_dir_all(&p).is_ok() {
                return p;
            }
        }
        Self::default_download_dir()
    }

    fn update_job<F: FnOnce(&mut DownloadJob)>(&self, id: &str, f: F) {
        if let Ok(mut list) = self.jobs.lock() {
            if let Some(entry) = list.iter_mut().find(|e| e.job.id == id) {
                f(&mut entry.job);
            }
        }
    }

    fn get_req(&self, id: &str) -> Option<(String, String, String, String)> {
        let list = self.jobs.lock().ok()?;
        let e = list.iter().find(|x| x.job.id == id)?;
        Some((
            e.job.video_id.clone(),
            e.job.title.clone(),
            e.job.media_type.clone(),
            e.job.quality.clone(),
        ))
    }

    async fn run_job(
        &self,
        id: String,
        cancel: Arc<AtomicBool>,
        playlist_name: String,
        group_override: Option<bool>,
        episode_index: Option<usize>,
    ) {
        let Ok(_permit) = self.sem.acquire().await else {
            return;
        };
        if cancel.load(Ordering::SeqCst) {
            return;
        }
        let Some((video_id, title, media_type, quality)) = self.get_req(&id) else {
            return;
        };

        self.update_job(&id, |j| {
            j.status = "resolving".to_string();
            j.progress = 2;
        });

        let details = match self.repo.resolve_video_details(&video_id, false).await {
            Ok(d) => d,
            Err(e) => {
                if !cancel.load(Ordering::SeqCst) {
                    self.update_job(&id, |j| {
                        j.status = "error".to_string();
                        j.error_msg = format!("Không phân giải được video: {e}");
                    });
                }
                return;
            }
        };
        if cancel.load(Ordering::SeqCst) {
            return;
        }

        let Some((chosen, peer)) = pick_download_stream(&details.streams, &media_type, &quality) else {
            self.update_job(&id, |j| {
                j.status = "error".to_string();
                j.error_msg = "Không tìm thấy luồng tải phù hợp".to_string();
            });
            return;
        };

        let resolved_label = if chosen.is_audio_only {
            let is_opus = chosen.mime_type.to_ascii_lowercase().contains("webm")
                || chosen.mime_type.to_ascii_lowercase().contains("opus");
            if is_opus { "Audio Opus".to_string() } else { "Audio M4A".to_string() }
        } else if chosen.is_adaptive_pair() {
            format!("{}p HD", chosen.height)
        } else if chosen.height > 0 {
            format!("{}p MP4", chosen.height)
        } else {
            "Video MP4".to_string()
        };

        let real_title = if !details.video.title.is_empty() && title == video_id {
            details.video.title.clone()
        } else {
            title.clone()
        };
        let suffix = if chosen.is_audio_only {
            "_audio".to_string()
        } else if chosen.height > 0 {
            format!("_{}p", chosen.height)
        } else {
            String::new()
        };
        let ext = output_extension(&chosen);
        let settings = self.db.get_settings();
        let should_group = group_override.unwrap_or(settings.group_by_playlist);
        let dl_dir = resolve_output_dir(&settings.download_dir, &playlist_name, should_group);
        if std::fs::create_dir_all(&dl_dir).is_err() {
            let _ = std::fs::create_dir_all(Self::default_download_dir());
        }
        let target_dir = if dl_dir.is_dir() {
            dl_dir
        } else {
            resolve_output_dir("", &playlist_name, should_group)
        };
        let _ = std::fs::create_dir_all(&target_dir);
        let safe_base = build_output_basename(&real_title, &suffix, episode_index);
        let out_path = unique_output_path(&target_dir, &safe_base, ext);
        let resolved_label_copy = resolved_label.clone();
        let real_title_copy = real_title.clone();
        let channel_copy = if !details.video.channel.is_empty() {
            details.video.channel.clone()
        } else {
            String::new()
        };

        self.update_job(&id, |j| {
            j.title = real_title;
            if j.channel.is_empty() && !channel_copy.is_empty() {
                j.channel = channel_copy.clone();
            }
            j.resolved_quality = resolved_label;
            j.status = "downloading".to_string();
            j.progress = 5;
        });

        let client = self.repo.client.clone();
        let dl_bytes = Arc::new(AtomicUsize::new(0));
        let total_bytes = Arc::new(AtomicUsize::new(0));

        // Lightweight progress reporter polling atomic byte counters every 250ms
        let stop_prog = Arc::new(AtomicBool::new(false));
        let sp = stop_prog.clone();
        let mgr_p = self.clone();
        let id_p = id.clone();
        let db_p = dl_bytes.clone();
        let tb_p = total_bytes.clone();
        let is_adp = chosen.is_adaptive_pair();
        let prog_task = tokio::spawn(async move {
            while !sp.load(Ordering::Relaxed) {
                let d = db_p.load(Ordering::Relaxed);
                let t = tb_p.load(Ordering::Relaxed);
                let d_mb = round_mb(d);
                let t_mb = round_mb(t);
                let pct = if t > 0 {
                    let cap = if is_adp { 88.0 } else { 96.0 };
                    let raw = 5.0 + (d as f64 / t as f64) * (cap - 5.0);
                    raw.clamp(5.0, cap) as u8
                } else {
                    15
                };
                mgr_p.update_job(&id_p, |j| {
                    if j.status == "downloading" {
                        j.progress = pct.max(j.progress);
                        j.downloaded_mb = d_mb;
                        j.total_mb = t_mb;
                    }
                });
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
        });

        let result_bytes: Result<Vec<u8>> = if is_adp {
            let v_fb = peer.as_ref().map(|p| p.url.as_str()).unwrap_or("");
            let a_fb = peer.as_ref().map(|p| p.audio_url.as_str()).unwrap_or("");
            let (rv, ra) = tokio::join!(
                download_with_fallback(
                    &client,
                    &chosen.url,
                    v_fb,
                    &chosen.user_agent,
                    &cancel,
                    &dl_bytes,
                    &total_bytes,
                ),
                download_with_fallback(
                    &client,
                    &chosen.audio_url,
                    a_fb,
                    &chosen.user_agent,
                    &cancel,
                    &dl_bytes,
                    &total_bytes,
                ),
            );
            stop_prog.store(true, Ordering::Relaxed);
            let _ = prog_task.await;
            if cancel.load(Ordering::SeqCst) {
                return;
            }
            match (rv, ra) {
                (Ok(vb), Ok(ab)) => {
                    self.update_job(&id, |j| {
                        j.status = "muxing".to_string();
                        j.progress = 92;
                        j.downloaded_mb = round_mb(vb.len() + ab.len());
                        j.total_mb = round_mb(vb.len() + ab.len());
                    });
                    match tokio::task::spawn_blocking(move || crate::mp4_muxer::mux_fmp4(&vb, &ab)).await {
                        Ok(Ok(merged)) => Ok(merged),
                        Ok(Err(e)) => Err(anyhow!("Lỗi ghép fMP4: {e}")),
                        Err(e) => Err(anyhow!("Lỗi luồng ghép: {e}")),
                    }
                }
                (Err(e), _) => Err(anyhow!("Lỗi tải video HD: {e}")),
                (_, Err(e)) => Err(anyhow!("Lỗi tải audio M4A: {e}")),
            }
        } else {
            let fb = peer.as_ref().map(|p| p.url.as_str()).unwrap_or("");
            let r = download_with_fallback(
                &client,
                &chosen.url,
                fb,
                &chosen.user_agent,
                &cancel,
                &dl_bytes,
                &total_bytes,
            )
            .await;
            stop_prog.store(true, Ordering::Relaxed);
            let _ = prog_task.await;
            r
        };

        if cancel.load(Ordering::SeqCst) {
            return;
        }

        match result_bytes {
            Ok(bytes) => {
                if let Err(e) = tokio::fs::write(&out_path, &bytes).await {
                    self.update_job(&id, |j| {
                        j.status = "error".to_string();
                        j.error_msg = format!("Lỗi ghi tệp: {e}");
                    });
                    return;
                }
                let final_mb = round_mb(bytes.len());
                let out_str = out_path.to_string_lossy().to_string();
                let dm_id = format!("dm_{}_{}", now_ms(), id);
                let _ = self.db.record_download(&DownloadedMedia {
                    id: dm_id,
                    video_id: video_id.clone(),
                    title: real_title_copy,
                    channel: channel_copy,
                    media_type: if chosen.is_audio_only { "audio".to_string() } else { "video".to_string() },
                    quality: resolved_label_copy,
                    playlist_name: if should_group { playlist_name.trim().to_string() } else { String::new() },
                    file_path: out_str.clone(),
                    size_bytes: bytes.len() as i64,
                    downloaded_at: now_ms() as i64,
                    exists: true,
                });
                self.update_job(&id, |j| {
                    j.status = "done".to_string();
                    j.progress = 100;
                    j.downloaded_mb = final_mb;
                    j.total_mb = final_mb;
                    j.output_path = out_str;
                    j.error_msg.clear();
                });
            }
            Err(e) => {
                if !cancel.load(Ordering::SeqCst) {
                    self.update_job(&id, |j| {
                        j.status = "error".to_string();
                        j.error_msg = e.to_string();
                    });
                }
            }
        }
    }
}

pub fn pick_download_stream(
    streams: &[StreamOption],
    media_type: &str,
    quality: &str,
) -> Option<(StreamOption, Option<StreamOption>)> {
    let q = quality.trim().to_ascii_lowercase();
    let is_audio = media_type.eq_ignore_ascii_case("audio") || q == "opus" || q == "m4a";

    let chosen = if is_audio {
        let want_opus = q == "opus";
        let audio_list: Vec<&StreamOption> = streams
            .iter()
            .filter(|s| s.is_audio_only && !s.is_hls)
            .collect();
        let match_pref = |s: &&StreamOption| {
            let m = s.mime_type.to_ascii_lowercase();
            if want_opus {
                m.contains("webm") || m.contains("opus")
            } else {
                m.contains("mp4") || m.contains("m4a") || m.contains("aac")
            }
        };
        audio_list
            .iter()
            .copied()
            .filter(match_pref)
            .max_by_key(|s| {
                // Prefer direct URL as primary so its -Proxy peer serves as automatic fallback
                let direct_bonus = if s.source.contains("-Proxy") { 0 } else { 1 };
                let itag_bonus = if !want_opus && s.itag == 140 { 50_000 } else { 0 };
                s.bitrate + itag_bonus + direct_bonus
            })
            .or_else(|| audio_list.iter().copied().max_by_key(|s| s.bitrate))
            .cloned()
    } else if q == "360p" {
        streams
            .iter()
            .find(|s| !s.is_audio_only && !s.is_hls && !s.is_adaptive_pair() && s.itag == 18)
            .or_else(|| {
                streams
                    .iter()
                    .find(|s| !s.is_audio_only && !s.is_hls && !s.is_adaptive_pair())
            })
            .or_else(|| {
                streams
                    .iter()
                    .find(|s| !s.is_audio_only && !s.is_hls && s.height <= 480)
            })
            .cloned()
    } else {
        let target_h = match q.as_str() {
            "1080p" => 1080,
            "480p" => 480,
            _ => 720,
        };
        let adp: Vec<&StreamOption> = streams
            .iter()
            .filter(|s| !s.is_audio_only && !s.is_hls && s.is_adaptive_pair())
            .collect();
        adp.iter()
            .copied()
            .find(|s| s.height == target_h && !s.source.contains("-Proxy"))
            .or_else(|| adp.iter().copied().find(|s| s.height == target_h))
            .or_else(|| {
                adp.iter()
                    .copied()
                    .filter(|s| s.height <= target_h)
                    .max_by_key(|s| s.height)
            })
            .or_else(|| adp.iter().copied().max_by_key(|s| s.height))
            .or_else(|| {
                streams
                    .iter()
                    .find(|s| !s.is_audio_only && !s.is_hls && !s.is_adaptive_pair())
            })
            .cloned()
    }?;

    let peer = streams
        .iter()
        .find(|p| {
            p.url != chosen.url
                && p.source.contains("-Proxy")
                && p.is_audio_only == chosen.is_audio_only
                && p.is_adaptive_pair() == chosen.is_adaptive_pair()
                && (p.height == chosen.height || p.itag == chosen.itag)
        })
        .cloned();

    Some((chosen, peer))
}

pub fn resolve_output_dir(configured_dir: &str, playlist_name: &str, group_by_playlist: bool) -> PathBuf {
    let base = if !configured_dir.trim().is_empty() {
        PathBuf::from(configured_dir.trim())
    } else {
        DownloadManager::default_download_dir()
    };
    if group_by_playlist && !playlist_name.trim().is_empty() {
        base.join(sanitize_filename(playlist_name))
    } else {
        base
    }
}

pub fn build_output_basename(title: &str, suffix: &str, episode_index: Option<usize>) -> String {
    let prefix = match episode_index {
        Some(n) if n >= 1 => format!("{n:02} - "),
        _ => String::new(),
    };
    format!("{prefix}{}{suffix}", sanitize_filename(title))
}

#[cfg(target_os = "windows")]
pub fn pick_folder_dialog() -> Option<String> {
    use std::ffi::c_void;
    const BIF_RETURNONLYFSDIRS: u32 = 0x0001;
    const BIF_NEWDIALOGSTYLE: u32 = 0x0040;
    const MAX_PATH: usize = 260;

    #[repr(C)]
    struct BrowseInfoW {
        hwnd_owner: *mut c_void,
        pidl_root: *mut c_void,
        psz_display_name: *mut u16,
        lpsz_title: *const u16,
        ul_flags: u32,
        lpfn: *const c_void,
        l_param: isize,
        i_image: i32,
    }

    #[link(name = "shell32")]
    extern "system" {
        fn SHBrowseForFolderW(bi: *mut BrowseInfoW) -> *mut c_void;
        fn SHGetPathFromIDListW(pidl: *const c_void, psz_path: *mut u16) -> i32;
    }
    #[link(name = "ole32")]
    extern "system" {
        fn CoTaskMemFree(pv: *mut c_void);
    }

    let title: Vec<u16> = "Chon thu muc luu file tai xuong EbutYou"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut disp = [0u16; MAX_PATH];
    let mut bi = BrowseInfoW {
        hwnd_owner: std::ptr::null_mut(),
        pidl_root: std::ptr::null_mut(),
        psz_display_name: disp.as_mut_ptr(),
        lpsz_title: title.as_ptr(),
        ul_flags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
        lpfn: std::ptr::null(),
        l_param: 0,
        i_image: 0,
    };
    unsafe {
        let pidl = SHBrowseForFolderW(&mut bi);
        if pidl.is_null() {
            return None;
        }
        let mut path_buf = [0u16; MAX_PATH * 2];
        let ok = SHGetPathFromIDListW(pidl, path_buf.as_mut_ptr());
        CoTaskMemFree(pidl);
        if ok == 0 {
            return None;
        }
        let len = path_buf.iter().position(|&c| c == 0).unwrap_or(path_buf.len());
        let s = String::from_utf16_lossy(&path_buf[..len]);
        if s.trim().is_empty() { None } else { Some(s) }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn pick_folder_dialog() -> Option<String> {
    None
}

pub fn sanitize_filename(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| match c {
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\r' | '\n' => '_',
            _ => c,
        })
        .collect::<String>()
        .trim()
        .chars()
        .take(70)
        .collect();
    if cleaned.is_empty() {
        "ebutyou_media".to_string()
    } else {
        cleaned
    }
}

pub fn output_extension(s: &StreamOption) -> &'static str {
    if s.is_audio_only {
        let m = s.mime_type.to_ascii_lowercase();
        if m.contains("webm") || m.contains("opus") {
            ".webm"
        } else {
            ".m4a"
        }
    } else {
        ".mp4"
    }
}

fn unique_output_path(dir: &Path, base_name: &str, ext: &str) -> PathBuf {
    let first = dir.join(format!("{base_name}{ext}"));
    if !first.exists() {
        return first;
    }
    for i in 1..200 {
        let cand = dir.join(format!("{base_name} ({i}){ext}"));
        if !cand.exists() {
            return cand;
        }
    }
    dir.join(format!("{base_name}_{}{ext}", now_ms()))
}

fn parse_range_total(val: Option<&header::HeaderValue>) -> Option<usize> {
    let s = val?.to_str().ok()?;
    let slash = s.rfind('/')?;
    s[slash + 1..].trim().parse::<usize>().ok()
}

fn round_mb(bytes: usize) -> f64 {
    ((bytes as f64) / (1024.0 * 1024.0) * 100.0).round() / 100.0
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

async fn fetch_chunk(
    client: &reqwest::Client,
    url: &str,
    ua: &str,
    start: usize,
    end: usize,
    cancel: &AtomicBool,
) -> Result<Vec<u8>> {
    let mut last_err: Option<anyhow::Error> = None;
    for _ in 0..3 {
        if cancel.load(Ordering::SeqCst) {
            return Err(anyhow!("Đã huỷ"));
        }
        let mut req = client
            .get(url)
            .header("Accept-Encoding", "identity")
            .header("Range", format!("bytes={start}-{end}"))
            .timeout(Duration::from_secs(20));
        if !ua.is_empty() {
            req = req.header("User-Agent", ua);
        }
        match req.send().await {
            Ok(resp) if resp.status().is_success() || resp.status() == StatusCode::PARTIAL_CONTENT => {
                match resp.bytes().await {
                    Ok(b) if !b.is_empty() => return Ok(b.to_vec()),
                    Ok(_) => last_err = Some(anyhow!("Empty chunk {start}-{end}")),
                    Err(e) => last_err = Some(e.into()),
                }
            }
            Ok(resp) => last_err = Some(anyhow!("HTTP {}", resp.status())),
            Err(e) => last_err = Some(e.into()),
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    Err(last_err.unwrap_or_else(|| anyhow!("Chunk {start}-{end} failed")))
}

async fn download_stream_bytes(
    client: &reqwest::Client,
    url: &str,
    ua: &str,
    cancel: &Arc<AtomicBool>,
    dl_bytes: &Arc<AtomicUsize>,
    total_bytes: &Arc<AtomicUsize>,
) -> Result<(Vec<u8>, usize)> {
    if cancel.load(Ordering::SeqCst) {
        return Err(anyhow!("Đã huỷ"));
    }
    let mut req0 = client
        .get(url)
        .header("Accept-Encoding", "identity")
        .header("Range", format!("bytes=0-{}", CHUNK_BYTES - 1))
        .timeout(Duration::from_secs(20));
    if !ua.is_empty() {
        req0 = req0.header("User-Agent", ua);
    }
    let resp0 = req0.send().await?;
    let st0 = resp0.status();
    if st0.as_u16() >= 400 {
        return Err(anyhow!("HTTP {st0}"));
    }
    let total_hdr = parse_range_total(resp0.headers().get(header::CONTENT_RANGE)).unwrap_or(0);
    let chunk0 = resp0.bytes().await?.to_vec();
    if chunk0.is_empty() {
        return Err(anyhow!("Luồng rỗng"));
    }
    if st0 == StatusCode::OK && total_hdr == 0 {
        let len = chunk0.len();
        total_bytes.fetch_add(len, Ordering::Relaxed);
        dl_bytes.fetch_add(len, Ordering::Relaxed);
        return Ok((chunk0, len));
    }
    if total_hdr == 0 || chunk0.len() >= total_hdr {
        let len = chunk0.len();
        total_bytes.fetch_add(len, Ordering::Relaxed);
        dl_bytes.fetch_add(len, Ordering::Relaxed);
        return Ok((chunk0, len));
    }

    total_bytes.fetch_add(total_hdr, Ordering::Relaxed);
    let copy0 = chunk0.len().min(total_hdr);
    dl_bytes.fetch_add(copy0, Ordering::Relaxed);

    let mut full = vec![0u8; total_hdr];
    full[..copy0].copy_from_slice(&chunk0[..copy0]);

    let sem = Arc::new(Semaphore::new(PARALLEL_WORKERS));
    let mut join_set = tokio::task::JoinSet::new();
    let mut pos = copy0;
    while pos < total_hdr {
        let end = (pos + CHUNK_BYTES - 1).min(total_hdr - 1);
        let c = client.clone();
        let u = url.to_string();
        let agent = ua.to_string();
        let s = sem.clone();
        let cflag = cancel.clone();
        let dl_c = dl_bytes.clone();
        join_set.spawn(async move {
            let _permit = s.acquire_owned().await.map_err(|e| anyhow!("{e}"))?;
            let bytes = fetch_chunk(&c, &u, &agent, pos, end, &cflag).await?;
            dl_c.fetch_add(bytes.len(), Ordering::Relaxed);
            Ok::<(usize, Vec<u8>), anyhow::Error>((pos, bytes))
        });
        pos = end + 1;
    }

    while let Some(res) = join_set.join_next().await {
        if cancel.load(Ordering::SeqCst) {
            join_set.abort_all();
            return Err(anyhow!("Đã huỷ"));
        }
        let (offset, bytes) = res.map_err(|e| anyhow!("{e}"))??;
        let end = (offset + bytes.len()).min(total_hdr);
        let len = end.saturating_sub(offset);
        if len > 0 {
            full[offset..end].copy_from_slice(&bytes[..len]);
        }
    }
    Ok((full, total_hdr))
}

async fn download_with_fallback(
    client: &reqwest::Client,
    primary_url: &str,
    fallback_url: &str,
    ua: &str,
    cancel: &Arc<AtomicBool>,
    dl_bytes: &Arc<AtomicUsize>,
    total_bytes: &Arc<AtomicUsize>,
) -> Result<Vec<u8>> {
    let before_dl = dl_bytes.load(Ordering::Relaxed);
    let before_tb = total_bytes.load(Ordering::Relaxed);
    match download_stream_bytes(client, primary_url, ua, cancel, dl_bytes, total_bytes).await {
        Ok((b, _)) => Ok(b),
        Err(first_err) => {
            if !cancel.load(Ordering::SeqCst) && !fallback_url.is_empty() && fallback_url != primary_url {
                // Roll back partial counters before retrying fallback peer
                let d_diff = dl_bytes.load(Ordering::Relaxed).saturating_sub(before_dl);
                let t_diff = total_bytes.load(Ordering::Relaxed).saturating_sub(before_tb);
                let _ = dl_bytes.fetch_sub(d_diff, Ordering::Relaxed);
                let _ = total_bytes.fetch_sub(t_diff, Ordering::Relaxed);
                download_stream_bytes(client, fallback_url, ua, cancel, dl_bytes, total_bytes)
                    .await
                    .map(|(b, _)| b)
            } else {
                Err(first_err)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(itag: i32, h: i32, mime: &str, audio_only: bool, audio_url: &str, br: i64, src: &str) -> StreamOption {
        StreamOption {
            url: format!("https://example.com/{itag}/{src}"),
            proxy_url: String::new(),
            mime_type: mime.to_string(),
            quality_label: if audio_only { "Audio".to_string() } else { format!("{h}p") },
            itag,
            bitrate: br,
            height: h,
            is_audio_only: audio_only,
            is_hls: false,
            user_agent: String::new(),
            source: src.to_string(),
            audio_url: audio_url.to_string(),
            audio_proxy_url: String::new(),
            audio_mime_type: if audio_url.is_empty() { String::new() } else { "audio/mp4".to_string() },
            audio_itag: if audio_url.is_empty() { 0 } else { 140 },
        }
    }

    #[test]
    fn test_pick_download_stream_video_and_audio() {
        let streams = vec![
            mk(18, 360, "video/mp4", false, "", 500_000, "Invidious"),
            mk(18, 360, "video/mp4", false, "", 500_000, "Invidious-Proxy"),
            mk(137, 1080, "video/mp4", false, "https://example.com/a140", 3_000_000, "Invidious"),
            mk(137, 1080, "video/mp4", false, "https://example.com/a140p", 3_000_000, "Invidious-Proxy"),
            mk(136, 720, "video/mp4", false, "https://example.com/a140", 1_500_000, "Invidious"),
            mk(140, 0, "audio/mp4", true, "", 128_000, "Invidious"),
            mk(251, 0, "audio/webm", true, "", 160_000, "Invidious"),
            mk(251, 0, "audio/webm", true, "", 160_000, "Invidious-Proxy"),
        ];

        let (v1080, p1080) = pick_download_stream(&streams, "video", "1080p").unwrap();
        assert_eq!(v1080.height, 1080);
        assert!(p1080.is_some());

        let (v360, p360) = pick_download_stream(&streams, "video", "360p").unwrap();
        assert_eq!(v360.itag, 18);
        assert!(p360.is_some());

        let (a_opus, p_opus) = pick_download_stream(&streams, "audio", "opus").unwrap();
        assert_eq!(a_opus.itag, 251);
        assert!(p_opus.is_some());

        let (a_m4a, _) = pick_download_stream(&streams, "audio", "m4a").unwrap();
        assert_eq!(a_m4a.itag, 140);
    }

    #[test]
    fn test_safe_filename_and_ext() {
        assert_eq!(sanitize_filename("Song: A/B*C?"), "Song_ A_B_C_");
        assert_eq!(sanitize_filename("   "), "ebutyou_media");
        let opus = mk(251, 0, "audio/webm", true, "", 160_000, "Invidious");
        let m4a = mk(140, 0, "audio/mp4", true, "", 128_000, "Invidious");
        let mp4 = mk(18, 360, "video/mp4", false, "", 500_000, "Invidious");
        assert_eq!(output_extension(&opus), ".webm");
        assert_eq!(output_extension(&m4a), ".m4a");
        assert_eq!(output_extension(&mp4), ".mp4");
    }

    #[test]
    fn test_playlist_dir_and_episode_prefix() {
        let p = resolve_output_dir(r"D:\Videos\EbutYou", "Tay Du Ky: 1986", true);
        assert_eq!(p, PathBuf::from(r"D:\Videos\EbutYou").join("Tay Du Ky_ 1986"));
        let p_flat = resolve_output_dir(r"D:\Videos\EbutYou", "Tay Du Ky", false);
        assert_eq!(p_flat, PathBuf::from(r"D:\Videos\EbutYou"));
        assert_eq!(build_output_basename("Tap Mot", "_720p", Some(1)), "01 - Tap Mot_720p");
        assert_eq!(build_output_basename("Single", "_audio", None), "Single_audio");
    }
}

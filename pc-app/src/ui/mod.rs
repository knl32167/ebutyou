//! EbutYou PC v2.0.0 — Pure Rust Native Desktop UI (`eframe`/`egui` + `libmpv`, ZERO Edge/WebView!).

pub mod feed_view;
pub mod fonts;
pub mod i18n;
pub mod icons;
pub mod library_views;
pub mod modals;
pub mod smooth_scroll;
pub mod thumb_cache;
pub mod watch_view;

use crate::models::{
    select_best_stream_index, select_fallback_stream_index, AccountStatus, AppSettings,
    DownloadedMedia, FeedPage, PlaylistResult, SubscribedChannel, VideoDetails, VideoItem,
};
use crate::mpv_player::{MpvGlRenderer, MpvPlayer};
use crate::server::AppState;
use crate::tray::{spawn_native_tray, TrayEvent};
use eframe::egui::{self, Color32, RichText, Rounding, Sense, Stroke, Vec2};
use i18n::tr;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};
use thumb_cache::ThumbCache;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Home,
    Explore,
    Saved,
    Offline,
    Profile,
    Watch,
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub surface: Color32,
    pub chip: Color32,
    pub hover: Color32,
    pub nav_active: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub thumb_bg: Color32,
}

impl Palette {
    pub fn of(dark: bool) -> Self {
        if dark {
            Self {
                dark: true,
                bg: Color32::from_rgb(11, 15, 20),
                surface: Color32::from_rgb(20, 25, 34),
                chip: Color32::from_rgb(30, 37, 48),
                hover: Color32::from_rgb(28, 36, 48),
                nav_active: Color32::from_rgb(33, 42, 56),
                border: Color32::from_rgb(38, 46, 58),
                text: Color32::from_rgb(241, 245, 249),
                muted: Color32::from_rgb(148, 163, 184),
                accent: Color32::from_rgb(255, 0, 51),
                thumb_bg: Color32::from_rgb(24, 30, 39),
            }
        } else {
            Self {
                dark: false,
                bg: Color32::WHITE,
                surface: Color32::from_rgb(248, 250, 252),
                chip: Color32::from_rgb(238, 242, 246),
                hover: Color32::from_rgb(241, 245, 249),
                nav_active: Color32::from_rgb(230, 236, 245),
                border: Color32::from_rgb(220, 226, 234),
                text: Color32::from_rgb(15, 23, 42),
                muted: Color32::from_rgb(100, 116, 139),
                accent: Color32::from_rgb(229, 0, 45),
                thumb_bg: Color32::from_rgb(230, 234, 240),
            }
        }
    }

    pub fn accent_text_inv_bg(&self) -> Color32 {
        self.text
    }
}

pub struct DlConfigRow {
    pub video_id: String,
    pub title: String,
    pub channel: String,
    pub media_type: String,
    pub quality: String,
}

enum UiMsg {
    FeedLoaded {
        seq: u64,
        append: bool,
        res: Result<FeedPage, String>,
    },
    PlaylistLoaded {
        seq: u64,
        res: Result<PlaylistResult, String>,
    },
    Suggestions(u64, Vec<String>),
    VideoResolved {
        seq: u64,
        start_sec: f64,
        audio_only: bool,
        res: Result<VideoDetails, String>,
    },
    NextDetails {
        vid: String,
        desc: String,
        subs: String,
        related: Vec<VideoItem>,
    },
    RelatedMoreLoaded {
        seq: u64,
        items: Vec<VideoItem>,
        next_page: usize,
        has_more: bool,
    },
    AccountUpdated(AccountStatus, Option<String>),
    PairSendDone(Result<String, String>),
}

pub struct EbutDesktopApp {
    pub state: AppState,
    rt: tokio::runtime::Handle,
    egui_ctx: egui::Context,
    local_port: u16,
    #[allow(dead_code)]
    data_dir: PathBuf,
    pub settings: AppSettings,
    pub palette: Palette,
    pub account: AccountStatus,
    pub mpv: Option<MpvPlayer>,
    pub mpv_gl: Option<std::sync::Arc<std::sync::Mutex<MpvGlRenderer>>>,
    pub mpv_init_error: Option<String>,
    pub thumbs: ThumbCache,
    smooth_scroll: smooth_scroll::SmoothWheelScroll,
    tray_rx: Receiver<TrayEvent>,
    msg_tx: Sender<UiMsg>,
    msg_rx: Receiver<UiMsg>,

    pub active_tab: ActiveTab,
    pub prev_tab: ActiveTab,
    pub sidebar_collapsed: bool,
    pub fullscreen: bool,
    pub quitting: bool,

    // Feed / Search
    pub active_chip: String,
    pub is_search: bool,
    pub search_input: String,
    pub search_query: String,
    pub suggestions: Vec<String>,
    pub show_suggestions: bool,
    suggest_selected: Option<usize>,
    search_typed_backup: String,
    search_pill_rect: egui::Rect,
    ime_composing: bool,
    suggest_seq: u64,
    last_suggest_query: String,
    pub active_playlist: Option<PlaylistResult>,
    pub feed_items: Vec<VideoItem>,
    pub feed_continuation: String,
    pub feed_source: String,
    pub feed_loading: bool,
    pub feed_error: Option<String>,
    pub feed_scroll_reset: bool,
    pub feed_last_append: Option<Instant>,
    feed_seq: u64,

    // Batch selection
    pub multi_select_mode: bool,
    pub batch_selected: HashMap<String, VideoItem>,

    // Watch state
    pub current_video: Option<VideoItem>,
    pub current_details: Option<VideoDetails>,
    pub current_stream_idx: usize,
    pub audio_only: bool,
    /// Persists user's Audio/Video toggle across videos for the entire app session (resets on full exit).
    pub session_audio_only: bool,
    tried_streams: HashSet<usize>,
    pub watch_scrolled_past_title: bool,
    pub video_fill_mode: bool,
    pub playback_speed: f64,
    pub watch_loading: bool,
    pub watch_error: String,
    pub watch_description: String,
    pub watch_subs_text: String,
    pub watch_related: Vec<VideoItem>,
    pub watch_related_loading: bool,
    pub watch_related_page: usize,
    pub watch_related_has_more: bool,
    pub watch_related_last_load: Option<Instant>,
    pub watch_scroll_reset: bool,
    pub desc_expanded: bool,
    pub seeking_active: bool,
    pub seek_preview_sec: f64,
    pub queue: Vec<VideoItem>,
    watch_seq: u64,
    eof_handled: bool,

    // Library / Offline
    pub lib_subtab: usize,
    pub saved_videos: Vec<VideoItem>,
    pub saved_ids: HashSet<String>,
    pub watch_history: Vec<VideoItem>,
    pub subscriptions: Vec<SubscribedChannel>,
    pub sub_ids: HashSet<String>,
    pub offline_items: Vec<DownloadedMedia>,
    pub offline_filter_type: String,
    pub offline_filter_pl: String,

    // Modals
    pub show_downloads_drawer: bool,
    pub show_download_modal: bool,
    pub dl_rows: Vec<DlConfigRow>,
    pub dl_group_by_playlist: bool,
    pub dl_playlist_name: String,

    pub show_account_modal: bool,
    pub acc_tab: usize,
    pub pair_send_pin: String,
    pub pair_send_ip: String,
    pub pair_send_msg: String,
    pub cookie_input: String,
    pub cookie_msg: String,
    last_pair_poll: Instant,

    pub show_settings_modal: bool,

    toast_msg: Option<(String, Instant)>,
    focus_search_next: bool,
}

impl EbutDesktopApp {
    fn new(
        cc: &eframe::CreationContext<'_>,
        state: AppState,
        rt: tokio::runtime::Handle,
        local_port: u16,
        data_dir: PathBuf,
    ) -> Self {
        fonts::install_fonts(&cc.egui_ctx);
        let settings = state.db.get_settings();
        let palette = Palette::of(settings.dark_theme);
        apply_egui_visuals(&cc.egui_ctx, palette);

        let (tray_tx, tray_rx) = mpsc::channel();
        spawn_native_tray(tray_tx, cc.egui_ctx.clone());

        let (msg_tx, msg_rx) = mpsc::channel();

        let (mpv, mpv_gl, mpv_init_error) = match MpvPlayer::new(&data_dir) {
            Ok(p) => {
                let gl_res = cc.gl.as_ref().map(|gl| {
                    MpvGlRenderer::new(&p, gl.clone(), cc.egui_ctx.clone())
                });
                match gl_res {
                    Some(Ok(r)) => (Some(p), Some(std::sync::Arc::new(std::sync::Mutex::new(r))), None),
                    Some(Err(e)) => (Some(p), None, Some(format!("OpenGL mpv init error: {e}"))),
                    None => (Some(p), None, Some("No OpenGL context".to_string())),
                }
            }
            Err(e) => (None, None, Some(e)),
        };

        let thumbs = ThumbCache::new(state.repo.client.clone(), local_port, rt.clone());
        let account = state.db.get_account_status();
        let dl_group = settings.group_by_playlist;

        let mut app = Self {
            state,
            rt,
            egui_ctx: cc.egui_ctx.clone(),
            local_port,
            data_dir,
            settings,
            palette,
            account,
            mpv,
            mpv_gl,
            mpv_init_error,
            thumbs,
            smooth_scroll: smooth_scroll::SmoothWheelScroll::new(),
            tray_rx,
            msg_tx,
            msg_rx,
            active_tab: ActiveTab::Home,
            prev_tab: ActiveTab::Home,
            sidebar_collapsed: false,
            fullscreen: false,
            quitting: false,
            active_chip: String::new(),
            is_search: false,
            search_input: String::new(),
            search_query: String::new(),
            suggestions: Vec::new(),
            show_suggestions: false,
            suggest_selected: None,
            search_typed_backup: String::new(),
            search_pill_rect: egui::Rect::NOTHING,
            ime_composing: false,
            suggest_seq: 0,
            last_suggest_query: String::new(),
            active_playlist: None,
            feed_items: Vec::new(),
            feed_continuation: String::new(),
            feed_source: String::new(),
            feed_loading: false,
            feed_error: None,
            feed_scroll_reset: false,
            feed_last_append: None,
            feed_seq: 0,
            multi_select_mode: false,
            batch_selected: HashMap::new(),
            current_video: None,
            current_details: None,
            current_stream_idx: 0,
            audio_only: false,
            session_audio_only: false,
            tried_streams: HashSet::new(),
            watch_scrolled_past_title: false,
            video_fill_mode: false,
            playback_speed: 1.0,
            watch_loading: false,
            watch_error: String::new(),
            watch_description: String::new(),
            watch_subs_text: String::new(),
            watch_related: Vec::new(),
            watch_related_loading: false,
            watch_related_page: 1,
            watch_related_has_more: true,
            watch_related_last_load: None,
            watch_scroll_reset: false,
            desc_expanded: false,
            seeking_active: false,
            seek_preview_sec: 0.0,
            queue: Vec::new(),
            watch_seq: 0,
            eof_handled: false,
            lib_subtab: 0,
            saved_videos: Vec::new(),
            saved_ids: HashSet::new(),
            watch_history: Vec::new(),
            subscriptions: Vec::new(),
            sub_ids: HashSet::new(),
            offline_items: Vec::new(),
            offline_filter_type: "all".to_string(),
            offline_filter_pl: String::new(),
            show_downloads_drawer: false,
            show_download_modal: false,
            dl_rows: Vec::new(),
            dl_group_by_playlist: dl_group,
            dl_playlist_name: String::new(),
            show_account_modal: false,
            acc_tab: 0,
            pair_send_pin: String::new(),
            pair_send_ip: String::new(),
            pair_send_msg: String::new(),
            cookie_input: String::new(),
            cookie_msg: String::new(),
            last_pair_poll: Instant::now(),
            show_settings_modal: false,
            toast_msg: None,
            focus_search_next: false,
        };
        app.refresh_library();
        app.refresh_offline();
        app.load_feed(false);
        app.refresh_account_profile_if_needed();
        app
    }

    pub fn open_video_by_id(&mut self, vid: String) {
        let item = VideoItem {
            id: vid.clone(),
            title: vid.clone(),
            channel: String::new(),
            channel_id: String::new(),
            views_text: String::new(),
            published_text: String::new(),
            duration_text: String::new(),
            thumbnail_url: format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg"),
            channel_avatar_url: String::new(),
            is_live: false,
        };
        self.open_video(item, self.session_audio_only, 0.0);
    }

    pub fn can_go_back(&self) -> bool {
        self.fullscreen
            || self.active_tab == ActiveTab::Watch
            || self.is_search
            || self.active_playlist.is_some()
            || self.active_tab != ActiveTab::Home
    }

    pub fn go_back(&mut self, ctx: &egui::Context) {
        if self.fullscreen {
            self.toggle_fullscreen(ctx);
        } else if self.active_tab == ActiveTab::Watch {
            self.active_tab = self.prev_tab;
        } else if self.is_search || self.active_playlist.is_some() {
            self.is_search = false;
            self.active_playlist = None;
            self.show_suggestions = false;
            self.suggest_selected = None;
            self.active_tab = ActiveTab::Home;
            self.load_feed(false);
        } else if self.active_tab != ActiveTab::Home {
            self.active_tab = ActiveTab::Home;
            self.load_feed(false);
        }
    }

    pub fn toast(&mut self, msg: &str) {
        self.toast_msg = Some((msg.to_string(), Instant::now() + Duration::from_secs(3)));
    }

    pub fn apply_theme(&mut self, ctx: &egui::Context) {
        self.palette = Palette::of(self.settings.dark_theme);
        apply_egui_visuals(ctx, self.palette);
    }

    pub fn set_language(&mut self, lang: &str) {
        self.settings.language = if lang == "en" { "en".to_string() } else { "vi".to_string() };
        let _ = self.state.db.save_settings(&self.settings);
        let en = self.settings.language == "en";
        self.toast(tr(en, "Đã chuyển sang Tiếng Việt", "Switched to English"));
    }

    pub fn refresh_library(&mut self) {
        self.saved_videos = self.state.db.get_saved_videos().unwrap_or_default();
        self.saved_ids = self.saved_videos.iter().map(|v| v.id.clone()).collect();
        self.watch_history = self.state.db.get_watch_history(120).unwrap_or_default();
        self.subscriptions = self.state.db.get_subscriptions().unwrap_or_default();
        self.sub_ids = self.subscriptions.iter().map(|s| s.channel_id.clone()).collect();
    }

    pub fn refresh_offline(&mut self) {
        self.offline_items = self.state.db.get_downloads().unwrap_or_default();
    }

    pub fn toggle_saved(&mut self, v: VideoItem) {
        let en = self.settings.language == "en";
        if let Ok(now_saved) = self.state.db.toggle_saved(&v) {
            self.refresh_library();
            self.toast(if now_saved {
                tr(en, "Đã lưu video", "Saved video")
            } else {
                tr(en, "Đã bỏ lưu video", "Removed from Saved")
            });
        }
    }

    pub fn toggle_subscribe(&mut self, ch_id: &str, ch_name: &str, avatar: &str) {
        let en = self.settings.language == "en";
        if let Ok(subbed) = self.state.db.toggle_subscribed(ch_id, ch_name, avatar) {
            self.refresh_library();
            self.toast(if subbed {
                tr(en, "Đã đăng ký kênh", "Subscribed")
            } else {
                tr(en, "Đã huỷ đăng ký", "Unsubscribed")
            });
        }
    }

    pub fn toggle_batch(&mut self, v: &VideoItem) {
        if self.batch_selected.contains_key(&v.id) {
            self.batch_selected.remove(&v.id);
        } else {
            self.batch_selected.insert(v.id.clone(), v.clone());
        }
    }

    pub fn add_to_queue(&mut self, v: VideoItem, play_next: bool) {
        let en = self.settings.language == "en";
        self.queue.retain(|x| x.id != v.id);
        if play_next {
            self.queue.insert(0, v);
            self.toast(tr(en, "Sẽ phát tiếp theo", "Will play next"));
        } else {
            self.queue.push(v);
            self.toast(tr(en, "Đã thêm vào hàng đợi", "Added to queue"));
        }
    }

    pub fn open_download_modal(&mut self, videos: Vec<VideoItem>, playlist_name: String) {
        self.dl_rows = videos
            .into_iter()
            .filter(|v| !v.id.is_empty() && !v.is_live)
            .map(|v| DlConfigRow {
                video_id: v.id,
                title: v.title,
                channel: v.channel,
                media_type: "video".to_string(),
                quality: "720p".to_string(),
            })
            .collect();
        if self.dl_rows.is_empty() {
            return;
        }
        self.dl_playlist_name = playlist_name;
        self.dl_group_by_playlist = self.settings.group_by_playlist;
        self.show_download_modal = true;
    }

    pub fn submit_search(&mut self) {
        let q = self.search_input.trim().to_string();
        if q.is_empty() {
            return;
        }
        self.show_suggestions = false;
        self.suggest_selected = None;
        self.search_typed_backup.clear();
        self.search_query = q.clone();
        self.is_search = true;
        self.active_tab = ActiveTab::Home;

        if let Some(pl_id) = crate::parsers::extract_playlist_id(&q) {
            self.feed_seq += 1;
            let seq = self.feed_seq;
            self.feed_loading = true;
            self.feed_error = None;
            self.feed_items.clear();
            self.feed_scroll_reset = true;
            let repo = self.state.repo.clone();
            let tx = self.msg_tx.clone();
            let ctx_c = self.egui_ctx.clone();
            self.rt.spawn(async move {
                let res = repo.fetch_playlist(&pl_id).await.map_err(|e| e.to_string());
                let _ = tx.send(UiMsg::PlaylistLoaded { seq, res });
                ctx_c.request_repaint();
            });
            return;
        }

        self.active_playlist = None;
        let _ = self.state.db.record_search(&q);
        self.load_feed(false);
    }

    pub fn load_feed(&mut self, append: bool) {
        if append {
            if self.feed_loading || self.feed_continuation.is_empty() {
                return;
            }
            if let Some(last) = self.feed_last_append {
                if last.elapsed() < Duration::from_millis(1200) {
                    return;
                }
            }
            self.feed_last_append = Some(Instant::now());
        } else {
            self.feed_last_append = None;
            self.smooth_scroll.reset();
        }
        self.feed_seq += 1;
        let seq = self.feed_seq;
        let cont = if append {
            self.feed_continuation.clone()
        } else {
            self.feed_items.clear();
            self.feed_continuation.clear();
            self.feed_scroll_reset = true;
            String::new()
        };
        self.feed_loading = true;
        self.feed_error = None;

        let repo = self.state.repo.clone();
        let tx = self.msg_tx.clone();
        let ctx_c = self.egui_ctx.clone();
        let is_search = self.is_search;
        let q = self.search_query.clone();
        let is_explore = self.active_tab == ActiveTab::Explore && !is_search;
        let chip = self.active_chip.clone();
        let seeds = self.state.db.get_habit_seeds();

        self.rt.spawn(async move {
            let res = if is_search {
                repo.search_videos(&q, &cont).await
            } else if is_explore {
                repo.fetch_explore_feed(&cont).await
            } else {
                repo.fetch_home_feed(&chip, &cont, &seeds).await
            }
            .map_err(|e| e.to_string());
            let _ = tx.send(UiMsg::FeedLoaded { seq, append, res });
            ctx_c.request_repaint();
        });
    }

    pub fn open_video(&mut self, v: VideoItem, audio_only: bool, start_sec: f64) {
        self.open_video_inner(v, audio_only, start_sec, false);
    }

    pub fn open_video_fresh(&mut self, v: VideoItem, audio_only: bool, start_sec: f64) {
        self.open_video_inner(v, audio_only, start_sec, true);
    }

    fn open_video_inner(&mut self, v: VideoItem, audio_only: bool, start_sec: f64, fresh: bool) {
        if self.active_tab != ActiveTab::Watch {
            self.prev_tab = self.active_tab;
        }
        self.active_tab = ActiveTab::Watch;
        self.current_video = Some(v.clone());
        self.audio_only = audio_only;
        self.tried_streams.clear();
        self.watch_scrolled_past_title = false;
        self.video_fill_mode = false;
        self.watch_loading = true;
        self.watch_error.clear();
        if let Some(mpv) = &self.mpv {
            mpv.clear_error();
        }
        if !audio_only {
            if let Some(gl_arc) = &self.mpv_gl {
                if let Ok(mut r) = gl_arc.lock() {
                    r.mark_dirty();
                }
            }
        }
        self.watch_description.clear();
        self.watch_subs_text.clear();
        self.watch_related.clear();
        self.watch_related_loading = false;
        self.watch_related_page = 1;
        self.watch_related_has_more = true;
        self.watch_related_last_load = None;
        self.watch_scroll_reset = true;
        self.smooth_scroll.reset();
        self.desc_expanded = false;
        self.eof_handled = false;

        let _ = self.state.db.record_watch(&v);
        self.refresh_library();

        self.watch_seq += 1;
        let seq = self.watch_seq;
        let repo = self.state.repo.clone();
        let tx = self.msg_tx.clone();
        let ctx_c = self.egui_ctx.clone();
        let vid = v.id.clone();

        self.rt.spawn(async move {
            if fresh {
                repo.rotate_top_mirror();
            }
            let res = repo.resolve_video_details(&vid, fresh).await.map_err(|e| e.to_string());
            let _ = tx.send(UiMsg::VideoResolved {
                seq,
                start_sec,
                audio_only,
                res,
            });
            ctx_c.request_repaint();
            if let Some((desc, subs, related)) = repo.fetch_next_details(&vid).await {
                let _ = tx.send(UiMsg::NextDetails {
                    vid,
                    desc,
                    subs,
                    related,
                });
                ctx_c.request_repaint();
            }
        });
    }

    pub fn load_more_related(&mut self) {
        if self.watch_related_loading || !self.watch_related_has_more {
            return;
        }
        if let Some(last) = self.watch_related_last_load {
            if last.elapsed() < Duration::from_millis(1200) {
                return;
            }
        }
        let Some(cv) = self.current_video.clone() else {
            return;
        };
        let page = self.watch_related_page.saturating_add(1);
        if page > 15 {
            self.watch_related_has_more = false;
            return;
        }
        self.watch_related_loading = true;
        self.watch_related_last_load = Some(Instant::now());

        let title_seed: String = cv
            .title
            .split_whitespace()
            .filter(|w| w.chars().count() >= 2)
            .take(4)
            .collect::<Vec<_>>()
            .join(" ");
        let seed_query = if !cv.channel.trim().is_empty() && !title_seed.is_empty() {
            format!("{} {}", cv.channel.trim(), title_seed)
        } else if !cv.channel.trim().is_empty() {
            cv.channel.trim().to_string()
        } else if !title_seed.is_empty() {
            title_seed
        } else {
            "nhạc acoustic chill việt nam".to_string()
        };

        let seq = self.watch_seq;
        let cur_id = cv.id.clone();
        let repo = self.state.repo.clone();
        let tx = self.msg_tx.clone();
        let ctx_c = self.egui_ctx.clone();

        self.rt.spawn(async move {
            let cont = format!("inv_p:{page}");
            let (items, has_more) = match repo.search_videos(&seed_query, &cont).await {
                Ok(p) => {
                    let filtered: Vec<VideoItem> = p
                        .items
                        .into_iter()
                        .filter(|x| x.id != cur_id && !x.id.is_empty())
                        .collect();
                    (!filtered.is_empty(), filtered)
                }
                Err(_) => (false, Vec::new()),
            };
            let _ = tx.send(UiMsg::RelatedMoreLoaded {
                seq,
                items: has_more,
                next_page: page,
                has_more: items && page < 15,
            });
            ctx_c.request_repaint();
        });
    }

    pub fn open_offline_item(&mut self, item: DownloadedMedia) {
        if self.active_tab != ActiveTab::Watch {
            self.prev_tab = self.active_tab;
        }
        self.active_tab = ActiveTab::Watch;
        let is_audio = item.media_type == "audio";
        self.audio_only = is_audio;
        self.tried_streams.clear();
        self.watch_scrolled_past_title = false;
        self.video_fill_mode = false;
        self.watch_loading = false;
        self.watch_error.clear();
        self.eof_handled = false;
        self.watch_description = item.file_path.clone();
        self.watch_related.clear();
        if !is_audio {
            if let Some(gl_arc) = &self.mpv_gl {
                if let Ok(mut r) = gl_arc.lock() {
                    r.mark_dirty();
                }
            }
        }
        let v = VideoItem {
            id: item.video_id.clone(),
            title: item.title.clone(),
            channel: if !item.playlist_name.is_empty() {
                format!("Playlist: {}", item.playlist_name)
            } else {
                item.channel.clone()
            },
            channel_id: String::new(),
            views_text: format!("{:.2} MB", (item.size_bytes as f64) / (1024.0 * 1024.0)),
            published_text: "Offline".to_string(),
            duration_text: String::new(),
            thumbnail_url: format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", item.video_id),
            channel_avatar_url: String::new(),
            is_live: false,
        };
        self.current_video = Some(v);
        self.current_details = None;
        if let Some(mpv) = &self.mpv {
            mpv.load_media(&item.file_path, None, is_audio, 0.0);
        }
    }

    pub fn play_stream_index(&mut self, idx: usize, start_sec: f64) {
        let Some(det) = &self.current_details else { return };
        let Some(s) = det.streams.get(idx) else { return };
        self.current_stream_idx = idx;
        self.tried_streams.insert(idx);
        self.audio_only = s.is_audio_only;
        self.eof_handled = false;
        self.watch_error.clear();

        let peer = det.streams.iter().find(|cand| {
            cand.is_audio_only == s.is_audio_only
                && cand.height == s.height
                && cand.itag == s.itag
                && cand.url != s.url
        });

        let fb_v = peer.map(|p| p.url.as_str()).unwrap_or("");
        let v_tok = self.state.stream_proxy.register_with_fallback(
            &s.url,
            fb_v,
            &s.user_agent,
            &s.mime_type,
            s.is_hls,
        );
        let v_url = format!("http://127.0.0.1:{}{v_tok}", self.local_port);

        let a_url = if !s.is_audio_only && s.is_adaptive_pair() {
            let fb_a = peer.map(|p| p.audio_url.as_str()).unwrap_or("");
            let amime = if s.audio_mime_type.is_empty() { "audio/mp4" } else { s.audio_mime_type.as_str() };
            let a_tok = self.state.stream_proxy.register_with_fallback(
                &s.audio_url,
                fb_a,
                &s.user_agent,
                amime,
                false,
            );
            Some(format!("http://127.0.0.1:{}{a_tok}", self.local_port))
        } else {
            None
        };

        if let Some(mpv) = &self.mpv {
            mpv.clear_error();
            mpv.load_media(&v_url, a_url.as_deref(), s.is_audio_only, start_sec);
            mpv.set_panscan(self.video_fill_mode);
            mpv.set_speed(self.playback_speed);
        }
        if !s.is_audio_only {
            if let Some(gl_arc) = &self.mpv_gl {
                if let Ok(mut r) = gl_arc.lock() {
                    r.mark_dirty();
                }
            }
        }
    }

    pub fn switch_audio_only(&mut self, to_audio: bool, start_sec: f64) {
        self.session_audio_only = to_audio;
        self.audio_only = to_audio;
        self.tried_streams.clear();
        self.watch_error.clear();
        if let Some(mpv) = &self.mpv {
            mpv.clear_error();
        }
        let mark_gl = !to_audio;
        let Some(det) = &self.current_details else {
            if let Some(mpv) = &self.mpv {
                mpv.set_prop_str("vid", if to_audio { "no" } else { "auto" });
            }
            if mark_gl {
                if let Some(gl_arc) = &self.mpv_gl {
                    if let Ok(mut r) = gl_arc.lock() {
                        r.mark_dirty();
                    }
                }
            }
            return;
        };
        let qpref = if to_audio {
            "audio"
        } else if self.settings.default_quality.eq_ignore_ascii_case("audio") {
            "720p"
        } else {
            self.settings.default_quality.as_str()
        };
        if let Some(idx) = select_best_stream_index(&det.streams, qpref, to_audio, self.state.stream_proxy.prefers_proxy()) {
            self.play_stream_index(idx, start_sec);
        } else if let Some(mpv) = &self.mpv {
            mpv.set_prop_str("vid", if to_audio { "no" } else { "auto" });
        }
        if mark_gl {
            if let Some(gl_arc) = &self.mpv_gl {
                if let Ok(mut r) = gl_arc.lock() {
                    r.mark_dirty();
                }
            }
        }
    }

    pub fn play_next_in_queue_or_related(&mut self) {
        if !self.queue.is_empty() {
            let next = self.queue.remove(0);
            self.open_video(next, self.session_audio_only, 0.0);
        } else if let Some(rel) = self.watch_related.first().cloned() {
            self.open_video(rel, self.session_audio_only, 0.0);
        }
    }

    pub fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        self.fullscreen = !self.fullscreen;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
    }

    pub fn start_pairing_receive(&mut self) {
        let db_c = self.state.db.clone();
        let repo_c = self.state.repo.clone();
        let tx = self.msg_tx.clone();
        let pairing = self.state.pairing.clone();
        self.rt.spawn(async move {
            let _ = pairing
                .start_receive(
                    crate::pairing::DEFAULT_HTTP_PORT,
                    crate::pairing::DEFAULT_UDP_PORT,
                    move |cookie| {
                        let _ = db_c.set_auth_cookie(&cookie);
                        let norm = db_c.get_auth_cookie();
                        repo_c.set_auth_cookie(&norm);
                        let db_p = db_c.clone();
                        let repo_p = repo_c.clone();
                        let tx_p = tx.clone();
                        tokio::spawn(async move {
                            if let Some(prof) = repo_p.fetch_account_profile().await {
                                let _ = db_p.set_account_profile(&prof);
                            }
                            let _ = tx_p.send(UiMsg::AccountUpdated(db_p.get_account_status(), Some("Đã đăng nhập qua mã 6 số!".to_string())));
                        });
                    },
                )
                .await;
        });
    }

    pub fn send_pairing_to_phone(&mut self) {
        let pin = self.pair_send_pin.clone();
        let ip = self.pair_send_ip.clone();
        let cookie = self.state.db.get_auth_cookie();
        let client = self.state.repo.client.clone();
        let tx = self.msg_tx.clone();
        self.pair_send_msg = "Đang tìm & gửi...".to_string();
        self.rt.spawn(async move {
            let res = crate::pairing::send_to_phone(&client, &pin, &cookie, &ip)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(UiMsg::PairSendDone(res));
        });
    }

    pub fn save_cookie_input(&mut self) {
        let raw = self.cookie_input.clone();
        if !crate::auth::has_valid_cookie(&raw) {
            self.cookie_msg = "Cookie thiếu SAPISID hoặc __Secure-3PAPISID".to_string();
            return;
        }
        let _ = self.state.db.set_auth_cookie(&raw);
        let norm = self.state.db.get_auth_cookie();
        self.state.repo.set_auth_cookie(&norm);
        self.cookie_msg = "Đang xác thực...".to_string();
        let db_c = self.state.db.clone();
        let repo_c = self.state.repo.clone();
        let tx = self.msg_tx.clone();
        self.rt.spawn(async move {
            let msg = if let Some(prof) = repo_c.fetch_account_profile().await {
                let _ = db_c.set_account_profile(&prof);
                format!("Đăng nhập thành công: {}", prof.name)
            } else if repo_c.verify_account_cookie(&norm).await {
                "Đăng nhập & xác thực thành công!".to_string()
            } else {
                "Đã lưu cookie.".to_string()
            };
            let _ = tx.send(UiMsg::AccountUpdated(db_c.get_account_status(), Some(msg)));
        });
    }

    fn refresh_account_profile_if_needed(&self) {
        if !self.account.has_cookie || !self.account.name.is_empty() {
            return;
        }
        let db_c = self.state.db.clone();
        let repo_c = self.state.repo.clone();
        let tx = self.msg_tx.clone();
        self.rt.spawn(async move {
            if let Some(prof) = repo_c.fetch_account_profile().await {
                let _ = db_c.set_account_profile(&prof);
                let _ = tx.send(UiMsg::AccountUpdated(db_c.get_account_status(), None));
            }
        });
    }

    fn drain_async_messages(&mut self, ctx: &egui::Context) {
        self.thumbs.poll_uploads(ctx);

        while let Ok(ev) = self.tray_rx.try_recv() {
            match ev {
                TrayEvent::ShowWindow => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayEvent::ToggleMute => {
                    if let Some(mpv) = &self.mpv {
                        let m = mpv.telemetry().muted;
                        mpv.set_mute(!m);
                    }
                }
                TrayEvent::QuitApp => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }

        while let Ok(msg) = self.msg_rx.try_recv() {
            match msg {
                UiMsg::FeedLoaded { seq, append, res } => {
                    if seq != self.feed_seq {
                        continue;
                    }
                    self.feed_loading = false;
                    match res {
                        Ok(page) => {
                            self.feed_source = page.source_used;
                            if append {
                                let existing: HashSet<String> = self.feed_items.iter().map(|v| v.id.clone()).collect();
                                for v in page.items {
                                    if !existing.contains(&v.id) {
                                        self.feed_items.push(v);
                                    }
                                }
                                self.feed_continuation = page.continuation;
                            } else {
                                self.feed_items = page.items;
                                self.feed_continuation = page.continuation;
                                self.feed_scroll_reset = true;
                            }
                        }
                        Err(e) => {
                            if !append {
                                self.feed_error = Some(e);
                            }
                            // Preserve existing feed_continuation on transient append error so user can retry.
                        }
                    }
                }
                UiMsg::PlaylistLoaded { seq, res } => {
                    if seq != self.feed_seq {
                        continue;
                    }
                    self.feed_loading = false;
                    match res {
                        Ok(pl) => {
                            self.feed_items = pl.items.clone();
                            self.feed_source = pl.source_used.clone();
                            self.feed_continuation.clear();
                            self.feed_scroll_reset = true;
                            self.active_playlist = Some(pl);
                        }
                        Err(e) => self.feed_error = Some(e),
                    }
                }
                UiMsg::Suggestions(seq, list) => {
                    if seq == self.suggest_seq {
                        self.suggestions = list;
                    }
                }
                UiMsg::VideoResolved {
                    seq,
                    start_sec,
                    audio_only,
                    res,
                } => {
                    if seq != self.watch_seq {
                        continue;
                    }
                    self.watch_loading = false;
                    match res {
                        Ok(det) => {
                            if self.watch_description.is_empty() {
                                self.watch_description = det.description.clone();
                            }
                            if !det.related_videos.is_empty() {
                                let cur_id = det.video.id.clone();
                                let mut seen: HashSet<String> = self.watch_related.iter().map(|x| x.id.clone()).collect();
                                seen.insert(cur_id);
                                for rv in &det.related_videos {
                                    if seen.insert(rv.id.clone()) {
                                        self.watch_related.push(rv.clone());
                                    }
                                }
                            }
                            let qpref = if audio_only {
                                "audio"
                            } else if self.settings.default_quality.eq_ignore_ascii_case("audio") {
                                "720p"
                            } else {
                                self.settings.default_quality.as_str()
                            };
                            let idx = select_best_stream_index(
                                &det.streams,
                                qpref,
                                audio_only,
                                self.state.stream_proxy.prefers_proxy(),
                            )
                            .unwrap_or(0);
                            if let Some(cv) = self.current_video.as_mut() {
                                if !det.video.title.is_empty() && (cv.title.is_empty() || cv.title == cv.id) {
                                    cv.title = det.video.title.clone();
                                }
                                if !det.video.channel.is_empty() && cv.channel.is_empty() {
                                    cv.channel = det.video.channel.clone();
                                }
                                if !det.video.channel_id.is_empty() && cv.channel_id.is_empty() {
                                    cv.channel_id = det.video.channel_id.clone();
                                }
                                if !det.video.views_text.is_empty() && cv.views_text.is_empty() {
                                    cv.views_text = det.video.views_text.clone();
                                }
                                if !det.video.published_text.is_empty() && cv.published_text.is_empty() {
                                    cv.published_text = det.video.published_text.clone();
                                }
                                if !det.video.channel_avatar_url.is_empty() {
                                    cv.channel_avatar_url = det.video.channel_avatar_url.clone();
                                }
                            }
                            self.current_details = Some(det);
                            self.play_stream_index(idx, start_sec);
                            if self.watch_related.len() < 8 {
                                self.load_more_related();
                            }
                        }
                        Err(e) => self.watch_error = e,
                    }
                }
                UiMsg::NextDetails {
                    vid,
                    desc,
                    subs,
                    related,
                } => {
                    if self.current_video.as_ref().map(|v| v.id.as_str()) == Some(vid.as_str()) {
                        if !desc.is_empty() {
                            self.watch_description = desc;
                        }
                        if !subs.is_empty() {
                            self.watch_subs_text = subs;
                        }
                        if !related.is_empty() {
                            let mut seen: HashSet<String> = self.watch_related.iter().map(|x| x.id.clone()).collect();
                            seen.insert(vid.clone());
                            for rv in related {
                                if seen.insert(rv.id.clone()) {
                                    self.watch_related.push(rv);
                                }
                            }
                        }
                        if self.watch_related.len() < 6 {
                            self.load_more_related();
                        }
                    }
                }
                UiMsg::RelatedMoreLoaded {
                    seq,
                    items,
                    next_page,
                    has_more,
                } => {
                    if seq != self.watch_seq {
                        continue;
                    }
                    self.watch_related_loading = false;
                    let cur_id = self.current_video.as_ref().map(|v| v.id.clone()).unwrap_or_default();
                    let mut seen: HashSet<String> = self.watch_related.iter().map(|x| x.id.clone()).collect();
                    seen.insert(cur_id);
                    let mut added = 0usize;
                    for rv in items {
                        if seen.insert(rv.id.clone()) {
                            self.watch_related.push(rv);
                            added += 1;
                        }
                    }
                    self.watch_related_page = next_page;
                    self.watch_related_has_more = has_more && (added > 0 || next_page < 4);
                }
                UiMsg::AccountUpdated(acc, note) => {
                    self.account = acc;
                    if let Some(m) = note {
                        self.cookie_msg = m.clone();
                        self.toast(&m);
                    }
                }
                UiMsg::PairSendDone(res) => match res {
                    Ok(m) => self.pair_send_msg = m,
                    Err(e) => self.pair_send_msg = e,
                },
            }
        }

        // Poll pairing status cleanly when account modal is open
        if self.show_account_modal && self.last_pair_poll.elapsed() > Duration::from_millis(1200) {
            self.last_pair_poll = Instant::now();
            let acc = self.state.db.get_account_status();
            if acc.signed_in != self.account.signed_in || acc.name != self.account.name {
                self.account = acc;
            }
        }

        // Auto-fallback to untried streams on libmpv error & check autoplay EOF
        let mut fallback_pick: Option<(usize, f64)> = None;
        if let Some(mpv) = &self.mpv {
            let tel = mpv.telemetry();
            if !self.watch_loading && !tel.error_msg.is_empty() && self.current_details.is_some() {
                if let Some(det) = &self.current_details {
                    if let Some(fb_idx) = select_fallback_stream_index(
                        &det.streams,
                        &self.tried_streams,
                        self.audio_only,
                    ) {
                        mpv.clear_error();
                        fallback_pick = Some((fb_idx, tel.position_sec));
                    }
                }
            } else if tel.has_media && tel.eof_reached && !self.eof_handled && self.settings.autoplay_next {
                self.eof_handled = true;
                self.play_next_in_queue_or_related();
            }
        }
        if let Some((fb_idx, pos)) = fallback_pick {
            self.play_stream_index(fb_idx, pos);
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let typing = ctx.wants_keyboard_input();

        // Alt+ArrowLeft or mouse Back button (Extra1) always navigates back
        let mouse_back = ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Extra1));
        let alt_back = ctx.input(|i| i.modifiers.alt && i.key_pressed(egui::Key::ArrowLeft));
        if (mouse_back || alt_back) && self.can_go_back() {
            self.go_back(ctx);
            return;
        }

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.show_download_modal {
                self.show_download_modal = false;
            } else if self.show_account_modal {
                self.show_account_modal = false;
            } else if self.show_settings_modal {
                self.show_settings_modal = false;
            } else if self.fullscreen {
                self.toggle_fullscreen(ctx);
            } else if self.show_suggestions {
                if self.suggest_selected.is_some() {
                    self.search_input = self.search_typed_backup.clone();
                    self.last_suggest_query = self.search_input.trim().to_string();
                }
                self.suggest_selected = None;
                self.show_suggestions = false;
            } else if self.can_go_back() {
                self.go_back(ctx);
            }
            return;
        }
        if typing {
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Slash)) {
            self.focus_search_next = true;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Space) || i.key_pressed(egui::Key::K)) {
            if let Some(mpv) = &self.mpv {
                mpv.toggle_pause();
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::J)) {
            if let Some(mpv) = &self.mpv {
                mpv.seek_rel(-10.0);
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::L)) {
            if let Some(mpv) = &self.mpv {
                mpv.seek_rel(10.0);
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
            if let Some(mpv) = &self.mpv {
                mpv.seek_rel(-5.0);
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
            if let Some(mpv) = &self.mpv {
                mpv.seek_rel(5.0);
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::M)) {
            if let Some(mpv) = &self.mpv {
                let m = mpv.telemetry().muted;
                mpv.set_mute(!m);
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F)) {
            if self.active_tab == ActiveTab::Watch {
                self.toggle_fullscreen(ctx);
            }
        }
    }
}

impl eframe::App for EbutDesktopApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.smooth_scroll.process_input(ctx);
        self.drain_async_messages(ctx);

        // Close-to-Tray (instant <5ms hide, 0 Edge, libmpv keeps playing!)
        if ctx.input(|i| i.viewport().close_requested()) {
            let force_quit = self.quitting || crate::tray::is_force_quit_requested();
            if self.settings.close_to_tray && !force_quit {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            }
        }

        self.handle_shortcuts(ctx);

        // Repaint smoothly while media is playing or downloads are active (zero Vec clone on hot path!)
        let dl_active = self.state.downloads.active_count();
        let playing = self.mpv.as_ref().map(|m| m.telemetry().has_media && !m.telemetry().paused).unwrap_or(false);
        if playing || dl_active > 0 || self.feed_loading || self.watch_loading || self.watch_related_loading {
            ctx.request_repaint_after(Duration::from_millis(200));
        }

        let en = self.settings.language == "en";

        // Topbar (single bottom hairline — zero double seams)
        if !self.fullscreen {
            let top_resp = egui::TopBottomPanel::top("ebut_topbar")
                .exact_height(56.0)
                .frame(
                    egui::Frame::none()
                        .fill(self.palette.bg)
                        .inner_margin(egui::Margin::symmetric(14.0, 0.0)),
                )
                .show(ctx, |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;

                        // Hamburger toggle button
                        let (hb_rect, hb_resp) = ui.allocate_exact_size(Vec2::new(36.0, 36.0), Sense::click());
                        if hb_resp.hovered() {
                            ui.painter().circle_filled(hb_rect.center(), 18.0, self.palette.hover);
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let hc = hb_rect.center();
                        let h_stroke = Stroke::new(1.7_f32, self.palette.text);
                        for dy in [-5.0_f32, 0.0_f32, 5.0_f32] {
                            ui.painter().line_segment(
                                [egui::pos2(hc.x - 8.0, hc.y + dy), egui::pos2(hc.x + 8.0, hc.y + dy)],
                                h_stroke,
                            );
                        }
                        if hb_resp.on_hover_text("Menu").clicked() {
                            self.sidebar_collapsed = !self.sidebar_collapsed;
                        }

                        // Always-visible crisp circular vector Back button (←)
                        let back_enabled = self.can_go_back();
                        let (bk_rect, bk_resp) = ui.allocate_exact_size(Vec2::new(34.0, 34.0), Sense::click());
                        if back_enabled && bk_resp.hovered() {
                            ui.painter().circle_filled(bk_rect.center(), 17.0, self.palette.hover);
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let bkc = bk_rect.center();
                        let bk_col = if back_enabled {
                            self.palette.text
                        } else {
                            self.palette.muted.gamma_multiply(0.45)
                        };
                        let bk_stroke = Stroke::new(1.8_f32, bk_col);
                        ui.painter().line_segment(
                            [egui::pos2(bkc.x - 6.0, bkc.y), egui::pos2(bkc.x + 6.5, bkc.y)],
                            bk_stroke,
                        );
                        ui.painter().line_segment(
                            [egui::pos2(bkc.x - 6.0, bkc.y), egui::pos2(bkc.x - 1.0, bkc.y - 5.0)],
                            bk_stroke,
                        );
                        ui.painter().line_segment(
                            [egui::pos2(bkc.x - 6.0, bkc.y), egui::pos2(bkc.x - 1.0, bkc.y + 5.0)],
                            bk_stroke,
                        );
                        if bk_resp
                            .on_hover_text(tr(en, "Quay lại (Alt+←)", "Back (Alt+←)"))
                            .clicked()
                            && back_enabled
                        {
                            self.go_back(ctx);
                        }

                        // Brand logo mark + wordmark
                        let (brand_rect, brand_resp) = ui.allocate_exact_size(Vec2::new(122.0, 34.0), Sense::click());
                        if brand_resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let badge_rect = egui::Rect::from_center_size(
                            egui::pos2(brand_rect.left() + 14.0, brand_rect.center().y),
                            Vec2::new(26.0, 18.0),
                        );
                        ui.painter().rect_filled(badge_rect, Rounding::same(5.0), self.palette.accent);
                        let bc = badge_rect.center();
                        ui.painter().add(egui::Shape::convex_polygon(
                            vec![
                                egui::pos2(bc.x - 3.5, bc.y - 4.5),
                                egui::pos2(bc.x + 5.0, bc.y),
                                egui::pos2(bc.x - 3.5, bc.y + 4.5),
                            ],
                            Color32::WHITE,
                            Stroke::NONE,
                        ));
                        ui.painter().text(
                            egui::pos2(badge_rect.right() + 7.0, brand_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            "EbutYou",
                            egui::FontId::proportional(16.5),
                            self.palette.text,
                        );
                        if brand_resp.clicked() {
                            self.is_search = false;
                            self.active_playlist = None;
                            self.active_chip.clear();
                            self.active_tab = ActiveTab::Home;
                            self.load_feed(false);
                        }

                        ui.add_space(10.0);
                        let search_pill_w = (ui.available_width() - 330.0).clamp(200.0, 540.0);
                        let mut trigger_search = false;
                        // Track IME composition state so ArrowDown/ArrowUp don't break Vietnamese/CJK input
                        ctx.input(|i| {
                            for ev in &i.events {
                                if let egui::Event::Ime(ime) = ev {
                                    match ime {
                                        egui::ImeEvent::Preedit(s) => self.ime_composing = !s.is_empty(),
                                        egui::ImeEvent::Commit(_) | egui::ImeEvent::Disabled => {
                                            self.ime_composing = false;
                                        }
                                        egui::ImeEvent::Enabled => {}
                                    }
                                }
                            }
                        });
                        let pill_resp = egui::Frame::none()
                            .fill(self.palette.surface)
                            .stroke(Stroke::new(1.0_f32, self.palette.border))
                            .rounding(Rounding::same(18.0))
                            .inner_margin(egui::Margin { left: 14.0, right: 6.0, top: 0.0, bottom: 0.0 })
                            .show(ui, |ui| {
                                ui.set_height(36.0);
                                ui.set_width(search_pill_w);
                                ui.horizontal_centered(|ui| {
                                    let edit_w = (search_pill_w - 50.0).max(100.0);
                                    let s_resp = ui.add_sized(
                                        Vec2::new(edit_w, 30.0),
                                        egui::TextEdit::singleline(&mut self.search_input)
                                            .frame(false)
                                            .hint_text(tr(en, "Tìm video, nhạc, kênh...", "Search videos, music, channels...")),
                                    );
                                    if self.focus_search_next {
                                        s_resp.request_focus();
                                        self.focus_search_next = false;
                                    }
                                    // Keyboard navigation inside suggestions dropdown (IME-safe)
                                    if s_resp.has_focus()
                                        && !self.ime_composing
                                        && self.show_suggestions
                                        && !self.suggestions.is_empty()
                                    {
                                        let len = self.suggestions.len();
                                        let down = ui.input(|i| i.key_pressed(egui::Key::ArrowDown));
                                        let up = ui.input(|i| i.key_pressed(egui::Key::ArrowUp));
                                        if down {
                                            if self.suggest_selected.is_none() {
                                                self.search_typed_backup = self.search_input.clone();
                                                self.suggest_selected = Some(0);
                                            } else if let Some(cur) = self.suggest_selected {
                                                self.suggest_selected = if cur + 1 < len { Some(cur + 1) } else { None };
                                            }
                                            if let Some(idx) = self.suggest_selected {
                                                self.search_input = self.suggestions[idx].clone();
                                            } else {
                                                self.search_input = self.search_typed_backup.clone();
                                            }
                                            self.last_suggest_query = self.search_input.trim().to_string();
                                        } else if up {
                                            if self.suggest_selected.is_none() {
                                                self.search_typed_backup = self.search_input.clone();
                                                self.suggest_selected = Some(len - 1);
                                            } else if let Some(cur) = self.suggest_selected {
                                                self.suggest_selected = if cur > 0 { Some(cur - 1) } else { None };
                                            }
                                            if let Some(idx) = self.suggest_selected {
                                                self.search_input = self.suggestions[idx].clone();
                                            } else {
                                                self.search_input = self.search_typed_backup.clone();
                                            }
                                            self.last_suggest_query = self.search_input.trim().to_string();
                                        }
                                    }
                                    if s_resp.changed() {
                                        let q = self.search_input.trim().to_string();
                                        if q != self.last_suggest_query {
                                            self.last_suggest_query = q.clone();
                                            self.suggest_selected = None;
                                            self.search_typed_backup = self.search_input.clone();
                                            if q.is_empty() {
                                                self.suggestions.clear();
                                                self.show_suggestions = false;
                                            } else {
                                                self.suggest_seq += 1;
                                                let sq = self.suggest_seq;
                                                let repo = self.state.repo.clone();
                                                let tx = self.msg_tx.clone();
                                                let ctx_c = self.egui_ctx.clone();
                                                self.rt.spawn(async move {
                                                    let list = repo.fetch_suggestions(&q).await;
                                                    let _ = tx.send(UiMsg::Suggestions(sq, list));
                                                    ctx_c.request_repaint();
                                                });
                                                self.show_suggestions = true;
                                            }
                                        }
                                    }
                                    if s_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                        if let Some(idx) = self.suggest_selected {
                                            if let Some(sel) = self.suggestions.get(idx).cloned() {
                                                self.search_input = sel;
                                            }
                                        }
                                        trigger_search = true;
                                    }
                                    let (sr_rect, sr_resp) = ui.allocate_exact_size(Vec2::new(30.0, 28.0), Sense::click());
                                    if sr_resp.hovered() {
                                        ui.painter().circle_filled(sr_rect.center(), 13.0, self.palette.hover);
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    let sc = sr_rect.center();
                                    ui.painter().circle_stroke(egui::pos2(sc.x - 1.5, sc.y - 1.5), 5.5, Stroke::new(1.6_f32, self.palette.muted));
                                    ui.painter().line_segment(
                                        [egui::pos2(sc.x + 2.5, sc.y + 2.5), egui::pos2(sc.x + 6.5, sc.y + 6.5)],
                                        Stroke::new(1.7_f32, self.palette.muted),
                                    );
                                    if sr_resp.clicked() {
                                        trigger_search = true;
                                    }
                                });
                            });
                        self.search_pill_rect = pill_resp.response.rect;
                        if trigger_search {
                            self.submit_search();
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if icons::icon_button(
                                ui,
                                icons::UiIcon::Settings,
                                self.palette,
                                32.0,
                                self.show_settings_modal,
                                tr(en, "Cài đặt", "Settings"),
                            ) {
                                self.show_settings_modal = true;
                            }
                            let acc_lbl = if self.account.signed_in {
                                if !self.account.name.is_empty() {
                                    feed_view::truncate_chars(&self.account.name, 14)
                                } else {
                                    "Account".to_string()
                                }
                            } else {
                                tr(en, "Cá nhân", "Profile").to_string()
                            };
                            if icons::pill_button(
                                ui,
                                Some(icons::UiIcon::User),
                                &acc_lbl,
                                self.palette,
                                self.account.signed_in,
                                false,
                                Some(tr(en, "Tài khoản & ghép nối ĐT", "Account & phone pairing")),
                            ) {
                                self.show_account_modal = true;
                            }
                            if icons::pill_button(
                                ui,
                                None,
                                if en { "EN" } else { "VI" },
                                self.palette,
                                false,
                                false,
                                Some(tr(en, "Đổi ngôn ngữ Việt / Anh", "Toggle Vietnamese / English")),
                            ) {
                                let next = if en { "vi" } else { "en" };
                                self.set_language(next);
                            }
                            if icons::icon_button(
                                ui,
                                if self.palette.dark { icons::UiIcon::Sun } else { icons::UiIcon::Moon },
                                self.palette,
                                32.0,
                                false,
                                if self.palette.dark {
                                    tr(en, "Chuyển sang giao diện Sáng", "Switch to Light theme")
                                } else {
                                    tr(en, "Chuyển sang giao diện Tối", "Switch to Dark theme")
                                },
                            ) {
                                self.settings.dark_theme = !self.settings.dark_theme;
                                let _ = self.state.db.save_settings(&self.settings);
                                self.apply_theme(ctx);
                            }
                            if icons::icon_button(
                                ui,
                                icons::UiIcon::MinimizeTray,
                                self.palette,
                                32.0,
                                false,
                                tr(en, "Ẩn xuống khay hệ thống", "Hide to system tray"),
                            ) {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                            }
                            let dl_tip = if dl_active > 0 {
                                format!("{} ({dl_active})", tr(en, "Đang tải", "Downloading"))
                            } else {
                                tr(en, "Tải xuống", "Downloads").to_string()
                            };
                            if icons::icon_badge_button(
                                ui,
                                icons::UiIcon::Download,
                                self.palette,
                                32.0,
                                self.show_downloads_drawer,
                                dl_active,
                                &dl_tip,
                            ) {
                                self.show_downloads_drawer = !self.show_downloads_drawer;
                            }
                            if icons::icon_button(
                                ui,
                                icons::UiIcon::BatchSelect,
                                self.palette,
                                32.0,
                                self.multi_select_mode,
                                tr(en, "Chọn tải nhiều video", "Batch select downloads"),
                            ) {
                                self.multi_select_mode = !self.multi_select_mode;
                            }
                        });
                    });
                });
            let tr = top_resp.response.rect;
            ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("top_hairline")))
                .line_segment(
                    [egui::pos2(tr.left(), tr.bottom()), egui::pos2(tr.right(), tr.bottom())],
                    Stroke::new(1.0_f32, self.palette.border),
                );
        }

        // Suggestions popup anchored directly below search pill with keyboard highlight & outside-click close
        if self.show_suggestions && !self.suggestions.is_empty() && !self.fullscreen {
            let mut chosen: Option<String> = None;
            let anchor = if self.search_pill_rect.is_positive() {
                egui::pos2(self.search_pill_rect.left(), self.search_pill_rect.bottom() + 4.0)
            } else {
                egui::pos2(if self.sidebar_collapsed { 196.0 } else { 248.0 }, 56.0)
            };
            let drop_w = if self.search_pill_rect.is_positive() {
                self.search_pill_rect.width().max(260.0)
            } else {
                340.0
            };
            let area_resp = egui::Area::new(egui::Id::new("search_suggest_area"))
                .fixed_pos(anchor)
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style())
                        .fill(self.palette.surface)
                        .stroke(Stroke::new(1.0_f32, self.palette.border))
                        .rounding(Rounding::same(12.0))
                        .inner_margin(egui::Margin::symmetric(0.0, 6.0))
                        .show(ui, |ui| {
                            ui.set_width(drop_w);
                            ui.spacing_mut().item_spacing.y = 0.0;
                            for (idx, s) in self.suggestions.iter().enumerate() {
                                let is_sel = self.suggest_selected == Some(idx);
                                let (row_rect, row_resp) = ui.allocate_exact_size(Vec2::new(drop_w, 34.0), Sense::click());
                                if row_resp.hovered() {
                                    self.suggest_selected = Some(idx);
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                let active = is_sel || row_resp.hovered();
                                if active {
                                    ui.painter().rect_filled(row_rect, Rounding::same(0.0), self.palette.hover);
                                    let bar = egui::Rect::from_min_size(
                                        egui::pos2(row_rect.left(), row_rect.top() + 5.0),
                                        Vec2::new(3.0, row_rect.height() - 10.0),
                                    );
                                    ui.painter().rect_filled(bar, Rounding::same(1.5), self.palette.accent);
                                }
                                // Tiny search magnifier icon
                                let ic = egui::pos2(row_rect.left() + 18.0, row_rect.center().y);
                                let ic_col = if active { self.palette.text } else { self.palette.muted };
                                ui.painter().circle_stroke(egui::pos2(ic.x - 1.0, ic.y - 1.0), 4.2, Stroke::new(1.3_f32, ic_col));
                                ui.painter().line_segment(
                                    [egui::pos2(ic.x + 2.0, ic.y + 2.0), egui::pos2(ic.x + 5.0, ic.y + 5.0)],
                                    Stroke::new(1.4_f32, ic_col),
                                );
                                ui.painter().text(
                                    egui::pos2(row_rect.left() + 34.0, row_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    feed_view::truncate_chars(s, 64),
                                    egui::FontId::proportional(13.0),
                                    if active { self.palette.text } else { self.palette.text.gamma_multiply(0.92) },
                                );
                                if row_resp.clicked() {
                                    chosen = Some(s.clone());
                                }
                            }
                        });
                });
            if let Some(q) = chosen {
                self.search_input = q;
                self.submit_search();
            } else if ctx.input(|i| i.pointer.any_pressed()) {
                if let Some(pos) = ctx.input(|i| i.pointer.press_origin()) {
                    let drop_rect = area_resp.response.rect;
                    if !drop_rect.contains(pos) && !self.search_pill_rect.contains(pos) {
                        self.show_suggestions = false;
                        self.suggest_selected = None;
                    }
                }
            }
        }

        // Left Sidebar (single right hairline, custom vector icons, left-aligned rows, active accent pill)
        if !self.fullscreen {
            let side_w = if self.sidebar_collapsed { 68.0 } else { 232.0 };
            let side_resp = egui::SidePanel::left("ebut_sidebar")
                .exact_width(side_w)
                .resizable(false)
                .frame(
                    egui::Frame::none()
                        .fill(self.palette.bg)
                        .inner_margin(egui::Margin::symmetric(10.0, 12.0)),
                )
                .show(ctx, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    let collapsed = self.sidebar_collapsed;

                    if !collapsed {
                        ui.label(
                            RichText::new(tr(en, "KHÁM PHÁ", "DISCOVER"))
                                .size(10.5)
                                .strong()
                                .color(self.palette.muted),
                        );
                        ui.add_space(2.0);
                    }

                    if render_nav_row(ui, NavIcon::Home, tr(en, "Trang chủ", "Home"), self.active_tab == ActiveTab::Home && !self.is_search, self.palette, collapsed) {
                        self.is_search = false;
                        self.active_playlist = None;
                        self.active_tab = ActiveTab::Home;
                        self.load_feed(false);
                    }
                    if render_nav_row(ui, NavIcon::Explore, tr(en, "Khám phá", "Explore"), self.active_tab == ActiveTab::Explore, self.palette, collapsed) {
                        self.is_search = false;
                        self.active_playlist = None;
                        self.active_tab = ActiveTab::Explore;
                        self.load_feed(false);
                    }

                    ui.add_space(8.0);
                    paint_hairline(ui, self.palette.border);
                    ui.add_space(8.0);

                    if !collapsed {
                        ui.label(
                            RichText::new(tr(en, "THƯ VIỆN", "LIBRARY"))
                                .size(10.5)
                                .strong()
                                .color(self.palette.muted),
                        );
                        ui.add_space(2.0);
                    }

                    if render_nav_row(ui, NavIcon::Saved, tr(en, "Đã lưu", "Saved"), self.active_tab == ActiveTab::Saved, self.palette, collapsed) {
                        self.active_tab = ActiveTab::Saved;
                        self.refresh_library();
                    }
                    if render_nav_row(ui, NavIcon::Offline, tr(en, "Đã tải về", "Offline"), self.active_tab == ActiveTab::Offline, self.palette, collapsed) {
                        self.active_tab = ActiveTab::Offline;
                        self.refresh_offline();
                    }
                    if render_nav_row(ui, NavIcon::Profile, tr(en, "Cá nhân", "Profile"), self.active_tab == ActiveTab::Profile, self.palette, collapsed) {
                        self.active_tab = ActiveTab::Profile;
                        self.refresh_library();
                        self.refresh_account_profile_if_needed();
                    }

                    ui.add_space(8.0);
                    paint_hairline(ui, self.palette.border);
                    ui.add_space(8.0);

                    if !collapsed {
                        ui.label(
                            RichText::new(tr(en, "HỆ THỐNG", "SYSTEM"))
                                .size(10.5)
                                .strong()
                                .color(self.palette.muted),
                        );
                        ui.add_space(2.0);
                    }

                    if render_nav_row(ui, NavIcon::Pair, tr(en, "Ghép nối ĐT", "Pair Phone"), false, self.palette, collapsed) {
                        self.show_account_modal = true;
                    }
                    if render_nav_row(ui, NavIcon::Settings, tr(en, "Cài đặt", "Settings"), false, self.palette, collapsed) {
                        self.show_settings_modal = true;
                    }
                    if render_nav_row(ui, NavIcon::Quit, tr(en, "Thoát ứng dụng", "Quit App"), false, self.palette, collapsed) {
                        self.quitting = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            let sr = side_resp.response.rect;
            ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("side_hairline")))
                .line_segment(
                    [egui::pos2(sr.right(), sr.top()), egui::pos2(sr.right(), sr.bottom())],
                    Stroke::new(1.0_f32, self.palette.border),
                );
        }

        // Bottom Mini-Player when away from Watch view (single top hairline, cover thumbnail)
        if !self.fullscreen && self.active_tab != ActiveTab::Watch && self.current_video.is_some() {
            if let Some(cv) = self.current_video.clone() {
                let tel = self.mpv.as_ref().map(|m| m.telemetry()).unwrap_or_default();
                let mini_resp = egui::TopBottomPanel::bottom("ebut_mini_bar")
                    .exact_height(60.0)
                    .frame(
                        egui::Frame::none()
                            .fill(self.palette.surface)
                            .inner_margin(egui::Margin::symmetric(16.0, 8.0)),
                    )
                    .show(ctx, |ui| {
                        ui.horizontal_centered(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::new(72.0, 40.5), Sense::click());
                            ui.painter().rect_filled(r, Rounding::same(6.0), self.palette.thumb_bg);
                            if let Some((tid, tsz)) = self.thumbs.get_or_fetch_sized(ctx, &format!("v_{}", cv.id), &cv.thumbnail_url, &cv.id) {
                                thumb_cache::paint_cover_image(ui, r, tid, tsz, Rounding::same(6.0));
                            }
                            ui.add_space(6.0);
                            if ui
                                .add(egui::Label::new(RichText::new(feed_view::truncate_chars(&cv.title, 56)).strong()).sense(Sense::click()))
                                .clicked()
                            {
                                self.active_tab = ActiveTab::Watch;
                            }
                            ui.label(
                                RichText::new(format!("{} / {}", watch_view::fmt_time(tel.position_sec), watch_view::fmt_time(tel.duration_sec)))
                                    .size(11.5)
                                    .monospace()
                                    .color(self.palette.muted),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                if icons::icon_button(
                                    ui,
                                    icons::UiIcon::Close,
                                    self.palette,
                                    30.0,
                                    false,
                                    tr(en, "Đóng trình phát", "Close player"),
                                ) {
                                    if let Some(mpv) = &self.mpv {
                                        mpv.stop();
                                    }
                                    self.current_video = None;
                                }
                                if icons::icon_button(
                                    ui,
                                    icons::UiIcon::Expand,
                                    self.palette,
                                    30.0,
                                    false,
                                    tr(en, "Mở rộng trình phát", "Expand player"),
                                ) {
                                    self.active_tab = ActiveTab::Watch;
                                }
                                if icons::icon_button(
                                    ui,
                                    icons::UiIcon::NextTrack,
                                    self.palette,
                                    30.0,
                                    false,
                                    tr(en, "Video tiếp theo", "Next video"),
                                ) {
                                    self.play_next_in_queue_or_related();
                                }
                                if icons::icon_button(
                                    ui,
                                    if tel.paused { icons::UiIcon::Play } else { icons::UiIcon::Pause },
                                    self.palette,
                                    32.0,
                                    false,
                                    if tel.paused { tr(en, "Phát", "Play") } else { tr(en, "Tạm dừng", "Pause") },
                                ) {
                                    if let Some(mpv) = &self.mpv {
                                        mpv.toggle_pause();
                                    }
                                }
                            });
                        });
                    });
                let mr = mini_resp.response.rect;
                ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("mini_hairline")))
                    .line_segment(
                        [egui::pos2(mr.left(), mr.top()), egui::pos2(mr.right(), mr.top())],
                        Stroke::new(1.0_f32, self.palette.border),
                    );
            }
        }

        // Main content area
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(self.palette.bg)
                    .inner_margin(if self.fullscreen {
                        egui::Margin::same(0.0)
                    } else {
                        egui::Margin::symmetric(20.0, 16.0)
                    }),
            )
            .show(ctx, |ui| match self.active_tab {
                ActiveTab::Home | ActiveTab::Explore => feed_view::render_grid_view(self, ui),
                ActiveTab::Saved => library_views::render_saved_view(self, ui),
                ActiveTab::Offline => library_views::render_offline_view(self, ui),
                ActiveTab::Profile => library_views::render_profile_view(self, ui),
                ActiveTab::Watch => watch_view::render_watch_view(self, ui, frame),
            });

        // Modals & Drawers
        modals::render_modals(self, ctx);

        // Toast notification
        if let Some((msg, until)) = self.toast_msg.clone() {
            if Instant::now() < until {
                egui::Area::new(egui::Id::new("toast_area"))
                    .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, -70.0))
                    .order(egui::Order::Tooltip)
                    .show(ctx, |ui| {
                        egui::Frame::none()
                            .fill(Color32::from_rgba_unmultiplied(24, 30, 39, 240))
                            .stroke(Stroke::new(1.0_f32, self.palette.accent))
                            .rounding(Rounding::same(16.0))
                            .inner_margin(egui::Margin::symmetric(16.0, 8.0))
                            .show(ui, |ui| {
                                ui.label(RichText::new(msg).color(Color32::WHITE).size(13.0));
                            });
                    });
            } else {
                self.toast_msg = None;
            }
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Drop GL renderer strictly BEFORE mpv_handle!
        self.mpv_gl = None;
        self.mpv = None;
        self.state.pairing.stop();
        self.state.shutdown.notify_waiters();
    }
}

fn paint_hairline(ui: &mut egui::Ui, color: Color32) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
    ui.painter().line_segment(
        [egui::pos2(r.left(), r.center().y), egui::pos2(r.right(), r.center().y)],
        Stroke::new(1.0_f32, color),
    );
}

#[derive(Clone, Copy)]
enum NavIcon {
    Home,
    Explore,
    Saved,
    Offline,
    Profile,
    Pair,
    Settings,
    Quit,
}

fn draw_nav_icon(painter: &egui::Painter, c: egui::Pos2, icon: NavIcon, color: Color32) {
    let st = Stroke::new(1.6_f32, color);
    match icon {
        NavIcon::Home => {
            painter.line_segment([egui::pos2(c.x - 7.5, c.y - 0.5), egui::pos2(c.x, c.y - 7.0)], st);
            painter.line_segment([egui::pos2(c.x, c.y - 7.0), egui::pos2(c.x + 7.5, c.y - 0.5)], st);
            painter.rect_stroke(
                egui::Rect::from_min_max(egui::pos2(c.x - 5.5, c.y - 1.0), egui::pos2(c.x + 5.5, c.y + 7.0)),
                Rounding::same(1.5),
                st,
            );
        }
        NavIcon::Explore => {
            painter.circle_stroke(c, 7.0, st);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(c.x + 3.6, c.y - 3.6),
                    egui::pos2(c.x + 1.2, c.y + 1.2),
                    egui::pos2(c.x - 3.6, c.y + 3.6),
                    egui::pos2(c.x - 1.2, c.y - 1.2),
                ],
                color,
                Stroke::NONE,
            ));
        }
        NavIcon::Saved => {
            let pts = vec![
                egui::pos2(c.x - 5.0, c.y - 7.0),
                egui::pos2(c.x + 5.0, c.y - 7.0),
                egui::pos2(c.x + 5.0, c.y + 7.0),
                egui::pos2(c.x, c.y + 3.0),
                egui::pos2(c.x - 5.0, c.y + 7.0),
                egui::pos2(c.x - 5.0, c.y - 7.0),
            ];
            painter.add(egui::Shape::line(pts, st));
        }
        NavIcon::Offline => {
            painter.line_segment([egui::pos2(c.x, c.y - 7.0), egui::pos2(c.x, c.y + 2.5)], st);
            painter.line_segment([egui::pos2(c.x - 4.0, c.y - 1.0), egui::pos2(c.x, c.y + 3.0)], st);
            painter.line_segment([egui::pos2(c.x + 4.0, c.y - 1.0), egui::pos2(c.x, c.y + 3.0)], st);
            painter.line_segment([egui::pos2(c.x - 6.5, c.y + 6.5), egui::pos2(c.x + 6.5, c.y + 6.5)], st);
        }
        NavIcon::Profile => {
            painter.circle_stroke(egui::pos2(c.x, c.y - 3.2), 3.3, st);
            let arc = vec![
                egui::pos2(c.x - 6.2, c.y + 6.8),
                egui::pos2(c.x - 5.0, c.y + 3.2),
                egui::pos2(c.x - 2.0, c.y + 1.8),
                egui::pos2(c.x + 2.0, c.y + 1.8),
                egui::pos2(c.x + 5.0, c.y + 3.2),
                egui::pos2(c.x + 6.2, c.y + 6.8),
            ];
            painter.add(egui::Shape::line(arc, st));
        }
        NavIcon::Pair => {
            painter.rect_stroke(
                egui::Rect::from_center_size(c, Vec2::new(10.0, 14.5)),
                Rounding::same(2.0),
                st,
            );
            painter.circle_filled(egui::pos2(c.x, c.y + 4.6), 1.0, color);
        }
        NavIcon::Settings => {
            painter.circle_stroke(c, 5.2, st);
            painter.circle_stroke(c, 2.2, st);
            for k in 0..8 {
                let a = (k as f32) * std::f32::consts::FRAC_PI_4;
                let p0 = egui::pos2(c.x + a.cos() * 5.2, c.y + a.sin() * 5.2);
                let p1 = egui::pos2(c.x + a.cos() * 7.6, c.y + a.sin() * 7.6);
                painter.line_segment([p0, p1], st);
            }
        }
        NavIcon::Quit => {
            painter.line_segment([egui::pos2(c.x, c.y - 7.0), egui::pos2(c.x, c.y - 0.5)], st);
            let mut pts = Vec::with_capacity(13);
            for i in 0..=12 {
                let a = -0.8 + (i as f32 / 12.0) * (std::f32::consts::TAU - 1.6);
                let ang = a - std::f32::consts::FRAC_PI_2;
                pts.push(egui::pos2(c.x + ang.cos() * 6.0, c.y + 0.5 + ang.sin() * 6.0));
            }
            painter.add(egui::Shape::line(pts, st));
        }
    }
}

fn render_nav_row(
    ui: &mut egui::Ui,
    icon: NavIcon,
    label: &str,
    active: bool,
    pal: Palette,
    collapsed: bool,
) -> bool {
    let w = if collapsed { 46.0 } else { ui.available_width() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 40.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let fill = if active {
        pal.nav_active
    } else if resp.hovered() {
        pal.hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, Rounding::same(10.0), fill);
    if active {
        let bar = egui::Rect::from_center_size(
            egui::pos2(rect.left() + 3.0, rect.center().y),
            Vec2::new(3.0, 20.0),
        );
        ui.painter().rect_filled(bar, Rounding::same(2.0), pal.accent);
    }
    let fg = if active { pal.text } else { pal.muted };
    if collapsed {
        draw_nav_icon(ui.painter(), rect.center(), icon, fg);
        resp.on_hover_text(label).clicked()
    } else {
        let ic_center = egui::pos2(rect.left() + 22.0, rect.center().y);
        draw_nav_icon(ui.painter(), ic_center, icon, fg);
        ui.painter().text(
            egui::pos2(rect.left() + 44.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(13.5),
            if active { pal.text } else { pal.text.gamma_multiply(0.92) },
        );
        resp.clicked()
    }
}

fn apply_egui_visuals(ctx: &egui::Context, pal: Palette) {
    let mut visuals = if pal.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = pal.bg;
    visuals.window_fill = pal.surface;
    visuals.extreme_bg_color = pal.surface;
    visuals.widgets.noninteractive.bg_fill = pal.surface;
    visuals.widgets.noninteractive.rounding = Rounding::same(10.0);
    visuals.widgets.inactive.bg_fill = pal.chip;
    visuals.widgets.inactive.rounding = Rounding::same(10.0);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal.border);
    visuals.widgets.hovered.bg_fill = if pal.dark {
        Color32::from_rgb(45, 55, 70)
    } else {
        Color32::from_rgb(220, 226, 234)
    };
    visuals.widgets.hovered.rounding = Rounding::same(10.0);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, pal.muted.gamma_multiply(0.55));
    visuals.widgets.active.rounding = Rounding::same(10.0);
    visuals.widgets.open.rounding = Rounding::same(10.0);
    visuals.selection.bg_fill = pal.accent;
    visuals.window_rounding = Rounding::same(16.0);
    visuals.menu_rounding = Rounding::same(12.0);
    ctx.set_visuals(visuals);
    ctx.style_mut(|st| {
        st.spacing.button_padding = Vec2::new(12.0, 6.0);
        st.spacing.item_spacing = Vec2::new(8.0, 6.0);
        st.spacing.window_margin = egui::Margin::same(16.0);
        st.spacing.menu_margin = egui::Margin::same(8.0);
    });
}

fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../../assets/ebutyou.ico");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width: w,
        height: h,
    })
}

pub fn open_in_explorer(dir: &std::path::Path) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer.exe").arg(dir).spawn();
    }
    #[cfg(not(target_os = "windows"))]
    let _ = dir;
}

pub fn run_native_app(
    state: AppState,
    rt: tokio::runtime::Handle,
    local_port: u16,
    data_dir: PathBuf,
    open_video_id: Option<String>,
) -> anyhow::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("EbutYou PC")
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([860.0, 560.0]);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "EbutYou PC",
        options,
        Box::new(move |cc| {
            let mut app = EbutDesktopApp::new(cc, state, rt, local_port, data_dir);
            if let Some(vid) = open_video_id {
                app.open_video_by_id(vid);
            }
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| anyhow::anyhow!("eframe error: {e}"))
}

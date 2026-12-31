use crate::auth;
use crate::db::LibraryDb;
use crate::download_mgr::{DownloadManager, DownloadRequestItem};
use crate::models::{select_best_stream_index, AppSettings, PlaybackSnapshot, VideoItem};
use crate::pairing::PairingManager;
use crate::repository::MediaRepository;
use crate::stream_proxy::{download_stream_handler, stream_handler, StreamProxy};
use axum::extract::{Path, Query, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use rust_embed::RustEmbed;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use tokio::sync::Notify;

#[derive(RustEmbed)]
#[folder = "web/"]
struct WebAssets;

#[derive(Clone)]
pub struct AppState {
    pub db: LibraryDb,
    pub repo: MediaRepository,
    pub stream_proxy: StreamProxy,
    pub downloads: DownloadManager,
    pub pairing: PairingManager,
    pub shutdown: Arc<Notify>,
    pub playback: Arc<Mutex<PlaybackSnapshot>>,
    pub video_cache: Arc<Mutex<std::collections::HashMap<String, (std::time::Instant, crate::models::VideoDetails)>>>,
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(api_health))
        .route("/api/diag", get(api_diag))
        .route("/api/feed", get(api_feed))
        .route("/api/search", get(api_search))
        .route("/api/suggest", get(api_suggest))
        .route("/api/video/:id", get(api_video))
        .route("/api/next/:id", get(api_next))
        .route("/api/stream/:token", get(stream_handler))
        .route("/api/thumb/:id", get(api_thumb))
        .route("/api/download/:token", get(download_stream_handler))
        .route("/api/download/mux", post(api_download_mux))
        .route("/api/downloads", get(api_downloads_list))
        .route("/api/downloads/enqueue", post(api_downloads_enqueue))
        .route("/api/downloads/:id/cancel", post(api_downloads_cancel))
        .route("/api/downloads/:id/retry", post(api_downloads_retry))
        .route("/api/downloads/clear", post(api_downloads_clear))
        .route("/api/downloads/open-folder", post(api_downloads_open_folder))
        .route("/api/playlist/:id", get(api_playlist))
        .route("/api/offline", get(api_offline_list))
        .route("/api/offline/:id/media", get(api_offline_media))
        .route("/api/offline/:id", axum::routing::delete(api_offline_delete))
        .route("/api/settings/pick-folder", post(api_settings_pick_folder))
        .route("/api/playback/state", get(api_playback_get).post(api_playback_post))
        .route("/api/playback/bg-started", post(api_playback_bg_started))
        .route("/api/app/hide-to-tray", post(api_hide_to_tray))
        .route("/api/history", get(api_history_get).post(api_history_post).delete(api_history_clear))
        .route("/api/saved", get(api_saved_get).post(api_saved_toggle))
        .route("/api/subscriptions", get(api_subs_get).post(api_subs_toggle))
        .route("/api/search-history", get(api_search_hist_get).post(api_search_hist_add).delete(api_search_hist_clear))
        .route("/api/settings", get(api_settings_get).post(api_settings_post))
        .route("/api/account", get(api_account_get))
        .route("/api/account/cookie", post(api_account_cookie_set).delete(api_account_logout))
        .route("/api/account/oauth/device", post(api_oauth_device))
        .route("/api/account/oauth/poll", post(api_oauth_poll))
        .route("/api/pair/receive/start", post(api_pair_start))
        .route("/api/pair/receive/status", get(api_pair_status))
        .route("/api/pair/receive/stop", post(api_pair_stop))
        .route("/api/pair/send", post(api_pair_send))
        .route("/api/app/shutdown", post(api_shutdown))
        .route("/", get(static_index))
        .route("/*path", get(static_file))
        .with_state(state)
}

async fn static_index() -> Response {
    serve_asset("index.html")
}

async fn static_file(Path(path): Path<String>) -> Response {
    let clean = path.trim_start_matches('/');
    if clean.is_empty() {
        return serve_asset("index.html");
    }
    serve_asset(clean)
}

fn serve_asset(name: &str) -> Response {
    match WebAssets::get(name) {
        Some(content) => {
            let mime = if name.ends_with(".html") {
                "text/html; charset=utf-8"
            } else if name.ends_with(".css") {
                "text/css; charset=utf-8"
            } else if name.ends_with(".js") {
                "application/javascript; charset=utf-8"
            } else if name.ends_with(".svg") {
                "image/svg+xml"
            } else if name.ends_with(".png") {
                "image/png"
            } else {
                "application/octet-stream"
            };
            ([(header::CONTENT_TYPE, mime)], content.data.into_owned()).into_response()
        }
        None => (StatusCode::NOT_FOUND, "Not found").into_response(),
    }
}

async fn api_health() -> Json<Value> {
    Json(json!({ "ok": true, "app": "EbutYou PC", "version": "1.1.0" }))
}

async fn api_diag(State(st): State<AppState>) -> Json<Value> {
    let mirrors: Vec<String> = st.repo.mirrors.get_invidious_mirrors().into_iter().take(6).collect();
    Json(json!({
        "version": "1.1.0",
        "prefers_proxy": st.stream_proxy.prefers_proxy(),
        "last_stream_error": st.stream_proxy.last_error(),
        "mirrors": mirrors,
    }))
}

async fn api_thumb(State(st): State<AppState>, Path(id): Path<String>) -> Response {
    if id.len() != 11 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return (StatusCode::BAD_REQUEST, "Invalid video id").into_response();
    }
    for file in ["hqdefault.jpg", "mqdefault.jpg"] {
        let url = format!("https://i.ytimg.com/vi/{id}/{file}");
        if let Ok(resp) = st
            .repo
            .client
            .get(&url)
            .timeout(std::time::Duration::from_secs(8))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(bytes) = resp.bytes().await {
                    if !bytes.is_empty() {
                        return (
                            StatusCode::OK,
                            [
                                (header::CONTENT_TYPE, "image/jpeg"),
                                (header::CACHE_CONTROL, "public, max-age=86400"),
                            ],
                            bytes.to_vec(),
                        )
                            .into_response();
                    }
                }
            }
        }
    }
    (StatusCode::NOT_FOUND, "Thumbnail unavailable").into_response()
}

#[derive(Deserialize)]
struct FeedQ {
    #[serde(default)]
    tab: String,
    #[serde(default)]
    chip: String,
    #[serde(default)]
    cont: String,
}

async fn api_feed(State(st): State<AppState>, Query(q): Query<FeedQ>) -> Response {
    let res = if q.tab == "explore" {
        st.repo.fetch_explore_feed(&q.cont).await
    } else {
        let seeds = st.db.get_habit_seeds();
        st.repo.fetch_home_feed(&q.chip, &q.cont, &seeds).await
    };
    match res {
        Ok(page) => Json(page).into_response(),
        Err(e) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": e.to_string() }))).into_response(),
    }
}

#[derive(Deserialize)]
struct SearchQ {
    #[serde(default)]
    q: String,
    #[serde(default)]
    cont: String,
}

async fn api_search(State(st): State<AppState>, Query(q): Query<SearchQ>) -> Response {
    let query = q.q.trim();
    if query.is_empty() {
        return Json(json!({ "items": [], "continuation": "", "source_used": "empty" })).into_response();
    }
    let _ = st.db.record_search(query);
    match st.repo.search_videos(query, &q.cont).await {
        Ok(page) => Json(page).into_response(),
        Err(e) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": e.to_string() }))).into_response(),
    }
}

async fn api_suggest(State(st): State<AppState>, Query(q): Query<SearchQ>) -> Json<Vec<String>> {
    Json(st.repo.fetch_suggestions(&q.q).await)
}

#[derive(Deserialize)]
struct VideoQ {
    #[serde(default)]
    audio: bool,
    #[serde(default)]
    quality: String,
    #[serde(default)]
    fresh: bool,
}

async fn api_video(State(st): State<AppState>, Path(id): Path<String>, Query(q): Query<VideoQ>) -> Response {
    if q.fresh {
        st.repo.rotate_top_mirror();
        if let Ok(mut cache) = st.video_cache.lock() {
            cache.remove(&id);
        }
    }
    let cached = if !q.fresh {
        st.video_cache.lock().ok().and_then(|c| {
            c.get(&id).and_then(|(ts, d)| {
                if ts.elapsed() < std::time::Duration::from_secs(600) {
                    Some(d.clone())
                } else {
                    None
                }
            })
        })
    } else {
        None
    };
    let from_cache = cached.is_some();
    let mut details = match cached {
        Some(d) => d,
        None => match st.repo.resolve_video_details(&id, q.fresh).await {
            Ok(d) => d,
            Err(e) => return (StatusCode::BAD_GATEWAY, Json(json!({ "error": e.to_string() }))).into_response(),
        },
    };

    // If first mirror returned streams that all fail pre-flight probe, auto-rotate once to another mirror
    if !from_cache && !q.fresh && !details.streams.is_empty() {
        let settings = st.db.get_settings();
        let qpref = if !q.quality.is_empty() { q.quality.as_str() } else { settings.default_quality.as_str() };
        let sel_idx = select_best_stream_index(&details.streams, qpref, q.audio, st.stream_proxy.prefers_proxy())
            .unwrap_or(0);
        let first_ok = match details.streams.get(sel_idx) {
            Some(sel) if !sel.is_hls => {
                let v_ok = st.stream_proxy.probe_reachable(&sel.url, &sel.user_agent).await;
                let a_ok = !sel.is_adaptive_pair()
                    || st.stream_proxy.probe_reachable(&sel.audio_url, &sel.user_agent).await;
                v_ok && a_ok
            }
            _ => true,
        };
        if !first_ok {
            let mut any_other_ok = false;
            for (i, s) in details.streams.iter().enumerate() {
                if i == sel_idx || s.is_hls {
                    continue;
                }
                if s.source.contains("-Proxy") && st.stream_proxy.probe_reachable(&s.url, &s.user_agent).await {
                    any_other_ok = true;
                    break;
                }
            }
            if !any_other_ok {
                st.repo.rotate_top_mirror();
                if let Ok(alt_details) = st.repo.resolve_video_details(&id, true).await {
                    if !alt_details.streams.is_empty() {
                        details = alt_details;
                    }
                }
            }
        }
    }

    if !from_cache && !details.streams.is_empty() {
        if let Ok(mut cache) = st.video_cache.lock() {
            if cache.len() >= 32 {
                cache.clear();
            }
            cache.insert(id.clone(), (std::time::Instant::now(), details.clone()));
        }
    }

    if !details.video.id.is_empty() && !details.video.title.is_empty() {
        let _ = st.db.record_watch(&details.video);
    }

    // Build peer -Proxy fallback lookup so direct 403 streams fail over transparently inside stream_proxy!
    let snapshot = details.streams.clone();
    for s in &mut details.streams {
        let peer = snapshot.iter().find(|p| {
            p.url != s.url
                && p.source.contains("-Proxy")
                && p.is_audio_only == s.is_audio_only
                && p.is_adaptive_pair() == s.is_adaptive_pair()
                && (p.height == s.height || p.itag == s.itag)
        });
        let fb_v = peer.map(|p| p.url.as_str()).unwrap_or("");
        s.proxy_url = st
            .stream_proxy
            .register_with_fallback(&s.url, fb_v, &s.user_agent, &s.mime_type, s.is_hls);
        if s.is_adaptive_pair() {
            let amime = if s.audio_mime_type.is_empty() { "audio/mp4" } else { s.audio_mime_type.as_str() };
            let fb_a = peer.map(|p| p.audio_url.as_str()).unwrap_or("");
            s.audio_proxy_url = st
                .stream_proxy
                .register_with_fallback(&s.audio_url, fb_a, &s.user_agent, amime, false);
        }
    }

    let settings = st.db.get_settings();
    let qpref = if !q.quality.is_empty() { q.quality.as_str() } else { settings.default_quality.as_str() };
    let mut chosen = select_best_stream_index(&details.streams, qpref, q.audio, st.stream_proxy.prefers_proxy())
        .unwrap_or(0);

    // Pre-flight probe so dead direct URLs fail over cleanly to Invidious-Proxy (or progressive 360p) immediately!
    if let Some(sel) = details.streams.get(chosen) {
        let ok_primary = if sel.is_hls {
            true
        } else {
            let v_ok = st.stream_proxy.probe_reachable(&sel.url, &sel.user_agent).await;
            let a_ok = !sel.is_adaptive_pair()
                || st.stream_proxy.probe_reachable(&sel.audio_url, &sel.user_agent).await;
            v_ok && a_ok
        };
        if !ok_primary {
            let mut switched = false;
            if let Some((alt_idx, _)) = details.streams.iter().enumerate().find(|(i, s)| {
                *i != chosen
                    && s.is_audio_only == sel.is_audio_only
                    && s.is_adaptive_pair() == sel.is_adaptive_pair()
                    && s.height == sel.height
                    && s.source.contains("-Proxy")
            }) {
                if let Some(alt) = details.streams.get(alt_idx) {
                    let v_ok = st.stream_proxy.probe_reachable(&alt.url, &alt.user_agent).await;
                    let a_ok = !alt.is_adaptive_pair()
                        || st.stream_proxy.probe_reachable(&alt.audio_url, &alt.user_agent).await;
                    if v_ok && a_ok {
                        chosen = alt_idx;
                        st.stream_proxy.set_prefers_proxy(true);
                        switched = true;
                    }
                }
            }
            if !switched && sel.is_adaptive_pair() {
                // Fall back to progressive MP4 (-Proxy first, then direct)
                for want_proxy in [true, false] {
                    if let Some((p_idx, _)) = details.streams.iter().enumerate().find(|(_, s)| {
                        !s.is_audio_only
                            && !s.is_hls
                            && !s.is_adaptive_pair()
                            && s.source.contains("-Proxy") == want_proxy
                    }) {
                        if let Some(ps) = details.streams.get(p_idx) {
                            if st.stream_proxy.probe_reachable(&ps.url, &ps.user_agent).await {
                                chosen = p_idx;
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
    details.selected_stream_index = chosen;
    Json(details).into_response()
}

async fn api_next(State(st): State<AppState>, Path(id): Path<String>) -> Json<Value> {
    match st.repo.fetch_next_details(&id).await {
        Some((desc, sub, rel)) => Json(json!({ "description": desc, "subscriber_count": sub, "related_videos": rel })),
        None => Json(json!({ "description": "", "subscriber_count": "", "related_videos": [] })),
    }
}

async fn api_history_get(State(st): State<AppState>) -> Json<Vec<VideoItem>> {
    Json(st.db.get_watch_history(120).unwrap_or_default())
}

async fn api_history_post(State(st): State<AppState>, Json(v): Json<VideoItem>) -> Json<Value> {
    let ok = st.db.record_watch(&v).is_ok();
    Json(json!({ "ok": ok }))
}

async fn api_history_clear(State(st): State<AppState>) -> Json<Value> {
    let ok = st.db.clear_watch_history().is_ok();
    Json(json!({ "ok": ok }))
}

async fn api_saved_get(State(st): State<AppState>) -> Json<Vec<VideoItem>> {
    Json(st.db.get_saved_videos().unwrap_or_default())
}

async fn api_saved_toggle(State(st): State<AppState>, Json(v): Json<VideoItem>) -> Json<Value> {
    let saved = st.db.toggle_saved(&v).unwrap_or(false);
    Json(json!({ "ok": true, "saved": saved }))
}

async fn api_subs_get(State(st): State<AppState>) -> Response {
    Json(st.db.get_subscriptions().unwrap_or_default()).into_response()
}

#[derive(Deserialize)]
struct SubReq {
    channel_id: String,
    channel_name: String,
    #[serde(default)]
    avatar_url: String,
}

async fn api_subs_toggle(State(st): State<AppState>, Json(r): Json<SubReq>) -> Json<Value> {
    let subbed = st.db.toggle_subscribed(&r.channel_id, &r.channel_name, &r.avatar_url).unwrap_or(false);
    Json(json!({ "ok": true, "subscribed": subbed }))
}

async fn api_search_hist_get(State(st): State<AppState>) -> Json<Vec<String>> {
    Json(st.db.get_search_history(12).unwrap_or_default())
}

#[derive(Deserialize)]
struct TextReq {
    #[serde(default)]
    query: String,
}

async fn api_search_hist_add(State(st): State<AppState>, Json(r): Json<TextReq>) -> Json<Value> {
    let _ = st.db.record_search(&r.query);
    Json(json!({ "ok": true }))
}

async fn api_search_hist_clear(State(st): State<AppState>) -> Json<Value> {
    let _ = st.db.clear_search_history();
    Json(json!({ "ok": true }))
}

async fn api_settings_get(State(st): State<AppState>) -> Json<AppSettings> {
    Json(st.db.get_settings())
}

async fn api_settings_post(State(st): State<AppState>, Json(s): Json<AppSettings>) -> Json<Value> {
    let ok = st.db.save_settings(&s).is_ok();
    st.repo.set_custom_mirror(&s.custom_mirror_url);
    Json(json!({ "ok": ok }))
}

async fn api_account_get(State(st): State<AppState>) -> Json<Value> {
    let acc = st.db.get_account_status();
    if acc.has_cookie && acc.name.is_empty() {
        if let Some(profile) = st.repo.fetch_account_profile().await {
            let _ = st.db.set_account_profile(&profile);
            return Json(json!(st.db.get_account_status()));
        }
    }
    Json(json!(acc))
}

#[derive(Deserialize)]
struct CookieReq {
    cookie: String,
}

async fn api_account_cookie_set(State(st): State<AppState>, Json(r): Json<CookieReq>) -> Response {
    if !auth::has_valid_cookie(&r.cookie) {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": "Cookie thiếu SAPISID hoặc __Secure-3PAPISID" })),
        )
            .into_response();
    }
    let _ = st.db.set_auth_cookie(&r.cookie);
    let norm = st.db.get_auth_cookie();
    st.repo.set_auth_cookie(&norm);
    let verified = if let Some(profile) = st.repo.fetch_account_profile().await {
        let _ = st.db.set_account_profile(&profile);
        true
    } else {
        st.repo.verify_account_cookie(&norm).await
    };
    Json(json!({
        "ok": true,
        "verified": verified,
        "account": st.db.get_account_status()
    }))
    .into_response()
}

async fn api_account_logout(State(st): State<AppState>) -> Json<Value> {
    let _ = st.db.clear_account();
    st.repo.set_auth_cookie("");
    Json(json!({ "ok": true, "account": st.db.get_account_status() }))
}

#[derive(Deserialize)]
struct OauthStartReq {
    client_id: String,
    #[serde(default)]
    client_secret: String,
}

async fn api_oauth_device(State(st): State<AppState>, Json(r): Json<OauthStartReq>) -> Response {
    let _ = st.db.set_kv("oauth_client_id", r.client_id.trim());
    let _ = st.db.set_kv("oauth_client_secret", r.client_secret.trim());
    match auth::request_device_code(&st.repo.client, &r.client_id).await {
        Ok(dc) => Json(dc).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e.to_string() }))).into_response(),
    }
}

#[derive(Deserialize)]
struct OauthPollReq {
    client_id: String,
    #[serde(default)]
    client_secret: String,
    device_code: String,
}

async fn api_oauth_poll(State(st): State<AppState>, Json(r): Json<OauthPollReq>) -> Response {
    match auth::poll_device_token(&st.repo.client, &r.client_id, &r.client_secret, &r.device_code).await {
        Ok(tr) if !tr.access_token.is_empty() => {
            let _ = st.db.set_kv("oauth_access", &tr.access_token);
            let _ = st.db.set_kv("oauth_refresh", &tr.refresh_token);
            let _ = st.db.set_kv("oauth_exp", &tr.expires_at_epoch_sec.to_string());
            let _ = st.db.set_kv("account_label", "OAuth TV");
            Json(json!({ "ok": true, "account": st.db.get_account_status() })).into_response()
        }
        Ok(tr) => Json(json!({ "ok": false, "error": tr.error })).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": e.to_string() }))).into_response(),
    }
}

async fn api_pair_start(State(st): State<AppState>) -> Response {
    let db_c = st.db.clone();
    let repo_c = st.repo.clone();
    match st
        .pairing
        .start_receive(
            crate::pairing::DEFAULT_HTTP_PORT,
            crate::pairing::DEFAULT_UDP_PORT,
            move |cookie| {
                let _ = db_c.set_auth_cookie(&cookie);
                let norm = db_c.get_auth_cookie();
                repo_c.set_auth_cookie(&norm);
                let db_p = db_c.clone();
                let repo_p = repo_c.clone();
                tokio::spawn(async move {
                    if let Some(profile) = repo_p.fetch_account_profile().await {
                        let _ = db_p.set_account_profile(&profile);
                    }
                });
            },
        )
        .await
    {
        Ok(ps) => Json(ps).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))).into_response(),
    }
}

async fn api_pair_status(State(st): State<AppState>) -> Json<Value> {
    Json(json!({
        "pairing": st.pairing.status(),
        "account": st.db.get_account_status()
    }))
}

async fn api_pair_stop(State(st): State<AppState>) -> Json<Value> {
    st.pairing.stop();
    Json(json!({ "ok": true }))
}

#[derive(Deserialize)]
struct PairSendReq {
    pin: String,
    #[serde(default)]
    target_ip: String,
}

async fn api_pair_send(State(st): State<AppState>, Json(r): Json<PairSendReq>) -> Response {
    let cookie = st.db.get_auth_cookie();
    match crate::pairing::send_to_phone(&st.repo.client, &r.pin, &cookie, &r.target_ip).await {
        Ok(msg) => Json(json!({ "ok": true, "message": msg })).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": e.to_string() }))).into_response(),
    }
}

async fn api_shutdown(State(st): State<AppState>) -> Json<Value> {
    st.pairing.stop();
    crate::tray::close_app_window();
    st.shutdown.notify_waiters();
    Json(json!({ "ok": true }))
}

async fn api_hide_to_tray() -> Json<Value> {
    crate::tray::hide_app_window();
    Json(json!({ "ok": true }))
}

async fn api_playback_get(State(st): State<AppState>) -> Json<PlaybackSnapshot> {
    let snap = st.playback.lock().map(|p| p.clone()).unwrap_or_default();
    Json(snap)
}

async fn api_playback_post(State(st): State<AppState>, Json(snap): Json<PlaybackSnapshot>) -> Json<Value> {
    if let Ok(mut guard) = st.playback.lock() {
        *guard = snap;
    }
    Json(json!({ "ok": true }))
}

async fn api_playback_bg_started() -> Json<Value> {
    crate::tray::notify_bg_playing();
    Json(json!({ "ok": true }))
}

#[derive(Deserialize)]
struct EnqueueDownloadsReq {
    items: Vec<DownloadRequestItem>,
}

#[derive(Deserialize)]
struct OpenFolderReq {
    #[serde(default)]
    path: String,
}

async fn api_downloads_list(State(st): State<AppState>) -> Response {
    Json(st.downloads.snapshot()).into_response()
}

async fn api_downloads_enqueue(State(st): State<AppState>, Json(r): Json<EnqueueDownloadsReq>) -> Response {
    let created = st.downloads.enqueue(r.items);
    Json(json!({
        "ok": true,
        "enqueued": created.len(),
        "jobs": created,
        "snapshot": st.downloads.snapshot()
    }))
    .into_response()
}

async fn api_downloads_cancel(State(st): State<AppState>, Path(id): Path<String>) -> Json<Value> {
    let ok = st.downloads.cancel(&id);
    Json(json!({ "ok": ok, "snapshot": st.downloads.snapshot() }))
}

async fn api_downloads_retry(State(st): State<AppState>, Path(id): Path<String>) -> Json<Value> {
    let job = st.downloads.retry(&id);
    Json(json!({ "ok": job.is_some(), "job": job, "snapshot": st.downloads.snapshot() }))
}

async fn api_downloads_clear(State(st): State<AppState>) -> Json<Value> {
    let removed = st.downloads.clear_finished();
    Json(json!({ "ok": true, "removed": removed, "snapshot": st.downloads.snapshot() }))
}

async fn api_downloads_open_folder(
    State(st): State<AppState>,
    body: Option<Json<OpenFolderReq>>,
) -> Json<Value> {
    let p = body.map(|b| b.path.clone()).filter(|s| !s.trim().is_empty());
    st.downloads.open_output_location(p.as_deref());
    Json(json!({ "ok": true }))
}

async fn api_playlist(State(st): State<AppState>, Path(id): Path<String>) -> Response {
    match st.repo.fetch_playlist(&id).await {
        Ok(pl) => Json(pl).into_response(),
        Err(e) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": e.to_string() }))).into_response(),
    }
}

async fn api_offline_list(State(st): State<AppState>) -> Json<Value> {
    let items = st.db.get_downloads().unwrap_or_default();
    let mut playlists: Vec<String> = Vec::new();
    for it in &items {
        let p = it.playlist_name.trim();
        if !p.is_empty() && !playlists.iter().any(|x| x == p) {
            playlists.push(p.to_string());
        }
    }
    Json(json!({ "items": items, "playlists": playlists }))
}

#[derive(Deserialize)]
struct DeleteOfflineQ {
    #[serde(default)]
    delete_file: bool,
}

async fn api_offline_delete(
    State(st): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<DeleteOfflineQ>,
) -> Json<Value> {
    let mut file_deleted = false;
    if q.delete_file {
        if let Ok(Some(item)) = st.db.get_download_by_id(&id) {
            if std::path::Path::new(&item.file_path).is_file() {
                file_deleted = std::fs::remove_file(&item.file_path).is_ok();
            }
        }
    }
    let ok = st.db.delete_download(&id).is_ok();
    Json(json!({ "ok": ok, "file_deleted": file_deleted }))
}

async fn api_offline_media(
    State(st): State<AppState>,
    Path(id): Path<String>,
    headers: axum::http::HeaderMap,
) -> Response {
    let Some(item) = st.db.get_download_by_id(&id).ok().flatten() else {
        return (StatusCode::NOT_FOUND, "Offline item not found").into_response();
    };
    let path = std::path::PathBuf::from(&item.file_path);
    let Ok(meta) = tokio::fs::metadata(&path).await else {
        return (StatusCode::NOT_FOUND, "Local file missing").into_response();
    };
    let total = meta.len();
    if total == 0 {
        return (StatusCode::RANGE_NOT_SATISFIABLE, "Empty file").into_response();
    }
    let lower = item.file_path.to_ascii_lowercase();
    let ctype = if lower.ends_with(".webm") {
        "audio/webm"
    } else if lower.ends_with(".m4a") {
        "audio/mp4"
    } else {
        "video/mp4"
    };

    use tokio::io::{AsyncReadExt, AsyncSeekExt};
    let range_hdr = headers.get(header::RANGE).and_then(|v| v.to_str().ok());
    let (start, end, is_partial) = if let Some(rs) = range_hdr.and_then(|s| s.trim().strip_prefix("bytes=")) {
        let mut parts = rs.split('-');
        let s_str = parts.next().unwrap_or("").trim();
        let e_str = parts.next().unwrap_or("").trim();
        let s = s_str.parse::<u64>().unwrap_or(0);
        if s >= total {
            return (StatusCode::RANGE_NOT_SATISFIABLE, "Range out of bounds").into_response();
        }
        let e = if e_str.is_empty() {
            total - 1
        } else {
            e_str.parse::<u64>().unwrap_or(total - 1).min(total - 1)
        };
        (s, e.max(s), true)
    } else {
        (0, total - 1, false)
    };

    let mut file = match tokio::fs::File::open(&path).await {
        Ok(f) => f,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };
    if start > 0 && file.seek(std::io::SeekFrom::Start(start)).await.is_err() {
        return (StatusCode::INTERNAL_SERVER_ERROR, "Seek failed").into_response();
    }
    let len = end - start + 1;
    let limited = file.take(len);
    let stream = tokio_util_free_stream(limited);

    let mut resp = Response::new(axum::body::Body::from_stream(stream));
    *resp.status_mut() = if is_partial {
        StatusCode::PARTIAL_CONTENT
    } else {
        StatusCode::OK
    };
    if let Ok(v) = axum::http::HeaderValue::from_str(ctype) {
        resp.headers_mut().insert(header::CONTENT_TYPE, v);
    }
    resp.headers_mut().insert(
        header::ACCEPT_RANGES,
        axum::http::HeaderValue::from_static("bytes"),
    );
    if let Ok(v) = axum::http::HeaderValue::from_str(&len.to_string()) {
        resp.headers_mut().insert(header::CONTENT_LENGTH, v);
    }
    if is_partial {
        if let Ok(v) = axum::http::HeaderValue::from_str(&format!("bytes {start}-{end}/{total}")) {
            resp.headers_mut().insert(header::CONTENT_RANGE, v);
        }
    }
    resp
}

fn tokio_util_free_stream(
    reader: tokio::io::Take<tokio::fs::File>,
) -> impl futures_util::Stream<Item = Result<bytes::Bytes, std::io::Error>> + Send + 'static {
    futures_util::stream::unfold(reader, |mut r| async move {
        let mut buf = vec![0u8; 64 * 1024];
        match tokio::io::AsyncReadExt::read(&mut r, &mut buf).await {
            Ok(0) => None,
            Ok(n) => {
                buf.truncate(n);
                Some((Ok(bytes::Bytes::from(buf)), r))
            }
            Err(e) => Some((Err(e), r)),
        }
    })
}

async fn api_settings_pick_folder() -> Json<Value> {
    let picked = tokio::task::spawn_blocking(crate::download_mgr::pick_folder_dialog)
        .await
        .ok()
        .flatten();
    match picked {
        Some(p) => Json(json!({ "ok": true, "path": p })),
        None => Json(json!({ "ok": false, "path": "" })),
    }
}

#[derive(Deserialize)]
struct MuxReq {
    video_url: String,
    #[serde(default)]
    video_fallback_url: String,
    audio_url: String,
    #[serde(default)]
    audio_fallback_url: String,
    #[serde(default)]
    user_agent: String,
    #[serde(default)]
    title: String,
}

fn unique_output_path(dir: &std::path::Path, base_name: &str, ext: &str) -> std::path::PathBuf {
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
    dir.join(format!("{base_name}_{}.mp4", std::process::id()))
}

const DL_CHUNK_BYTES: usize = 1024 * 1024;
const DL_PARALLEL_WORKERS: usize = 4;

fn parse_content_range_total(header_val: Option<&axum::http::HeaderValue>) -> Option<usize> {
    let s = header_val?.to_str().ok()?;
    let (_, total_str) = s.split_once('/')?;
    let total = total_str.trim().parse::<usize>().ok()?;
    if total > 0 { Some(total) } else { None }
}

async fn fetch_one_range_chunk(
    client: &reqwest::Client,
    url: &str,
    ua: &str,
    start: usize,
    end: usize,
) -> anyhow::Result<Vec<u8>> {
    let mut last_err: Option<anyhow::Error> = None;
    for _attempt in 0..3 {
        let mut req = client
            .get(url)
            .header("Accept-Encoding", "identity")
            .header("Range", format!("bytes={start}-{end}"))
            .timeout(std::time::Duration::from_secs(20));
        if !ua.is_empty() {
            req = req.header("User-Agent", ua);
        }
        match req.send().await {
            Ok(resp) => {
                if !resp.status().is_success() && resp.status() != StatusCode::PARTIAL_CONTENT {
                    anyhow::bail!("HTTP {}", resp.status());
                }
                match resp.bytes().await {
                    Ok(b) if !b.is_empty() => return Ok(b.to_vec()),
                    Ok(_) => last_err = Some(anyhow::anyhow!("Empty chunk {start}-{end}")),
                    Err(e) => last_err = Some(e.into()),
                }
            }
            Err(e) => last_err = Some(e.into()),
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    Err(last_err.unwrap_or_else(|| anyhow::anyhow!("Chunk {start}-{end} failed")))
}

async fn fetch_stream_bytes(client: &reqwest::Client, url: &str, ua: &str) -> anyhow::Result<Vec<u8>> {
    let mut req0 = client
        .get(url)
        .header("Accept-Encoding", "identity")
        .header("Range", format!("bytes=0-{}", DL_CHUNK_BYTES - 1))
        .timeout(std::time::Duration::from_secs(20));
    if !ua.is_empty() {
        req0 = req0.header("User-Agent", ua);
    }
    let resp0 = req0.send().await?;
    let status0 = resp0.status();
    if status0.as_u16() >= 400 {
        anyhow::bail!("HTTP {status0}");
    }
    if status0 == StatusCode::OK {
        let b = resp0.bytes().await?;
        if b.is_empty() {
            anyhow::bail!("Empty stream body");
        }
        return Ok(b.to_vec());
    }

    let total = parse_content_range_total(resp0.headers().get(header::CONTENT_RANGE)).unwrap_or(0);
    let chunk0 = resp0.bytes().await?.to_vec();
    if chunk0.is_empty() {
        anyhow::bail!("Empty initial chunk");
    }
    if total == 0 || chunk0.len() >= total {
        return Ok(chunk0);
    }

    let mut full = vec![0u8; total];
    let copy0 = chunk0.len().min(total);
    full[..copy0].copy_from_slice(&chunk0[..copy0]);

    let sem = Arc::new(tokio::sync::Semaphore::new(DL_PARALLEL_WORKERS));
    let mut join_set = tokio::task::JoinSet::new();
    let mut pos = copy0;
    while pos < total {
        let end = (pos + DL_CHUNK_BYTES - 1).min(total - 1);
        let c = client.clone();
        let u = url.to_string();
        let agent = ua.to_string();
        let s = sem.clone();
        join_set.spawn(async move {
            let _permit = s.acquire_owned().await.map_err(|e| anyhow::anyhow!("{e}"))?;
            let bytes = fetch_one_range_chunk(&c, &u, &agent, pos, end).await?;
            Ok::<(usize, Vec<u8>), anyhow::Error>((pos, bytes))
        });
        pos = end + 1;
    }

    while let Some(res) = join_set.join_next().await {
        let (offset, bytes) = res.map_err(|e| anyhow::anyhow!("{e}"))??;
        let end = (offset + bytes.len()).min(total);
        let len = end.saturating_sub(offset);
        if len > 0 {
            full[offset..end].copy_from_slice(&bytes[..len]);
        }
    }

    Ok(full)
}

async fn download_bytes_with_fallback(
    client: &reqwest::Client,
    primary_url: &str,
    fallback_url: &str,
    ua: &str,
) -> anyhow::Result<Vec<u8>> {
    match fetch_stream_bytes(client, primary_url, ua).await {
        Ok(b) => Ok(b),
        Err(first_err) => {
            if !fallback_url.is_empty() && fallback_url != primary_url {
                fetch_stream_bytes(client, fallback_url, ua).await
            } else {
                Err(first_err)
            }
        }
    }
}

async fn api_download_mux(State(st): State<AppState>, Json(r): Json<MuxReq>) -> Response {
    let safe_title: String = r
        .title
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
    let base_name = if safe_title.is_empty() {
        "ebutyou_hd".to_string()
    } else {
        safe_title
    };

    let dl_dir = std::env::var_os("USERPROFILE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Downloads")
        .join("EbutYou");
    let _ = std::fs::create_dir_all(&dl_dir);
    let out_path = unique_output_path(&dl_dir, &base_name, ".mp4");

    // Download both HD video & M4A audio concurrently with automatic -Proxy fallback!
    let client_v = st.repo.client.clone();
    let client_a = st.repo.client.clone();
    let (res_v, res_a) = tokio::join!(
        download_bytes_with_fallback(&client_v, &r.video_url, &r.video_fallback_url, &r.user_agent),
        download_bytes_with_fallback(&client_a, &r.audio_url, &r.audio_fallback_url, &r.user_agent)
    );

    let (v_bytes, a_bytes) = match (res_v, res_a) {
        (Ok(v), Ok(a)) => (v, a),
        (Err(e), _) => {
            return (
                StatusCode::BAD_GATEWAY,
                Json(json!({ "ok": false, "error": format!("Không tải được luồng video HD: {e}") })),
            )
                .into_response();
        }
        (_, Err(e)) => {
            return (
                StatusCode::BAD_GATEWAY,
                Json(json!({ "ok": false, "error": format!("Không tải được luồng audio M4A: {e}") })),
            )
                .into_response();
        }
    };

    // Primary path: Built-in Pure-Rust lossless fMP4 muxer (zero ffmpeg required!)
    let mux_res = tokio::task::spawn_blocking(move || crate::mp4_muxer::mux_fmp4(&v_bytes, &a_bytes)).await;
    match mux_res {
        Ok(Ok(merged)) => {
            if let Err(e) = tokio::fs::write(&out_path, &merged).await {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({ "ok": false, "error": format!("Lỗi ghi tệp MP4: {e}") })),
                )
                    .into_response();
            }
            let size_mb = ((merged.len() as f64) / (1024.0 * 1024.0) * 100.0).round() / 100.0;
            return Json(json!({
                "ok": true,
                "path": out_path.to_string_lossy(),
                "size_mb": size_mb,
                "muxer": "builtin-rust"
            }))
            .into_response();
        }
        Ok(Err(mux_err)) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "ok": false,
                    "error": format!("Luồng không phải fMP4 chuẩn để ghép nội bộ: {mux_err}")
                })),
            )
                .into_response();
        }
        Err(join_err) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "error": format!("Lỗi luồng ghép MP4: {join_err}") })),
            )
                .into_response();
        }
    }
}

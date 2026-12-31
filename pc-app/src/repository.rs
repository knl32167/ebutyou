use crate::auth;
use crate::mirrors::MirrorPool;
use crate::models::{AccountProfile, FeedPage, PlaylistResult, StreamOption, VideoDetails, VideoItem};
use crate::parsers;
use anyhow::{anyhow, Result};
use reqwest::header::{HeaderMap, HeaderValue, CONTENT_TYPE, USER_AGENT};
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const YT_BASE: &str = "https://www.youtube.com";
const UA_WEB: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/128.0.0.0 Safari/537.36";
const UA_VR: &str =
    "com.google.android.apps.youtube.vr.oculus/1.61.48 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip";
const UA_IOS: &str =
    "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)";
const RACE_COUNT: usize = 6;
const BOT_COOLDOWN: Duration = Duration::from_secs(10 * 60);

struct RepoState {
    visitor_data: String,
    auth_cookie: String,
    bot_blocked_until: Option<Instant>,
}

#[derive(Clone)]
pub struct MediaRepository {
    pub client: reqwest::Client,
    pub mirrors: MirrorPool,
    state: Arc<Mutex<RepoState>>,
}

impl MediaRepository {
    pub fn new(client: reqwest::Client) -> Self {
        let mirrors = MirrorPool::new();
        mirrors.refresh_async(client.clone());
        Self {
            client,
            mirrors,
            state: Arc::new(Mutex::new(RepoState {
                visitor_data: String::new(),
                auth_cookie: String::new(),
                bot_blocked_until: None,
            })),
        }
    }

    pub fn set_auth_cookie(&self, cookie: &str) {
        if let Ok(mut st) = self.state.lock() {
            st.auth_cookie = cookie.trim().to_string();
            if !st.auth_cookie.is_empty() {
                st.bot_blocked_until = None;
            }
        }
    }

    pub fn set_custom_mirror(&self, url: &str) {
        self.mirrors.set_custom_mirror(url);
    }

    pub fn rotate_top_mirror(&self) {
        self.mirrors.rotate_first_to_back();
    }

    fn snapshot_auth(&self) -> (String, String, bool) {
        let Ok(st) = self.state.lock() else {
            return (String::new(), String::new(), false);
        };
        let blocked = st.auth_cookie.is_empty()
            && st
                .bot_blocked_until
                .map(|t| Instant::now() < t)
                .unwrap_or(false);
        (st.visitor_data.clone(), st.auth_cookie.clone(), blocked)
    }

    fn save_visitor_data(&self, vd: &str) {
        if vd.is_empty() {
            return;
        }
        if let Ok(mut st) = self.state.lock() {
            st.visitor_data = vd.to_string();
        }
    }

    fn mark_bot_blocked(&self) {
        if let Ok(mut st) = self.state.lock() {
            if st.auth_cookie.is_empty() {
                st.bot_blocked_until = Some(Instant::now() + BOT_COOLDOWN);
            }
        }
    }

    pub async fn fetch_home_feed(
        &self,
        chip_query: &str,
        continuation: &str,
        habit_seeds: &[String],
    ) -> Result<FeedPage> {
        let q = chip_query.trim();
        if !q.is_empty() {
            return self.search_videos(q, continuation).await;
        }
        let (vd, cookie, _) = self.snapshot_auth();
        let is_synthetic_page = continuation.starts_with("home_p:");

        // Signed-in users get personalized InnerTube Home feed first (unless paging synthetic home_p:)
        if !cookie.is_empty() && !is_synthetic_page {
            let mut payload = json!({ "context": build_web_context(&vd) });
            if !continuation.is_empty() {
                payload["continuation"] = json!(continuation);
            } else {
                payload["browseId"] = json!("FEwhat_to_watch");
            }
            if let Ok(text) = self
                .post_innertube("/youtubei/v1/browse?prettyPrint=false", &payload, UA_WEB, true, 9)
                .await
            {
                if let Ok(mut page) = parsers::parse_innertube_feed(&text, "InnerTube") {
                    self.save_visitor_data(&page.visitor_data);
                    let vods = filter_playable_vods(page.items);
                    if vods.len() >= 4 {
                        page.items = vods;
                        if page.continuation.is_empty() {
                            page.continuation = "home_p:2".to_string();
                        }
                        return Ok(page);
                    }
                }
            }
        }

        let page_num = parse_page_token(continuation, "home_p:").unwrap_or(1);
        self.fetch_vod_home_feed(habit_seeds, page_num).await
    }

    pub async fn fetch_explore_feed(&self, continuation: &str) -> Result<FeedPage> {
        let page_num = parse_page_token(continuation, "exp_p:").unwrap_or(1);
        if page_num == 1 {
            if let Ok(mut p) = self.fetch_trending_mirrors().await {
                let vods = filter_playable_vods(p.items);
                if vods.len() >= 6 {
                    p.items = vods;
                    p.continuation = "exp_p:2".to_string();
                    return Ok(p);
                }
            }
        }
        let explore_queries = [
            "nhạc trẻ việt nam nổi bật",
            "khoa học công nghệ thú vị",
            "hoạt hình giải trí hay",
        ];
        let (r1, r2, r3) = tokio::join!(
            self.race_invidious_search(explore_queries[0], page_num),
            self.race_invidious_search(explore_queries[1], page_num),
            self.race_invidious_search(explore_queries[2], page_num),
        );
        let lists = [
            filter_playable_vods(r1.map(|p| p.items).unwrap_or_default()),
            filter_playable_vods(r2.map(|p| p.items).unwrap_or_default()),
            filter_playable_vods(r3.map(|p| p.items).unwrap_or_default()),
        ];
        let items = interleave_dedup(&lists, 24);
        let next_cont = if !items.is_empty() && page_num < 25 {
            format!("exp_p:{}", page_num + 1)
        } else {
            String::new()
        };
        if !items.is_empty() {
            return Ok(FeedPage {
                items,
                continuation: next_cont,
                visitor_data: String::new(),
                source_used: "Khám phá & Thịnh hành".to_string(),
            });
        }
        self.search_videos("nhạc acoustic việt nam hay nhất", &format!("inv_p:{page_num}")).await
    }

    async fn fetch_vod_home_feed(&self, habit_seeds: &[String], page_num: usize) -> Result<FeedPage> {
        let (queries, inv_page) = select_home_queries(habit_seeds, page_num);
        let q0 = queries.first().map(|s| s.as_str()).unwrap_or("kiến thức thú vị khoa học giáo dục");
        let q1 = queries.get(1).map(|s| s.as_str()).unwrap_or("phim hoạt hình doraemon tiếng việt");
        let q2 = queries.get(2).map(|s| s.as_str()).unwrap_or("nhạc acoustic chill việt nam");
        let (r0, r1, r2) = tokio::join!(
            self.race_invidious_search(q0, inv_page),
            self.race_invidious_search(q1, inv_page),
            self.race_invidious_search(q2, inv_page),
        );
        let lists = [
            filter_playable_vods(r0.map(|p| p.items).unwrap_or_default()),
            filter_playable_vods(r1.map(|p| p.items).unwrap_or_default()),
            filter_playable_vods(r2.map(|p| p.items).unwrap_or_default()),
        ];
        let items = interleave_dedup(&lists, 24);
        let source_used = if habit_seeds.is_empty() {
            "Đề xuất Giáo dục • Hoạt hình • Âm nhạc".to_string()
        } else {
            "Đề xuất theo thói quen của bạn".to_string()
        };
        if !items.is_empty() {
            let cont = if page_num < 25 {
                format!("home_p:{}", page_num + 1)
            } else {
                String::new()
            };
            return Ok(FeedPage {
                items,
                continuation: cont,
                visitor_data: String::new(),
                source_used,
            });
        }
        // Fallback single wholesome search with pagination
        let mut fb = self.search_videos("nhạc acoustic chill việt nam", &format!("inv_p:{inv_page}")).await?;
        fb.items = filter_playable_vods(fb.items);
        fb.continuation = if page_num < 25 {
            format!("home_p:{}", page_num + 1)
        } else {
            String::new()
        };
        fb.source_used = source_used;
        Ok(fb)
    }

    pub async fn search_videos(&self, query: &str, continuation: &str) -> Result<FeedPage> {
        self.mirrors.refresh_async(self.client.clone());
        let is_inv_page = continuation.starts_with("inv_p:");
        if continuation.is_empty() || is_inv_page {
            let page_num = parse_page_token(continuation, "inv_p:").unwrap_or(1);
            if let Some(mut fast) = self.race_invidious_search(query, page_num).await {
                if !fast.items.is_empty() {
                    fast.continuation = if page_num < 20 {
                        format!("inv_p:{}", page_num + 1)
                    } else {
                        String::new()
                    };
                    return Ok(fast);
                }
            }
        }
        let (vd, _, _) = self.snapshot_auth();
        let mut payload = json!({ "context": build_web_context(&vd) });
        if !continuation.is_empty() && !is_inv_page {
            payload["continuation"] = json!(continuation);
        } else {
            payload["query"] = json!(query);
        }
        if let Ok(text) = self.post_innertube("/youtubei/v1/search?prettyPrint=false", &payload, UA_WEB, true, 9).await {
            if let Ok(page) = parsers::parse_innertube_feed(&text, "InnerTube") {
                self.save_visitor_data(&page.visitor_data);
                if !page.items.is_empty() {
                    return Ok(page);
                }
            }
        }
        let enc_q = urlencoding(query);
        for m in self.mirrors.get_piped_mirrors() {
            let url = format!("{m}/search?q={enc_q}&filter=videos");
            if let Ok(resp) = self.client.get(&url).header(USER_AGENT, UA_WEB).timeout(Duration::from_secs(6)).send().await {
                if resp.status().is_success() {
                    if let Ok(body) = resp.text().await {
                        if let Ok(p) = parsers::parse_piped_search(&body, "Piped") {
                            if !p.items.is_empty() {
                                self.mirrors.report_success(&m);
                                return Ok(p);
                            }
                        }
                    }
                }
            }
            self.mirrors.report_failure(&m);
        }
        Err(anyhow!("Không tải được kết quả tìm kiếm."))
    }

    async fn race_invidious_search(&self, query: &str, page_num: usize) -> Option<FeedPage> {
        let invs = self.mirrors.get_invidious_mirrors();
        let n = invs.len().min(RACE_COUNT);
        if n == 0 {
            return None;
        }
        let enc_q = urlencoding(query);
        let page_suffix = if page_num > 1 {
            format!("&page={page_num}")
        } else {
            String::new()
        };
        let (tx, mut rx) = mpsc::channel::<FeedPage>(n);
        for m in invs.into_iter().take(n) {
            let client = self.client.clone();
            let mirrors = self.mirrors.clone();
            let tx_c = tx.clone();
            let url = format!("{m}/api/v1/search?q={enc_q}&type=video{page_suffix}");
            tokio::spawn(async move {
                match client.get(&url).header(USER_AGENT, UA_WEB).timeout(Duration::from_secs(5)).send().await {
                    Ok(resp) if resp.status().is_success() => {
                        if let Ok(body) = resp.text().await {
                            if let Ok(page) = parsers::parse_invidious_list(&body, "Invidious") {
                                if !page.items.is_empty() {
                                    mirrors.report_success(&m);
                                    let _ = tx_c.send(page).await;
                                    return;
                                }
                            }
                        }
                        mirrors.report_failure(&m);
                    }
                    _ => mirrors.report_failure(&m),
                }
            });
        }
        drop(tx);
        rx.recv().await
    }

    async fn fetch_trending_mirrors(&self) -> Result<FeedPage> {
        self.mirrors.refresh_async(self.client.clone());
        let invs = self.mirrors.get_invidious_mirrors();
        let n = invs.len().min(RACE_COUNT);
        if n > 0 {
            let (tx, mut rx) = mpsc::channel::<FeedPage>(n);
            for m in invs.into_iter().take(n) {
                let client = self.client.clone();
                let mirrors = self.mirrors.clone();
                let tx_c = tx.clone();
                let url = format!("{m}/api/v1/trending?region=VN");
                tokio::spawn(async move {
                    match client.get(&url).header(USER_AGENT, UA_WEB).timeout(Duration::from_secs(5)).send().await {
                        Ok(resp) if resp.status().is_success() => {
                            if let Ok(body) = resp.text().await {
                                if let Ok(page) = parsers::parse_invidious_list(&body, "Invidious") {
                                    if !page.items.is_empty() {
                                        mirrors.report_success(&m);
                                        let _ = tx_c.send(page).await;
                                        return;
                                    }
                                }
                            }
                            mirrors.report_failure(&m);
                        }
                        _ => mirrors.report_failure(&m),
                    }
                });
            }
            drop(tx);
            if let Some(page) = rx.recv().await {
                return Ok(page);
            }
        }
        for m in self.mirrors.get_piped_mirrors() {
            let url = format!("{m}/trending?region=VN");
            if let Ok(resp) = self.client.get(&url).header(USER_AGENT, UA_WEB).timeout(Duration::from_secs(6)).send().await {
                if resp.status().is_success() {
                    if let Ok(body) = resp.text().await {
                        if let Ok(p) = parsers::parse_piped_trending(&body, "Piped") {
                            if !p.items.is_empty() {
                                self.mirrors.report_success(&m);
                                return Ok(p);
                            }
                        }
                    }
                }
            }
            self.mirrors.report_failure(&m);
        }
        Err(anyhow!("Không tải được bảng thịnh hành."))
    }

    pub async fn fetch_playlist(&self, list_id: &str) -> Result<PlaylistResult> {
        let lid = list_id.trim();
        if lid.is_empty() {
            return Err(anyhow!("Mã playlist rỗng"));
        }
        self.mirrors.refresh_async(self.client.clone());
        let invs = self.mirrors.get_invidious_mirrors();
        let n = invs.len().min(RACE_COUNT);
        if n > 0 {
            let (tx, mut rx) = mpsc::channel::<PlaylistResult>(n);
            for m in invs.into_iter().take(n) {
                let client = self.client.clone();
                let mirrors = self.mirrors.clone();
                let tx_c = tx.clone();
                let id_c = lid.to_string();
                let url = format!("{m}/api/v1/playlists/{id_c}");
                tokio::spawn(async move {
                    match client.get(&url).header(USER_AGENT, UA_WEB).timeout(Duration::from_secs(7)).send().await {
                        Ok(resp) if resp.status().is_success() => {
                            if let Ok(body) = resp.text().await {
                                if let Ok(pl) = parsers::parse_invidious_playlist(&body, &id_c, "Invidious") {
                                    if !pl.items.is_empty() {
                                        mirrors.report_success(&m);
                                        let _ = tx_c.send(pl).await;
                                        return;
                                    }
                                }
                            }
                            mirrors.report_failure(&m);
                        }
                        _ => mirrors.report_failure(&m),
                    }
                });
            }
            drop(tx);
            if let Some(pl) = rx.recv().await {
                return Ok(pl);
            }
        }
        Err(anyhow!("Không tải được danh sách phát (playlist)."))
    }

    pub async fn fetch_suggestions(&self, query: &str) -> Vec<String> {
        let q = query.trim();
        if q.is_empty() {
            return Vec::new();
        }
        let url = format!(
            "https://suggestqueries.google.com/complete/search?client=firefox&ds=yt&hl=vi&q={}",
            urlencoding(q)
        );
        let Ok(resp) = self.client.get(&url).header(USER_AGENT, UA_WEB).timeout(Duration::from_secs(5)).send().await else {
            return Vec::new();
        };
        let Ok(body) = resp.text().await else {
            return Vec::new();
        };
        parsers::parse_suggestions(&body)
    }

    pub async fn resolve_video_details(&self, video_id: &str, force_mirror: bool) -> Result<VideoDetails> {
        let (vd, cookie, bot_blocked) = self.snapshot_auth();
        let mut status = String::new();
        let mut reason = String::new();
        let mut all_streams: Vec<StreamOption> = Vec::new();
        let mut meta: Option<VideoItem> = None;
        let mut desc = String::new();
        let mut source_used = String::new();

        if !force_mirror && !bot_blocked {
            let payload = json!({
                "context": {
                    "client": {
                        "clientName": "ANDROID_VR",
                        "clientVersion": "1.61.48",
                        "deviceMake": "Oculus",
                        "deviceModel": "Quest 3",
                        "osName": "Android",
                        "osVersion": "12L",
                        "androidSdkVersion": 32,
                        "hl": "vi",
                        "gl": "VN",
                        "visitorData": vd
                    }
                },
                "videoId": video_id,
                "contentCheckOk": true,
                "racyCheckOk": true
            });
            if let Ok(text) = self.post_innertube("/youtubei/v1/player?prettyPrint=false", &payload, UA_VR, !cookie.is_empty(), 5).await {
                if let Ok((st, rsn, streams, m, d)) = parsers::parse_innertube_player(&text, UA_VR, "InnerTube-VR") {
                    status = st;
                    reason = rsn;
                    if status == "LOGIN_REQUIRED" && cookie.is_empty() {
                        self.mark_bot_blocked();
                    }
                    if m.is_some() {
                        meta = m;
                    }
                    if !d.is_empty() {
                        desc = d;
                    }
                    if !streams.is_empty() {
                        all_streams.extend(streams);
                        source_used = "InnerTube-VR".to_string();
                    }
                }
            }
        }

        // Try IOS HLS only if VR wasn't bot-blocked
        if all_streams.is_empty() && !force_mirror && !bot_blocked && !(status == "LOGIN_REQUIRED" && cookie.is_empty()) {
            let payload = json!({
                "context": {
                    "client": {
                        "clientName": "IOS",
                        "clientVersion": "20.10.4",
                        "deviceMake": "Apple",
                        "deviceModel": "iPhone16,2",
                        "osName": "iPhone",
                        "osVersion": "18.3.2.22D82",
                        "hl": "vi",
                        "gl": "VN",
                        "visitorData": vd
                    }
                },
                "videoId": video_id,
                "contentCheckOk": true,
                "racyCheckOk": true
            });
            if let Ok(text) = self.post_innertube("/youtubei/v1/player?prettyPrint=false", &payload, UA_IOS, !cookie.is_empty(), 5).await {
                if let Ok((st, rsn, streams, m, d)) = parsers::parse_innertube_player(&text, UA_IOS, "InnerTube-IOS") {
                    if status.is_empty() {
                        status = st;
                        reason = rsn;
                    }
                    if meta.is_none() {
                        meta = m;
                    }
                    if desc.is_empty() {
                        desc = d;
                    }
                    if !streams.is_empty() {
                        all_streams.extend(streams);
                        source_used = "InnerTube-IOS".to_string();
                    }
                }
            }
        }

        // Pre-flight verify InnerTube-VR/IOS streams: on clean residential IPs they often return 403 (no PO-Token)
        if !all_streams.is_empty() {
            let probe_cand = all_streams
                .iter()
                .find(|s| !s.is_hls && !s.is_audio_only && !s.is_adaptive_pair())
                .or_else(|| all_streams.iter().find(|s| !s.is_hls));
            if let Some(cand) = probe_cand {
                let reachable = crate::stream_proxy::probe_media_url(
                    &self.client,
                    &cand.url,
                    &cand.user_agent,
                )
                .await;
                if !reachable {
                    self.mark_bot_blocked();
                    all_streams.clear();
                    source_used.clear();
                }
            }
        }

        // Parallel race top verified Invidious mirrors (bypasses LOGIN_REQUIRED and PO-Token 403 cleanly!)
        if all_streams.is_empty() {
            self.mirrors.refresh_async(self.client.clone());
            if let Some(mut inv) = self.race_invidious_video(video_id).await {
                if inv.video.title.is_empty() {
                    if let Some(m) = meta {
                        inv.video = m;
                    }
                }
                if inv.description.is_empty() && !desc.is_empty() {
                    inv.description = desc;
                }
                return Ok(inv);
            }
        }

        // Piped fallback
        if all_streams.is_empty() {
            for m in self.mirrors.get_piped_mirrors() {
                let url = format!("{m}/streams/{video_id}");
                if let Ok(resp) = self.client.get(&url).header(USER_AGENT, UA_WEB).timeout(Duration::from_secs(6)).send().await {
                    if resp.status().is_success() {
                        if let Ok(body) = resp.text().await {
                            if let Ok(pd) = parsers::parse_piped_streams(&body, video_id, "Piped") {
                                if !pd.streams.is_empty() {
                                    self.mirrors.report_success(&m);
                                    return Ok(pd);
                                }
                            }
                        }
                    }
                }
                self.mirrors.report_failure(&m);
            }
        }

        let item = meta.unwrap_or_else(|| VideoItem {
            id: video_id.to_string(),
            title: video_id.to_string(),
            channel: String::new(),
            channel_id: String::new(),
            views_text: String::new(),
            published_text: String::new(),
            duration_text: String::new(),
            thumbnail_url: format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg"),
            channel_avatar_url: String::new(),
            is_live: false,
        });
        let ok = !all_streams.is_empty();
        Ok(VideoDetails {
            video: item,
            description: desc,
            subscriber_count: String::new(),
            streams: all_streams,
            related_videos: Vec::new(),
            playability_status: if ok { "OK".to_string() } else if !status.is_empty() { status } else { "UNPLAYABLE".to_string() },
            playability_reason: if ok { String::new() } else { reason },
            source_used: if source_used.is_empty() { "None".to_string() } else { source_used },
            selected_stream_index: 0,
        })
    }

    async fn race_invidious_video(&self, video_id: &str) -> Option<VideoDetails> {
        let invs = self.mirrors.get_invidious_mirrors();
        if invs.is_empty() {
            return None;
        }
        // Wave 1 (first 5 mirrors), then Wave 2 (next 5 mirrors) if needed
        let mut waves: Vec<Vec<String>> = Vec::new();
        let w1_end = RACE_COUNT.min(invs.len());
        waves.push(invs[..w1_end].to_vec());
        if invs.len() > w1_end {
            let w2_end = (w1_end + RACE_COUNT).min(invs.len());
            waves.push(invs[w1_end..w2_end].to_vec());
        }

        let mut adaptive_or_audio_fallback: Option<VideoDetails> = None;
        for wave in waves {
            let n = wave.len();
            if n == 0 {
                continue;
            }
            let (tx, mut rx) = mpsc::channel::<(bool, VideoDetails)>(n);
            for m in wave {
                let client = self.client.clone();
                let mirrors = self.mirrors.clone();
                let tx_c = tx.clone();
                let vid = video_id.to_string();
                let url = format!("{m}/api/v1/videos/{vid}");
                tokio::spawn(async move {
                    match client.get(&url).header(USER_AGENT, UA_WEB).timeout(Duration::from_secs(8)).send().await {
                        Ok(resp) if resp.status().is_success() => {
                            if let Ok(body) = resp.text().await {
                                if let Ok(mut d) = parsers::parse_invidious_video(&body, &vid, &m, "Invidious") {
                                    if !d.streams.is_empty() {
                                        let host = url::Url::parse(&m)
                                            .ok()
                                            .and_then(|u| u.host_str().map(str::to_string))
                                            .unwrap_or_else(|| m.clone());
                                        d.source_used = format!("Invidious ({host})");
                                        let probe_cand = d
                                            .streams
                                            .iter()
                                            .find(|s| {
                                                !s.is_audio_only
                                                    && !s.is_hls
                                                    && !s.is_adaptive_pair()
                                                    && s.source.contains("-Proxy")
                                            })
                                            .or_else(|| d.streams.iter().find(|s| s.source.contains("-Proxy")))
                                            .or_else(|| d.streams.first());
                                        let ok_media = match probe_cand {
                                            Some(c) => {
                                                crate::stream_proxy::probe_media_url(
                                                    &client,
                                                    &c.url,
                                                    &c.user_agent,
                                                )
                                                .await
                                            }
                                            None => false,
                                        };
                                        if ok_media {
                                            let has_prog = d
                                                .streams
                                                .iter()
                                                .any(|s| !s.is_audio_only && !s.is_hls && !s.is_adaptive_pair());
                                            mirrors.report_success(&m);
                                            let _ = tx_c.send((has_prog, d)).await;
                                            return;
                                        }
                                    }
                                }
                            }
                            mirrors.report_failure(&m);
                        }
                        _ => mirrors.report_failure(&m),
                    }
                });
            }
            drop(tx);
            while let Some((has_prog, d)) = rx.recv().await {
                if has_prog {
                    return Some(d);
                }
                if adaptive_or_audio_fallback.is_none() {
                    adaptive_or_audio_fallback = Some(d);
                }
            }
            if adaptive_or_audio_fallback.is_some() {
                return adaptive_or_audio_fallback;
            }
        }
        None
    }

    pub async fn fetch_next_details(&self, video_id: &str) -> Option<(String, String, Vec<VideoItem>)> {
        let (vd, _, _) = self.snapshot_auth();
        let payload = json!({
            "context": build_web_context(&vd),
            "videoId": video_id
        });
        let text = self.post_innertube("/youtubei/v1/next?prettyPrint=false", &payload, UA_WEB, true, 7).await.ok()?;
        parsers::parse_innertube_next(&text).ok()
    }

    pub async fn fetch_account_profile(&self) -> Option<AccountProfile> {
        let (vd, cookie, _) = self.snapshot_auth();
        if cookie.is_empty() {
            return None;
        }
        let payload = json!({
            "context": build_web_context(&vd),
            "deviceTheme": "DEVICE_THEME_SUPPORTED",
            "userInterfaceTheme": "USER_INTERFACE_THEME_DARK"
        });
        let text = self
            .post_innertube("/youtubei/v1/account/account_menu?prettyPrint=false", &payload, UA_WEB, true, 8)
            .await
            .ok()?;
        parsers::parse_account_menu(&text)
    }

    pub async fn verify_account_cookie(&self, raw_cookie: &str) -> bool {
        let prev = self.snapshot_auth().1;
        self.set_auth_cookie(raw_cookie);
        let (vd, _, _) = self.snapshot_auth();
        let payload = json!({
            "context": build_web_context(&vd),
            "browseId": "FEhistory"
        });
        let res = self
            .post_innertube("/youtubei/v1/browse?prettyPrint=false", &payload, UA_WEB, true, 9)
            .await
            .map(|t| t.contains("browseId") && !t.contains("Sign in to keep track"))
            .unwrap_or(false);
        self.set_auth_cookie(&prev);
        res
    }

    async fn post_innertube(
        &self,
        path: &str,
        payload: &serde_json::Value,
        ua: &str,
        use_cookie: bool,
        timeout_sec: u64,
    ) -> Result<String> {
        let (vd, cookie, _) = self.snapshot_auth();
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        if let Ok(v) = HeaderValue::from_str(ua) {
            headers.insert(USER_AGENT, v);
        }
        if !vd.is_empty() {
            if let Ok(v) = HeaderValue::from_str(&vd) {
                headers.insert("X-Goog-Visitor-Id", v);
            }
        }
        if use_cookie && !cookie.is_empty() {
            auth::apply_cookie_headers(&mut headers, &cookie);
        }
        let resp = self
            .client
            .post(format!("{YT_BASE}{path}"))
            .headers(headers)
            .json(payload)
            .timeout(Duration::from_secs(timeout_sec))
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(anyhow!("InnerTube HTTP {}", resp.status()));
        }
        Ok(resp.text().await?)
    }
}

fn build_web_context(visitor_data: &str) -> serde_json::Value {
    let mut client = json!({
        "clientName": "WEB",
        "clientVersion": "2.20250101.00.00",
        "hl": "vi",
        "gl": "VN"
    });
    if !visitor_data.is_empty() {
        client["visitorData"] = json!(visitor_data);
    }
    json!({ "client": client })
}

const WHOLESOME_HOME_POOL: [[&str; 3]; 5] = [
    [
        "kiến thức thú vị khoa học giáo dục",
        "phim hoạt hình doraemon tiếng việt",
        "nhạc acoustic chill việt nam",
    ],
    [
        "khám phá khoa học thiên nhiên thuyết minh",
        "phim hoạt hình ngắn vui nhộn gia đình",
        "nhạc nhẹ thư giãn piano guitar",
    ],
    [
        "lịch sử thế giới thú vị dễ hiểu",
        "hoạt hình ghibli anime hay nhất",
        "MV nhạc trẻ việt nam nhẹ nhàng",
    ],
    [
        "kỹ năng sống học tiếng anh giao tiếp",
        "hoạt hình thiếu nhi cổ tích việt nam",
        "nhạc không lời tập trung làm việc",
    ],
    [
        "vũ trụ khoa học công nghệ khám phá",
        "phim hoạt hình 3d vui nhộn",
        "nhạc bolero trữ tình acoustic",
    ],
];

const HOME_BLOCKED_TERMS: &[&str] = &[
    "kinh dị",
    "kinh di",
    "ma ám",
    "ma am",
    "ám ảnh",
    "am anh",
    "rùng rợn",
    "rung ron",
    "ác quỷ",
    "xác chết",
    "máu me",
    "giang hồ",
    "giang ho",
    "đâm chém",
    "đánh nhau",
    "bạo lực",
    "bao luc",
    "bóc phốt",
    "boc phot",
    "chửi nhau",
    "scandal",
    "cờ bạc",
    "tài xỉu",
    "cá độ",
    "18+",
    "khiêu dâm",
    "horror",
    "creepy",
    "creepypasta",
    "gore",
    "scary",
    "haunted",
    "ghost story",
    "murder",
    "jumpscare",
    "paranormal",
];

pub fn is_clean_home_video(v: &VideoItem) -> bool {
    if v.id.trim().is_empty() || v.is_live || v.duration_text.trim().is_empty() || v.duration_text == "LIVE" {
        return false;
    }
    let haystack = format!("{} {}", v.title, v.channel).to_lowercase();
    !HOME_BLOCKED_TERMS.iter().any(|term| haystack.contains(term))
}

pub fn select_home_queries(habit_seeds: &[String], page: usize) -> (Vec<String>, usize) {
    let p = page.max(1);
    let pool_idx = (p - 1) % WHOLESOME_HOME_POOL.len();
    if habit_seeds.is_empty() {
        let inv_page = ((p - 1) / WHOLESOME_HOME_POOL.len()) + 1;
        return (
            WHOLESOME_HOME_POOL[pool_idx].iter().map(|s| (*s).to_string()).collect(),
            inv_page,
        );
    }
    let n = habit_seeds.len();
    let i0 = (p - 1) % n;
    let i1 = (p - 1 + (n / 2).max(1)) % n;
    let mut out = vec![habit_seeds[i0].clone()];
    if n > 1 && i1 != i0 {
        out.push(habit_seeds[i1].clone());
    } else {
        out.push(WHOLESOME_HOME_POOL[pool_idx][0].to_string());
    }
    out.push(WHOLESOME_HOME_POOL[pool_idx][p % 3].to_string());
    let inv_page = ((p - 1) / n) + 1;
    (out, inv_page)
}

fn parse_page_token(cont: &str, prefix: &str) -> Option<usize> {
    cont.strip_prefix(prefix)?.trim().parse::<usize>().ok().filter(|n| *n >= 1)
}

fn interleave_dedup(lists: &[Vec<VideoItem>], limit: usize) -> Vec<VideoItem> {
    let mut items = Vec::with_capacity(limit);
    let mut seen = std::collections::HashSet::new();
    let max_len = lists.iter().map(|l| l.len()).max().unwrap_or(0);
    for i in 0..max_len {
        for l in lists {
            if let Some(v) = l.get(i) {
                if seen.insert(v.id.clone()) {
                    items.push(v.clone());
                    if items.len() >= limit {
                        return items;
                    }
                }
            }
        }
    }
    items
}

fn filter_playable_vods(items: Vec<VideoItem>) -> Vec<VideoItem> {
    items.into_iter().filter(is_clean_home_video).collect()
}

fn urlencoding(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_item(id: &str, title: &str, channel: &str, dur: &str, is_live: bool) -> VideoItem {
        VideoItem {
            id: id.into(),
            title: title.into(),
            channel: channel.into(),
            channel_id: String::new(),
            views_text: String::new(),
            published_text: String::new(),
            duration_text: dur.into(),
            thumbnail_url: String::new(),
            channel_avatar_url: String::new(),
            is_live,
        }
    }

    #[test]
    fn test_clean_home_filter() {
        assert!(is_clean_home_video(&mk_item("aaa11111111", "Khoa học vũ trụ thú vị", "EduVN", "12:00", false)));
        assert!(is_clean_home_video(&mk_item("bbb22222222", "Hoạt hình Doraemon tập mới", "POPS Kids", "20:00", false)));
        assert!(!is_clean_home_video(&mk_item("ccc33333333", "Truyện kinh dị ma ám", "HorrorTV", "15:00", false)));
        assert!(!is_clean_home_video(&mk_item("ddd44444444", "Giang hồ đánh nhau", "Drama", "08:00", false)));
        assert!(!is_clean_home_video(&mk_item("eee55555555", "Livestream nhạc chill", "DJ", "LIVE", true)));
        assert!(!is_clean_home_video(&mk_item("fff66666666", "Video không thời lượng", "X", "", false)));
    }

    #[test]
    fn test_home_query_selection() {
        let (q1, p1) = select_home_queries(&[], 1);
        assert_eq!(q1.len(), 3);
        assert_eq!(p1, 1);
        assert!(q1[0].contains("khoa học"));
        assert!(q1[1].contains("hoạt hình"));
        assert!(q1[2].contains("nhạc"));

        let (q2, _) = select_home_queries(&[], 2);
        assert_ne!(q1, q2);

        let (q6, p6) = select_home_queries(&[], 6);
        assert_eq!(q6, q1);
        assert_eq!(p6, 2);

        let seeds = vec!["rust programming".to_string(), "piano cover".to_string()];
        let (qh, ph) = select_home_queries(&seeds, 1);
        assert_eq!(qh[0], "rust programming");
        assert_eq!(ph, 1);
    }
}

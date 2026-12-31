use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoItem {
    pub id: String,
    pub title: String,
    pub channel: String,
    #[serde(default)]
    pub channel_id: String,
    #[serde(default)]
    pub views_text: String,
    #[serde(default)]
    pub published_text: String,
    #[serde(default)]
    pub duration_text: String,
    #[serde(default)]
    pub thumbnail_url: String,
    #[serde(default)]
    pub channel_avatar_url: String,
    #[serde(default)]
    pub is_live: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamOption {
    pub url: String,
    #[serde(default)]
    pub proxy_url: String,
    pub mime_type: String,
    pub quality_label: String,
    pub itag: i32,
    pub bitrate: i64,
    pub height: i32,
    pub is_audio_only: bool,
    pub is_hls: bool,
    #[serde(default)]
    pub user_agent: String,
    pub source: String,
    #[serde(default)]
    pub audio_url: String,
    #[serde(default)]
    pub audio_proxy_url: String,
    #[serde(default)]
    pub audio_mime_type: String,
    #[serde(default)]
    pub audio_itag: i32,
}

impl StreamOption {
    pub fn is_adaptive_pair(&self) -> bool {
        !self.is_audio_only && !self.audio_url.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoDetails {
    pub video: VideoItem,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub subscriber_count: String,
    pub streams: Vec<StreamOption>,
    #[serde(default)]
    pub related_videos: Vec<VideoItem>,
    pub playability_status: String,
    #[serde(default)]
    pub playability_reason: String,
    pub source_used: String,
    #[serde(default)]
    pub selected_stream_index: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeedPage {
    pub items: Vec<VideoItem>,
    #[serde(default)]
    pub continuation: String,
    #[serde(default)]
    pub visitor_data: String,
    pub source_used: String,
}

fn default_true() -> bool {
    true
}

fn default_lang() -> String {
    "vi".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub dark_theme: bool,
    pub default_quality: String,
    pub autoplay_next: bool,
    pub close_to_tray: bool,
    pub custom_mirror_url: String,
    #[serde(default)]
    pub download_dir: String,
    #[serde(default = "default_true")]
    pub group_by_playlist: bool,
    #[serde(default = "default_lang")]
    pub language: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            dark_theme: true,
            default_quality: "auto".to_string(),
            autoplay_next: true,
            close_to_tray: true,
            custom_mirror_url: String::new(),
            download_dir: String::new(),
            group_by_playlist: true,
            language: "vi".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadedMedia {
    pub id: String,
    pub video_id: String,
    pub title: String,
    #[serde(default)]
    pub channel: String,
    pub media_type: String,
    pub quality: String,
    #[serde(default)]
    pub playlist_name: String,
    pub file_path: String,
    pub size_bytes: i64,
    pub downloaded_at: i64,
    #[serde(default)]
    pub exists: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistResult {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub author: String,
    pub items: Vec<VideoItem>,
    pub source_used: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AccountProfile {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub handle: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub avatar_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountStatus {
    pub signed_in: bool,
    pub label: String,
    pub has_cookie: bool,
    pub oauth_client_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub handle: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub avatar_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubscribedChannel {
    pub channel_id: String,
    pub channel_name: String,
    #[serde(default)]
    pub avatar_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PlaybackSnapshot {
    #[serde(default)]
    pub video: Option<VideoItem>,
    #[serde(default)]
    pub position_sec: f64,
    #[serde(default)]
    pub playing: bool,
    #[serde(default)]
    pub audio_only: bool,
    #[serde(default)]
    pub quality: String,
    #[serde(default)]
    pub queue: Vec<VideoItem>,
}

pub fn format_duration(total_seconds: i64) -> String {
    if total_seconds <= 0 {
        return String::new();
    }
    let h = total_seconds / 3600;
    let m = (total_seconds % 3600) / 60;
    let s = total_seconds % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

pub fn format_views(count: i64) -> String {
    if count <= 0 {
        return String::new();
    }
    if count >= 1_000_000_000 {
        format!("{:.1}T lượt xem", (count as f64) / 1e9)
    } else if count >= 1_000_000 {
        format!("{:.1}Tr lượt xem", (count as f64) / 1e6)
    } else if count >= 1_000 {
        format!("{:.1}N lượt xem", (count as f64) / 1e3)
    } else {
        format!("{count} lượt xem")
    }
}

pub fn select_best_stream_index(
    streams: &[StreamOption],
    quality_pref: &str,
    audio_only: bool,
    prefer_proxy: bool,
) -> Option<usize> {
    if streams.is_empty() {
        return None;
    }
    let choose = |predicate: &dyn Fn(&StreamOption) -> bool| -> Option<usize> {
        let mut best_direct: Option<usize> = None;
        let mut best_proxy: Option<usize> = None;
        for (i, s) in streams.iter().enumerate() {
            if !predicate(s) {
                continue;
            }
            if s.source.contains("-Proxy") {
                if best_proxy.is_none() {
                    best_proxy = Some(i);
                }
            } else if best_direct.is_none() {
                best_direct = Some(i);
            }
        }
        if prefer_proxy {
            best_proxy.or(best_direct)
        } else {
            best_direct.or(best_proxy)
        }
    };

    let want_audio = audio_only || quality_pref.eq_ignore_ascii_case("audio");
    if want_audio {
        // Pick highest-bitrate audio (Opus 251 or M4A 140+)
        let mut best_idx: Option<usize> = None;
        let mut best_br: i64 = -1;
        for (i, s) in streams.iter().enumerate() {
            if !s.is_audio_only {
                continue;
            }
            let is_proxy = s.source.contains("-Proxy");
            let bonus: i64 = if is_proxy == prefer_proxy { 10_000 } else { 0 };
            let score = s.bitrate + bonus;
            if score > best_br {
                best_br = score;
                best_idx = Some(i);
            }
        }
        if best_idx.is_some() {
            return best_idx;
        }
    }

    if quality_pref.eq_ignore_ascii_case("1080p") {
        if let Some(i) = choose(&|s| !s.is_audio_only && !s.is_hls && s.height == 1080) {
            return Some(i);
        }
        if let Some(i) = choose(&|s| !s.is_audio_only && !s.is_hls && s.height == 720) {
            return Some(i);
        }
    }

    if quality_pref.eq_ignore_ascii_case("720p") || quality_pref.eq_ignore_ascii_case("auto") {
        if let Some(i) = choose(&|s| !s.is_audio_only && !s.is_hls && s.height == 720) {
            return Some(i);
        }
        if let Some(i) = choose(&|s| !s.is_audio_only && !s.is_hls && s.height == 480) {
            return Some(i);
        }
        if quality_pref.eq_ignore_ascii_case("720p") {
            if let Some(i) = choose(&|s| s.is_hls) {
                return Some(i);
            }
        }
    }

    if quality_pref.eq_ignore_ascii_case("480p") {
        if let Some(i) = choose(&|s| !s.is_audio_only && !s.is_hls && s.height == 480) {
            return Some(i);
        }
    }

    if let Some(i) = choose(&|s| !s.is_audio_only && !s.is_hls && !s.is_adaptive_pair() && s.itag == 18) {
        return Some(i);
    }
    if let Some(i) = choose(&|s| !s.is_audio_only && !s.is_hls && s.mime_type.contains("mp4")) {
        return Some(i);
    }
    if let Some(i) = choose(&|s| s.is_hls) {
        return Some(i);
    }
    if !want_audio {
        return streams.iter().position(|s| !s.is_audio_only).or(Some(0));
    }
    Some(0)
}

/// Picks the best untried fallback stream when the active stream fails to open/decode.
pub fn select_fallback_stream_index(
    streams: &[StreamOption],
    tried: &std::collections::HashSet<usize>,
    audio_only: bool,
) -> Option<usize> {
    if audio_only {
        let mut best: Option<usize> = None;
        let mut best_score: i64 = -1;
        for (i, s) in streams.iter().enumerate() {
            if tried.contains(&i) || !s.is_audio_only {
                continue;
            }
            let bonus: i64 = if s.source.contains("-Proxy") { 10_000 } else { 0 };
            let score = s.bitrate + bonus;
            if score > best_score {
                best_score = score;
                best = Some(i);
            }
        }
        return best;
    }

    // Video fallback priority: Proxy progressive MP4 -> Direct progressive MP4 -> Proxy adaptive -> Any video -> HLS
    let tiers: &[&dyn Fn(&StreamOption) -> bool] = &[
        &|s| !s.is_audio_only && !s.is_hls && !s.is_adaptive_pair() && s.source.contains("-Proxy"),
        &|s| !s.is_audio_only && !s.is_hls && !s.is_adaptive_pair(),
        &|s| !s.is_audio_only && !s.is_hls && s.source.contains("-Proxy"),
        &|s| !s.is_audio_only && !s.is_hls,
        &|s| !s.is_audio_only && s.is_hls,
    ];
    for pred in tiers {
        if let Some(idx) = streams.iter().enumerate().position(|(i, s)| !tried.contains(&i) && pred(s)) {
            return Some(idx);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn mk_stream(itag: i32, h: i32, br: i64, audio: bool, source: &str, audio_url: &str) -> StreamOption {
        StreamOption {
            url: format!("https://example.com/{itag}"),
            proxy_url: String::new(),
            mime_type: if audio { "audio/mp4".to_string() } else { "video/mp4".to_string() },
            quality_label: if audio { "Audio".to_string() } else { format!("{h}p") },
            itag,
            bitrate: br,
            height: h,
            is_audio_only: audio,
            is_hls: false,
            user_agent: String::new(),
            source: source.to_string(),
            audio_url: audio_url.to_string(),
            audio_proxy_url: String::new(),
            audio_mime_type: if audio_url.is_empty() { String::new() } else { "audio/mp4".to_string() },
            audio_itag: if audio_url.is_empty() { 0 } else { 140 },
        }
    }

    #[test]
    fn test_select_video_never_returns_audio_when_video_exists() {
        let streams = vec![
            mk_stream(140, 0, 128_000, true, "Invidious", ""),
            mk_stream(18, 360, 500_000, false, "Invidious-Proxy", ""),
        ];
        // Even if preference string is "audio", explicit audio_only=false with non-audio pref never returns audio.
        assert_eq!(select_best_stream_index(&streams, "720p", false, true), Some(1));
        assert_eq!(select_best_stream_index(&streams, "1080p", false, false), Some(1));
        // Only audio streams? Falls back cleanly.
        let only_audio = vec![mk_stream(140, 0, 128_000, true, "Invidious", "")];
        assert_eq!(select_best_stream_index(&only_audio, "720p", false, false), Some(0));
    }

    #[test]
    fn test_select_fallback_stream_skips_tried_and_prefers_proxy_progressive() {
        let streams = vec![
            mk_stream(136, 720, 1_400_000, false, "Invidious", "https://example.com/a140"),
            mk_stream(18, 360, 500_000, false, "Invidious", ""),
            mk_stream(18, 360, 500_000, false, "Invidious-Proxy", ""),
            mk_stream(140, 0, 128_000, true, "Invidious-Proxy", ""),
        ];
        let mut tried = HashSet::new();
        tried.insert(0);
        // Should pick proxy progressive (idx 2) first, never audio (idx 3)
        assert_eq!(select_fallback_stream_index(&streams, &tried, false), Some(2));
        tried.insert(2);
        assert_eq!(select_fallback_stream_index(&streams, &tried, false), Some(1));
        tried.insert(1);
        assert_eq!(select_fallback_stream_index(&streams, &tried, false), None);
        // Audio fallback picks audio (idx 3)
        assert_eq!(select_fallback_stream_index(&streams, &HashSet::new(), true), Some(3));
    }
}

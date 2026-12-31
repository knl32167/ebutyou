use crate::models::{format_duration, format_views, AccountProfile, FeedPage, PlaylistResult, StreamOption, VideoDetails, VideoItem};
use anyhow::Result;
use serde_json::Value;
use std::collections::HashSet;

const DEFAULT_UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/128.0.0.0 Safari/537.36";

pub fn parse_innertube_feed(json_str: &str, source_label: &str) -> Result<FeedPage> {
    let root: Value = serde_json::from_str(json_str)?;
    let visitor_data = root
        .pointer("/responseContext/visitorData")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    let mut cont = String::new();
    walk_feed_node(&root, &mut items, &mut seen, &mut cont, 0);
    Ok(FeedPage {
        items,
        continuation: cont,
        visitor_data,
        source_used: source_label.to_string(),
    })
}

pub fn parse_innertube_player(json_str: &str, ua: &str, source: &str) -> Result<(String, String, Vec<StreamOption>, Option<VideoItem>, String)> {
    let root: Value = serde_json::from_str(json_str)?;
    let status = root
        .pointer("/playabilityStatus/status")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let reason = root
        .pointer("/playabilityStatus/reason")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();

    let mut streams = Vec::new();
    let mut has_progressive = false;
    if let Some(formats) = root.pointer("/streamingData/formats").and_then(|v| v.as_array()) {
        for f in formats {
            if let Some(s) = parse_it_format(f, false, ua, source) {
                streams.push(s);
                has_progressive = true;
            }
        }
    }
    if let Some(adaptive) = root.pointer("/streamingData/adaptiveFormats").and_then(|v| v.as_array()) {
        let mut best_m4a_url = String::new();
        let mut best_m4a_itag = 0i32;
        let mut best_m4a_br = -1i64;
        for f in adaptive {
            let mime = f.get("mimeType").and_then(|v| v.as_str()).unwrap_or_default().to_ascii_lowercase();
            if mime.starts_with("audio/") {
                if let Some(s) = parse_it_format(f, true, ua, source) {
                    if mime.contains("audio/mp4") {
                        let better = best_m4a_itag == 0
                            || (s.itag == 140 && best_m4a_itag != 140)
                            || (best_m4a_itag != 140 && s.bitrate > best_m4a_br);
                        if better {
                            best_m4a_url = s.url.clone();
                            best_m4a_itag = s.itag;
                            best_m4a_br = s.bitrate;
                        }
                    }
                    streams.push(s);
                }
            }
        }
        if !best_m4a_url.is_empty() {
            let mut seen_h = HashSet::new();
            for f in adaptive {
                let mime = f.get("mimeType").and_then(|v| v.as_str()).unwrap_or_default().to_ascii_lowercase();
                if !mime.starts_with("video/mp4") || !mime.contains("avc1") {
                    continue;
                }
                let url = f.get("url").and_then(|v| v.as_str()).unwrap_or_default();
                let height = f.get("height").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                if url.is_empty() || height <= 0 || height > 1080 {
                    continue;
                }
                if has_progressive && height <= 360 {
                    continue;
                }
                if !seen_h.insert(height) {
                    continue;
                }
                streams.push(StreamOption {
                    url: url.to_string(),
                    proxy_url: String::new(),
                    mime_type: "video/mp4".to_string(),
                    quality_label: format!("{height}p"),
                    itag: parse_i32_field(f.get("itag")),
                    bitrate: parse_i64_field(f.get("bitrate").or_else(|| f.get("averageBitrate"))),
                    height,
                    is_audio_only: false,
                    is_hls: false,
                    user_agent: ua.to_string(),
                    source: source.to_string(),
                    audio_url: best_m4a_url.clone(),
                    audio_proxy_url: String::new(),
                    audio_mime_type: "audio/mp4".to_string(),
                    audio_itag: best_m4a_itag,
                });
            }
        }
    }
    if let Some(hls) = root.pointer("/streamingData/hlsManifestUrl").and_then(|v| v.as_str()) {
        if !hls.is_empty() {
            streams.push(StreamOption {
                url: hls.to_string(),
                proxy_url: String::new(),
                mime_type: "application/vnd.apple.mpegurl".to_string(),
                quality_label: "720p".to_string(),
                itag: 95,
                bitrate: 0,
                height: 720,
                is_audio_only: false,
                is_hls: true,
                user_agent: ua.to_string(),
                source: source.to_string(),
                audio_url: String::new(),
                audio_proxy_url: String::new(),
                audio_mime_type: String::new(),
                audio_itag: 0,
            });
        }
    }

    let desc = root
        .pointer("/videoDetails/shortDescription")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();

    let meta = root.get("videoDetails").and_then(|vd| {
        let id = vd.get("videoId").and_then(|v| v.as_str())?;
        let title = vd.get("title").and_then(|v| v.as_str()).unwrap_or_default();
        let author = vd.get("author").and_then(|v| v.as_str()).unwrap_or_default();
        let channel_id = vd.get("channelId").and_then(|v| v.as_str()).unwrap_or_default();
        let views = vd
            .get("viewCount")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<i64>().ok())
            .map(format_views)
            .unwrap_or_default();
        let len_sec = vd
            .get("lengthSeconds")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<i64>().ok())
            .or_else(|| vd.get("lengthSeconds").and_then(|v| v.as_i64()))
            .unwrap_or(0);
        let is_live = vd.get("isLiveContent").and_then(|v| v.as_bool()).unwrap_or(false) && len_sec == 0;
        let dur = if is_live { "LIVE".to_string() } else { format_duration(len_sec) };
        let thumb = pick_last_thumb(vd.get("thumbnail"))
            .unwrap_or_else(|| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"));
        Some(VideoItem {
            id: id.to_string(),
            title: title.to_string(),
            channel: author.to_string(),
            channel_id: channel_id.to_string(),
            views_text: views,
            published_text: String::new(),
            duration_text: dur,
            thumbnail_url: thumb,
            channel_avatar_url: String::new(),
            is_live,
        })
    });

    Ok((status, reason, streams, meta, desc))
}

pub fn parse_innertube_next(json_str: &str) -> Result<(String, String, Vec<VideoItem>)> {
    let root: Value = serde_json::from_str(json_str)?;
    let mut desc = String::new();
    let mut sub = String::new();
    let mut related = Vec::new();
    let mut seen = HashSet::new();
    walk_next_node(&root, &mut desc, &mut sub, &mut related, &mut seen, 0);
    Ok((desc, sub, related))
}

pub fn parse_invidious_video(json_str: &str, video_id: &str, mirror_base: &str, source_label: &str) -> Result<VideoDetails> {
    let j: Value = serde_json::from_str(json_str)?;
    let id = j
        .get("videoId")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(video_id);
    let base = mirror_base.trim().trim_end_matches('/');

    let title = j.get("title").and_then(|v| v.as_str()).unwrap_or_default().to_string();
    let author = j.get("author").and_then(|v| v.as_str()).unwrap_or_default().to_string();
    let author_id = j.get("authorId").and_then(|v| v.as_str()).unwrap_or_default().to_string();
    let views = j.get("viewCount").and_then(|v| v.as_i64()).unwrap_or(0);
    let pub_text = j.get("publishedText").and_then(|v| v.as_str()).unwrap_or_default().to_string();
    let len_sec = j.get("lengthSeconds").and_then(|v| v.as_i64()).unwrap_or(0);
    let has_hls = j
        .get("hlsUrl")
        .and_then(|v| v.as_str())
        .map(|s| !s.is_empty() && s != "null")
        .unwrap_or(false);
    let is_live = j.get("liveNow").and_then(|v| v.as_bool()).unwrap_or(false) || (len_sec == 0 && has_hls);
    let dur = if is_live { "LIVE".to_string() } else { format_duration(len_sec) };
    let thumb = pick_best_thumb_arr(j.get("videoThumbnails").and_then(|v| v.as_array()), id);
    let avatar = pick_avatar_thumb_arr(j.get("authorThumbnails").and_then(|v| v.as_array())).unwrap_or_default();
    let desc = j.get("description").and_then(|v| v.as_str()).unwrap_or_default().to_string();
    let sub_count = j.get("subCountText").and_then(|v| v.as_str()).unwrap_or_default().to_string();

    let mut streams = Vec::new();
    let mut has_progressive = false;
    if let Some(fs) = j.get("formatStreams").and_then(|v| v.as_array()) {
        for f in fs {
            let url = f.get("url").and_then(|v| v.as_str()).unwrap_or_default();
            let itag = parse_i32_field(f.get("itag"));
            let mime = strip_mime(f.get("type").and_then(|v| v.as_str()).unwrap_or("video/mp4"));
            let q = f
                .get("qualityLabel")
                .or_else(|| f.get("resolution"))
                .and_then(|v| v.as_str())
                .unwrap_or("360p")
                .to_string();
            let mut height = parse_height(&q);
            if height == 0 && itag == 18 {
                height = 360;
            }
            let bitrate = parse_i64_field(f.get("bitrate"));
            if !url.is_empty() {
                streams.push(StreamOption {
                    url: url.to_string(),
                    proxy_url: String::new(),
                    mime_type: mime.clone(),
                    quality_label: q.clone(),
                    itag,
                    bitrate,
                    height,
                    is_audio_only: false,
                    is_hls: false,
                    user_agent: DEFAULT_UA.to_string(),
                    source: source_label.to_string(),
                    audio_url: String::new(),
                    audio_proxy_url: String::new(),
                    audio_mime_type: String::new(),
                    audio_itag: 0,
                });
                has_progressive = true;
            }
            if !base.is_empty() && itag > 0 {
                streams.push(StreamOption {
                    url: format!("{base}/latest_version?id={id}&itag={itag}&local=true"),
                    proxy_url: String::new(),
                    mime_type: mime,
                    quality_label: q,
                    itag,
                    bitrate,
                    height,
                    is_audio_only: false,
                    is_hls: false,
                    user_agent: DEFAULT_UA.to_string(),
                    source: format!("{source_label}-Proxy"),
                    audio_url: String::new(),
                    audio_proxy_url: String::new(),
                    audio_mime_type: String::new(),
                    audio_itag: 0,
                });
                has_progressive = true;
            }
        }
    }

    // Skip broken single-segment adaptive DASH pairs (bytes 0-/*) on live streams; keep formatStreams + hlsUrl
    if !is_live {
        if let Some(afs) = j.get("adaptiveFormats").and_then(|v| v.as_array()) {
        // Pass A: ALL audio streams (M4A + Opus WebM) & pick best companion M4A
        let mut best_m4a_direct = String::new();
        let mut best_m4a_proxy = String::new();
        let mut best_m4a_itag = 0i32;
        let mut best_m4a_br = -1i64;
        for f in afs {
            let ty = f.get("type").and_then(|v| v.as_str()).unwrap_or_default().to_ascii_lowercase();
            let is_m4a = ty.contains("audio/mp4");
            let is_opus = ty.contains("audio/webm") && (ty.contains("opus") || !ty.contains("vorbis"));
            if !is_m4a && !is_opus {
                continue;
            }
            let url = f.get("url").and_then(|v| v.as_str()).unwrap_or_default();
            let itag = parse_i32_field(f.get("itag"));
            let bitrate = parse_i64_field(f.get("bitrate"));
            let mime = if is_m4a { "audio/mp4" } else { "audio/webm" };
            let label = if is_m4a { "Audio M4A" } else { "Audio Opus" };
            let prox_url = if !base.is_empty() && itag > 0 {
                format!("{base}/latest_version?id={id}&itag={itag}&local=true")
            } else {
                String::new()
            };
            if !url.is_empty() {
                streams.push(StreamOption {
                    url: url.to_string(),
                    proxy_url: String::new(),
                    mime_type: mime.to_string(),
                    quality_label: label.to_string(),
                    itag,
                    bitrate,
                    height: 0,
                    is_audio_only: true,
                    is_hls: false,
                    user_agent: DEFAULT_UA.to_string(),
                    source: source_label.to_string(),
                    audio_url: String::new(),
                    audio_proxy_url: String::new(),
                    audio_mime_type: String::new(),
                    audio_itag: 0,
                });
            }
            if !prox_url.is_empty() {
                streams.push(StreamOption {
                    url: prox_url.clone(),
                    proxy_url: String::new(),
                    mime_type: mime.to_string(),
                    quality_label: label.to_string(),
                    itag,
                    bitrate,
                    height: 0,
                    is_audio_only: true,
                    is_hls: false,
                    user_agent: DEFAULT_UA.to_string(),
                    source: format!("{source_label}-Proxy"),
                    audio_url: String::new(),
                    audio_proxy_url: String::new(),
                    audio_mime_type: String::new(),
                    audio_itag: 0,
                });
            }
            if is_m4a {
                let better = best_m4a_itag == 0
                    || (itag == 140 && best_m4a_itag != 140)
                    || (best_m4a_itag != 140 && bitrate > best_m4a_br);
                if better {
                    best_m4a_direct = if !url.is_empty() { url.to_string() } else { prox_url.clone() };
                    best_m4a_proxy = if !prox_url.is_empty() { prox_url } else { url.to_string() };
                    best_m4a_itag = itag;
                    best_m4a_br = bitrate;
                }
            }
        }

        // Pass B: Adaptive H.264 MP4 Video (1080p/720p/480p, skip AV1/VP9) paired with M4A audio
        if !best_m4a_direct.is_empty() || !best_m4a_proxy.is_empty() {
            let mut seen_h = HashSet::new();
            for f in afs {
                let ty = f.get("type").and_then(|v| v.as_str()).unwrap_or_default().to_ascii_lowercase();
                if !ty.contains("video/mp4") || !ty.contains("avc1") {
                    continue;
                }
                let q = f
                    .get("qualityLabel")
                    .or_else(|| f.get("resolution"))
                    .and_then(|v| v.as_str())
                    .unwrap_or_default();
                let height = parse_height(q);
                if height <= 0 || height > 1080 {
                    continue;
                }
                if has_progressive && height <= 360 {
                    continue;
                }
                if !seen_h.insert(height) {
                    continue;
                }
                let url = f.get("url").and_then(|v| v.as_str()).unwrap_or_default();
                let itag = parse_i32_field(f.get("itag"));
                let bitrate = parse_i64_field(f.get("bitrate"));
                let label = format!("{height}p");
                if !url.is_empty() && !best_m4a_direct.is_empty() {
                    streams.push(StreamOption {
                        url: url.to_string(),
                        proxy_url: String::new(),
                        mime_type: "video/mp4".to_string(),
                        quality_label: label.clone(),
                        itag,
                        bitrate,
                        height,
                        is_audio_only: false,
                        is_hls: false,
                        user_agent: DEFAULT_UA.to_string(),
                        source: source_label.to_string(),
                        audio_url: best_m4a_direct.clone(),
                        audio_proxy_url: String::new(),
                        audio_mime_type: "audio/mp4".to_string(),
                        audio_itag: best_m4a_itag,
                    });
                }
                if !base.is_empty() && itag > 0 && !best_m4a_proxy.is_empty() {
                    streams.push(StreamOption {
                        url: format!("{base}/latest_version?id={id}&itag={itag}&local=true"),
                        proxy_url: String::new(),
                        mime_type: "video/mp4".to_string(),
                        quality_label: label,
                        itag,
                        bitrate,
                        height,
                        is_audio_only: false,
                        is_hls: false,
                        user_agent: DEFAULT_UA.to_string(),
                        source: format!("{source_label}-Proxy"),
                        audio_url: best_m4a_proxy.clone(),
                        audio_proxy_url: String::new(),
                        audio_mime_type: "audio/mp4".to_string(),
                        audio_itag: best_m4a_itag,
                    });
                }
            }
        }
    }
    }

    if let Some(hls) = j.get("hlsUrl").and_then(|v| v.as_str()) {
        if !hls.is_empty() && hls != "null" {
            streams.push(StreamOption {
                url: hls.to_string(),
                proxy_url: String::new(),
                mime_type: "application/vnd.apple.mpegurl".to_string(),
                quality_label: "720p".to_string(),
                itag: 95,
                bitrate: 0,
                height: 720,
                is_audio_only: false,
                is_hls: true,
                user_agent: DEFAULT_UA.to_string(),
                source: source_label.to_string(),
                audio_url: String::new(),
                audio_proxy_url: String::new(),
                audio_mime_type: String::new(),
                audio_itag: 0,
            });
        }
    }

    let related = j
        .get("recommendedVideos")
        .and_then(|v| v.as_array())
        .map(|a| parse_invidious_array(a))
        .unwrap_or_default();

    let ok = !streams.is_empty();
    Ok(VideoDetails {
        video: VideoItem {
            id: id.to_string(),
            title,
            channel: author,
            channel_id: author_id,
            views_text: format_views(views),
            published_text: pub_text,
            duration_text: dur,
            thumbnail_url: thumb,
            channel_avatar_url: avatar,
            is_live,
        },
        description: desc,
        subscriber_count: sub_count,
        streams,
        related_videos: related,
        playability_status: if ok { "OK" } else { "UNPLAYABLE" }.to_string(),
        playability_reason: if ok { "" } else { "Không có luồng phát từ mirror" }.to_string(),
        source_used: source_label.to_string(),
        selected_stream_index: 0,
    })
}

#[allow(dead_code)]
pub fn extract_playlist_id(input: &str) -> Option<String> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }
    if let Some(pos) = s.find("list=") {
        let rest = &s[pos + 5..];
        let id: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        if id.len() >= 10 {
            return Some(id);
        }
    }
    let clean = s.trim();
    if (clean.starts_with("PL") || clean.starts_with("OLAK") || clean.starts_with("UU") || clean.starts_with("RD"))
        && clean.len() >= 12
        && clean.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Some(clean.to_string());
    }
    None
}

pub fn parse_invidious_playlist(json_str: &str, list_id: &str, source_label: &str) -> Result<PlaylistResult> {
    let j: Value = serde_json::from_str(json_str)?;
    let id = j
        .get("playlistId")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(list_id)
        .to_string();
    let title = j.get("title").and_then(|v| v.as_str()).unwrap_or(&id).to_string();
    let author = j.get("author").and_then(|v| v.as_str()).unwrap_or_default().to_string();
    let items = j
        .get("videos")
        .and_then(|v| v.as_array())
        .map(|a| parse_invidious_array(a))
        .unwrap_or_default();
    Ok(PlaylistResult {
        id,
        title,
        author,
        items,
        source_used: source_label.to_string(),
    })
}

pub fn parse_invidious_list(json_str: &str, source_label: &str) -> Result<FeedPage> {
    let arr: Vec<Value> = serde_json::from_str(json_str)?;
    Ok(FeedPage {
        items: parse_invidious_array(&arr),
        continuation: String::new(),
        visitor_data: String::new(),
        source_used: source_label.to_string(),
    })
}

pub fn parse_piped_search(json_str: &str, source_label: &str) -> Result<FeedPage> {
    let root: Value = serde_json::from_str(json_str)?;
    let items = root
        .get("items")
        .and_then(|v| v.as_array())
        .map(|a| parse_piped_items(a))
        .unwrap_or_default();
    let cont = root
        .get("nextpage")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    Ok(FeedPage {
        items,
        continuation: cont,
        visitor_data: String::new(),
        source_used: source_label.to_string(),
    })
}

pub fn parse_piped_trending(json_str: &str, source_label: &str) -> Result<FeedPage> {
    let arr: Vec<Value> = serde_json::from_str(json_str)?;
    Ok(FeedPage {
        items: parse_piped_items(&arr),
        continuation: String::new(),
        visitor_data: String::new(),
        source_used: source_label.to_string(),
    })
}

pub fn parse_piped_streams(json_str: &str, video_id: &str, source_label: &str) -> Result<VideoDetails> {
    let j: Value = serde_json::from_str(json_str)?;
    let mut streams = Vec::new();
    let mut has_progressive = false;
    let mut best_m4a_url = String::new();
    let mut best_m4a_itag = 0i32;
    let mut best_m4a_br = -1i64;
    if let Some(as_) = j.get("audioStreams").and_then(|v| v.as_array()) {
        for s in as_ {
            let url = s.get("url").and_then(|v| v.as_str()).unwrap_or_default();
            let mime = s.get("mimeType").and_then(|v| v.as_str()).unwrap_or("audio/mp4").to_ascii_lowercase();
            let is_m4a = mime.contains("mp4") || mime.contains("aac") || mime.contains("m4a");
            let is_opus = mime.contains("opus") || mime.contains("webm");
            if !url.is_empty() && (is_m4a || is_opus) {
                let itag = parse_i32_field(s.get("itag")).max(if is_m4a { 140 } else { 251 });
                let bitrate = parse_i64_field(s.get("bitrate"));
                streams.push(StreamOption {
                    url: url.to_string(),
                    proxy_url: String::new(),
                    mime_type: if is_m4a { "audio/mp4" } else { "audio/webm" }.to_string(),
                    quality_label: if is_m4a { "Audio M4A" } else { "Audio Opus" }.to_string(),
                    itag,
                    bitrate,
                    height: 0,
                    is_audio_only: true,
                    is_hls: false,
                    user_agent: DEFAULT_UA.to_string(),
                    source: source_label.to_string(),
                    audio_url: String::new(),
                    audio_proxy_url: String::new(),
                    audio_mime_type: String::new(),
                    audio_itag: 0,
                });
                if is_m4a {
                    let better = best_m4a_itag == 0
                        || (itag == 140 && best_m4a_itag != 140)
                        || (best_m4a_itag != 140 && bitrate > best_m4a_br);
                    if better {
                        best_m4a_url = url.to_string();
                        best_m4a_itag = itag;
                        best_m4a_br = bitrate;
                    }
                }
            }
        }
    }
    if let Some(vs) = j.get("videoStreams").and_then(|v| v.as_array()) {
        for s in vs {
            if s.get("videoOnly").and_then(|v| v.as_bool()).unwrap_or(false) {
                continue;
            }
            let url = s.get("url").and_then(|v| v.as_str()).unwrap_or_default();
            if url.is_empty() {
                continue;
            }
            let mime = s.get("mimeType").and_then(|v| v.as_str()).unwrap_or("video/mp4");
            let q = s.get("quality").and_then(|v| v.as_str()).unwrap_or("360p");
            let is_hls = mime.contains("mpegurl") || q.to_ascii_uppercase().contains("HLS");
            if !is_hls {
                has_progressive = true;
            }
            streams.push(StreamOption {
                url: url.to_string(),
                proxy_url: String::new(),
                mime_type: mime.to_string(),
                quality_label: q.to_string(),
                itag: parse_i32_field(s.get("itag")).max(18),
                bitrate: parse_i64_field(s.get("bitrate")),
                height: parse_height(q),
                is_audio_only: false,
                is_hls,
                user_agent: DEFAULT_UA.to_string(),
                source: source_label.to_string(),
                audio_url: String::new(),
                audio_proxy_url: String::new(),
                audio_mime_type: String::new(),
                audio_itag: 0,
            });
        }
        if !best_m4a_url.is_empty() {
            let mut seen_h = HashSet::new();
            for s in vs {
                if !s.get("videoOnly").and_then(|v| v.as_bool()).unwrap_or(false) {
                    continue;
                }
                let url = s.get("url").and_then(|v| v.as_str()).unwrap_or_default();
                let mime = s.get("mimeType").and_then(|v| v.as_str()).unwrap_or_default().to_ascii_lowercase();
                let codec = s.get("codec").and_then(|v| v.as_str()).unwrap_or_default().to_ascii_lowercase();
                if url.is_empty() || !mime.contains("video/mp4") || (!codec.is_empty() && !codec.contains("avc1")) {
                    continue;
                }
                let q = s.get("quality").and_then(|v| v.as_str()).unwrap_or_default();
                let height = parse_height(q);
                if height <= 0 || height > 1080 || (has_progressive && height <= 360) || !seen_h.insert(height) {
                    continue;
                }
                streams.push(StreamOption {
                    url: url.to_string(),
                    proxy_url: String::new(),
                    mime_type: "video/mp4".to_string(),
                    quality_label: format!("{height}p"),
                    itag: parse_i32_field(s.get("itag")),
                    bitrate: parse_i64_field(s.get("bitrate")),
                    height,
                    is_audio_only: false,
                    is_hls: false,
                    user_agent: DEFAULT_UA.to_string(),
                    source: source_label.to_string(),
                    audio_url: best_m4a_url.clone(),
                    audio_proxy_url: String::new(),
                    audio_mime_type: "audio/mp4".to_string(),
                    audio_itag: best_m4a_itag,
                });
            }
        }
    }
    let related = j
        .get("relatedStreams")
        .and_then(|v| v.as_array())
        .map(|a| parse_piped_items(a))
        .unwrap_or_default();
    let dur = j.get("duration").and_then(|v| v.as_i64()).unwrap_or(0);
    let ok = !streams.is_empty();
    Ok(VideoDetails {
        video: VideoItem {
            id: video_id.to_string(),
            title: j.get("title").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
            channel: j.get("uploader").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
            channel_id: String::new(),
            views_text: format_views(j.get("views").and_then(|v| v.as_i64()).unwrap_or(0)),
            published_text: j.get("uploadDate").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
            duration_text: format_duration(dur),
            thumbnail_url: j
                .get("thumbnailUrl")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")),
            channel_avatar_url: j.get("uploaderAvatar").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
            is_live: j.get("livestream").and_then(|v| v.as_bool()).unwrap_or(false),
        },
        description: j.get("description").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
        subscriber_count: String::new(),
        streams,
        related_videos: related,
        playability_status: if ok { "OK" } else { "UNPLAYABLE" }.to_string(),
        playability_reason: String::new(),
        source_used: source_label.to_string(),
        selected_stream_index: 0,
    })
}

pub fn parse_suggestions(json_str: &str) -> Vec<String> {
    let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(json_str) else {
        return Vec::new();
    };
    arr.get(1)
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn parse_it_format(f: &Value, is_audio: bool, ua: &str, source: &str) -> Option<StreamOption> {
    let url = f.get("url").and_then(|v| v.as_str())?;
    if url.is_empty() {
        return None;
    }
    let mime = strip_mime(f.get("mimeType").and_then(|v| v.as_str()).unwrap_or("video/mp4"));
    let q = f
        .get("qualityLabel")
        .or_else(|| f.get("audioQuality"))
        .and_then(|v| v.as_str())
        .unwrap_or(if is_audio { "Audio" } else { "360p" })
        .to_string();
    Some(StreamOption {
        url: url.to_string(),
        proxy_url: String::new(),
        mime_type: mime,
        quality_label: q,
        itag: parse_i32_field(f.get("itag")),
        bitrate: parse_i64_field(f.get("bitrate").or_else(|| f.get("averageBitrate"))),
        height: f.get("height").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
        is_audio_only: is_audio,
        is_hls: false,
        user_agent: ua.to_string(),
        source: source.to_string(),
        audio_url: String::new(),
        audio_proxy_url: String::new(),
        audio_mime_type: String::new(),
        audio_itag: 0,
    })
}

fn walk_feed_node(node: &Value, items: &mut Vec<VideoItem>, seen: &mut HashSet<String>, cont: &mut String, depth: usize) {
    if depth > 22 {
        return;
    }
    match node {
        Value::Object(map) => {
            for key in ["videoRenderer", "compactVideoRenderer", "gridVideoRenderer"] {
                if let Some(vr) = map.get(key) {
                    if let Some(vi) = parse_video_renderer(vr) {
                        if seen.insert(vi.id.clone()) {
                            items.push(vi);
                        }
                    }
                    return;
                }
            }
            if let Some(vm) = map.get("lockupViewModel") {
                if let Some(vi) = parse_lockup_vm(vm) {
                    if seen.insert(vi.id.clone()) {
                        items.push(vi);
                    }
                }
                return;
            }
            if cont.is_empty() {
                if let Some(tok) = map
                    .get("continuationCommand")
                    .and_then(|v| v.get("token"))
                    .and_then(|v| v.as_str())
                {
                    if tok.len() > 10 {
                        *cont = tok.to_string();
                    }
                }
            }
            for (k, v) in map {
                if k == "trackingParams" || k == "responseContext" {
                    continue;
                }
                walk_feed_node(v, items, seen, cont, depth + 1);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                walk_feed_node(v, items, seen, cont, depth + 1);
            }
        }
        _ => {}
    }
}

fn walk_next_node(node: &Value, desc: &mut String, sub: &mut String, related: &mut Vec<VideoItem>, seen: &mut HashSet<String>, depth: usize) {
    if depth > 24 {
        return;
    }
    match node {
        Value::Object(map) => {
            if let Some(sec) = map.get("videoSecondaryInfoRenderer") {
                if desc.is_empty() {
                    *desc = read_text(sec.get("attributedDescription"));
                    if desc.is_empty() {
                        *desc = read_text(sec.get("description"));
                    }
                }
                if sub.is_empty() {
                    if let Some(vor) = sec.pointer("/owner/videoOwnerRenderer") {
                        *sub = read_text(vor.get("subscriberCountText"));
                    }
                }
            }
            if let Some(vr) = map.get("compactVideoRenderer") {
                if let Some(vi) = parse_video_renderer(vr) {
                    if seen.insert(vi.id.clone()) {
                        related.push(vi);
                    }
                }
                return;
            }
            if let Some(vm) = map.get("lockupViewModel") {
                if let Some(vi) = parse_lockup_vm(vm) {
                    if seen.insert(vi.id.clone()) {
                        related.push(vi);
                    }
                }
                return;
            }
            for (k, v) in map {
                if k == "trackingParams" || k == "responseContext" {
                    continue;
                }
                walk_next_node(v, desc, sub, related, seen, depth + 1);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                walk_next_node(v, desc, sub, related, seen, depth + 1);
            }
        }
        _ => {}
    }
}

fn parse_video_renderer(vr: &Value) -> Option<VideoItem> {
    let id = vr.get("videoId").and_then(|v| v.as_str())?;
    if id.len() != 11 {
        return None;
    }
    let title = read_text(vr.get("title"));
    if title.is_empty() {
        return None;
    }
    let mut channel = read_text(vr.get("ownerText"));
    if channel.is_empty() {
        channel = read_text(vr.get("longBylineText"));
    }
    if channel.is_empty() {
        channel = read_text(vr.get("shortBylineText"));
    }
    let mut views = read_text(vr.get("shortViewCountText"));
    if views.is_empty() {
        views = read_text(vr.get("viewCountText"));
    }
    let pub_text = read_text(vr.get("publishedTimeText"));
    let mut dur = read_text(vr.get("lengthText"));
    let is_live = dur.is_empty()
        && vr.get("badges").map(|b| b.to_string().contains("LIVE")).unwrap_or(false);
    if is_live && dur.is_empty() {
        dur = "LIVE".to_string();
    }
    let thumb = vr
        .get("thumbnail")
        .and_then(|t| t.get("thumbnails"))
        .and_then(|v| v.as_array())
        .map(|a| pick_best_thumb_arr(Some(a), id))
        .unwrap_or_else(|| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"));
    let avatar = vr
        .pointer("/channelThumbnailSupportedRenderers/channelThumbnailWithLinkRenderer/thumbnail/thumbnails")
        .and_then(|v| v.as_array())
        .and_then(|a| pick_avatar_thumb_arr(Some(a)))
        .or_else(|| {
            vr.pointer("/channelThumbnail/thumbnails")
                .and_then(|v| v.as_array())
                .and_then(|a| pick_avatar_thumb_arr(Some(a)))
        })
        .or_else(|| {
            vr.pointer("/avatar/decoratedAvatarViewModel/avatar/avatarViewModel/image/sources")
                .and_then(|v| v.as_array())
                .and_then(|a| pick_avatar_thumb_arr(Some(a)))
        })
        .unwrap_or_default();

    Some(VideoItem {
        id: id.to_string(),
        title,
        channel,
        channel_id: String::new(),
        views_text: views,
        published_text: pub_text,
        duration_text: dur,
        thumbnail_url: thumb,
        channel_avatar_url: avatar,
        is_live,
    })
}

fn parse_lockup_vm(vm: &Value) -> Option<VideoItem> {
    let ct = vm.get("contentType").and_then(|v| v.as_str()).unwrap_or_default();
    if !ct.is_empty() && !ct.contains("VIDEO") {
        return None;
    }
    let id = vm.get("contentId").and_then(|v| v.as_str())?;
    if id.len() != 11 {
        return None;
    }
    let title = read_text(vm.pointer("/metadata/lockupMetadataViewModel/title"));
    if title.is_empty() {
        return None;
    }
    let mut channel = String::new();
    let mut views = String::new();
    let mut pub_text = String::new();
    if let Some(rows) = vm
        .pointer("/metadata/lockupMetadataViewModel/metadata/contentMetadataViewModel/metadataRows")
        .and_then(|v| v.as_array())
    {
        if let Some(p0) = rows.first().and_then(|r| r.get("metadataParts")).and_then(|v| v.as_array()) {
            channel = read_text(p0.first().and_then(|p| p.get("text")));
        }
        if let Some(p1) = rows.get(1).and_then(|r| r.get("metadataParts")).and_then(|v| v.as_array()) {
            views = read_text(p1.first().and_then(|p| p.get("text")));
            pub_text = read_text(p1.get(1).and_then(|p| p.get("text")));
        }
    }
    let avatar = vm
        .pointer("/metadata/lockupMetadataViewModel/image/decoratedAvatarViewModel/avatar/avatarViewModel/image/sources")
        .and_then(|v| v.as_array())
        .and_then(|a| pick_avatar_thumb_arr(Some(a)))
        .unwrap_or_default();
    Some(VideoItem {
        id: id.to_string(),
        title,
        channel,
        channel_id: String::new(),
        views_text: views,
        published_text: pub_text,
        duration_text: String::new(),
        thumbnail_url: format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"),
        channel_avatar_url: avatar,
        is_live: false,
    })
}

fn parse_invidious_array(arr: &[Value]) -> Vec<VideoItem> {
    let mut out = Vec::new();
    for o in arr {
        let ty = o.get("type").and_then(|v| v.as_str()).unwrap_or("video");
        if !ty.is_empty() && ty != "video" {
            continue;
        }
        let id = o.get("videoId").and_then(|v| v.as_str()).unwrap_or_default();
        if id.len() != 11 {
            continue;
        }
        let title = o.get("title").and_then(|v| v.as_str()).unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let views = o.get("viewCount").and_then(|v| v.as_i64()).unwrap_or(0);
        let views_text = o
            .get("viewCountText")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format_views(views));
        let len_sec = o.get("lengthSeconds").and_then(|v| v.as_i64()).unwrap_or(0);
        // Active livestreams on Invidious trending often report liveNow=false with lengthSeconds=0
        let is_live = o.get("liveNow").and_then(|v| v.as_bool()).unwrap_or(false) || len_sec == 0;
        let dur = if is_live { "LIVE".to_string() } else { format_duration(len_sec) };
        let thumb = pick_best_thumb_arr(o.get("videoThumbnails").and_then(|v| v.as_array()), id);
        let avatar = pick_avatar_thumb_arr(o.get("authorThumbnails").and_then(|v| v.as_array())).unwrap_or_default();
        out.push(VideoItem {
            id: id.to_string(),
            title: title.to_string(),
            channel: o.get("author").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
            channel_id: o.get("authorId").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
            views_text,
            published_text: o.get("publishedText").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
            duration_text: dur,
            thumbnail_url: thumb,
            channel_avatar_url: avatar,
            is_live,
        });
    }
    out
}

fn parse_piped_items(arr: &[Value]) -> Vec<VideoItem> {
    let mut out = Vec::new();
    for o in arr {
        let ty = o.get("type").and_then(|v| v.as_str()).unwrap_or("stream");
        if ty != "stream" {
            continue;
        }
        let url = o.get("url").and_then(|v| v.as_str()).unwrap_or_default();
        let id = extract_id_from_url(url);
        if id.len() != 11 {
            continue;
        }
        let dur_sec = o.get("duration").and_then(|v| v.as_i64()).unwrap_or(0);
        let is_live = dur_sec < 0 || o.get("livestream").and_then(|v| v.as_bool()).unwrap_or(false);
        out.push(VideoItem {
            id: id.clone(),
            title: o.get("title").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
            channel: o.get("uploaderName").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
            channel_id: String::new(),
            views_text: format_views(o.get("views").and_then(|v| v.as_i64()).unwrap_or(0)),
            published_text: o.get("uploadedDate").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
            duration_text: if is_live { "LIVE".to_string() } else { format_duration(dur_sec) },
            thumbnail_url: o
                .get("thumbnail")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg")),
            channel_avatar_url: o.get("uploaderAvatar").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
            is_live,
        });
    }
    out
}

pub fn extract_id_from_url(url: &str) -> String {
    if let Some(i) = url.find("v=") {
        if url.len() >= i + 13 {
            return url[i + 2..i + 13].to_string();
        }
    }
    if let Some(i) = url.find("youtu.be/") {
        if url.len() >= i + 20 {
            return url[i + 9..i + 20].to_string();
        }
    }
    if url.trim().len() == 11 {
        return url.trim().to_string();
    }
    String::new()
}

fn read_text(opt: Option<&Value>) -> String {
    let Some(obj) = opt else { return String::new() };
    if let Some(s) = obj.get("simpleText").and_then(|v| v.as_str()) {
        return s.to_string();
    }
    if let Some(s) = obj.get("content").and_then(|v| v.as_str()) {
        return s.to_string();
    }
    if let Some(runs) = obj.get("runs").and_then(|v| v.as_array()) {
        let mut out = String::new();
        for r in runs {
            if let Some(t) = r.get("text").and_then(|v| v.as_str()) {
                out.push_str(t);
            }
        }
        return out;
    }
    String::new()
}

fn pick_best_thumb_arr(opt: Option<&Vec<Value>>, video_id: &str) -> String {
    // Always prefer reliable Google CDN i.ytimg.com instead of flaky/blocked Invidious mirror /vi/ URLs
    if video_id.len() == 11 {
        return format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg");
    }
    if let Some(arr) = opt {
        for t in arr {
            let mut u = t.get("url").and_then(|v| v.as_str()).unwrap_or_default().to_string();
            if u.starts_with("//") {
                u = format!("https:{u}");
            }
            if u.contains("i.ytimg.com") || u.contains("ytimg.com") {
                return u;
            }
        }
    }
    String::new()
}

fn pick_last_thumb(opt: Option<&Value>) -> Option<String> {
    pick_last_thumb_arr(opt.and_then(|v| v.get("thumbnails")).and_then(|v| v.as_array()))
}

fn pick_avatar_thumb_arr(opt: Option<&Vec<Value>>) -> Option<String> {
    let arr = opt?;
    let mut best: Option<String> = None;
    for t in arr {
        let mut u = t.get("url").and_then(|v| v.as_str()).unwrap_or_default().to_string();
        if u.starts_with("//") {
            u = format!("https:{u}");
        }
        if !u.starts_with("http") {
            continue;
        }
        let w = t.get("width").and_then(|v| v.as_i64()).unwrap_or(0);
        if (72..=180).contains(&w) {
            return Some(u);
        }
        best = Some(u);
    }
    best
}

fn pick_last_thumb_arr(opt: Option<&Vec<Value>>) -> Option<String> {
    let last = opt?.last()?;
    let mut u = last.get("url").and_then(|v| v.as_str())?.to_string();
    if u.starts_with("//") {
        u = format!("https:{u}");
    }
    if u.contains("yt3.ggpht.com")
        || u.contains("yt3.googleusercontent.com")
        || u.contains("lh3.googleusercontent.com")
        || u.contains("i.ytimg.com")
    {
        Some(u)
    } else {
        None
    }
}

fn strip_mime(s: &str) -> String {
    s.split(';').next().unwrap_or(s).trim().to_string()
}

fn parse_i32_field(opt: Option<&Value>) -> i32 {
    opt.and_then(|v| v.as_i64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())))
        .unwrap_or(0) as i32
}

fn parse_i64_field(opt: Option<&Value>) -> i64 {
    opt.and_then(|v| v.as_i64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())))
        .unwrap_or(0)
}

fn parse_height(q: &str) -> i32 {
    let mut d = String::new();
    for ch in q.chars() {
        if ch.is_ascii_digit() {
            d.push(ch);
        } else if !d.is_empty() {
            break;
        }
    }
    d.parse().unwrap_or(0)
}

fn walk_account_header(node: &Value, depth: usize) -> Option<AccountProfile> {
    if depth > 14 {
        return None;
    }
    match node {
        Value::Object(map) => {
            if let Some(hdr) = map.get("activeAccountHeaderRenderer") {
                let name = read_text(hdr.get("accountName")).trim().to_string();
                let handle = read_text(hdr.get("channelHandle")).trim().to_string();
                let email = read_text(hdr.get("email")).trim().to_string();
                let avatar_url = hdr
                    .get("accountPhoto")
                    .and_then(|v| v.get("thumbnails"))
                    .and_then(|v| v.as_array())
                    .and_then(|arr| arr.last())
                    .and_then(|t| t.get("url"))
                    .and_then(|u| u.as_str())
                    .map(|u| {
                        if u.starts_with("//") {
                            format!("https:{u}")
                        } else {
                            u.to_string()
                        }
                    })
                    .unwrap_or_default();
                if !name.is_empty() || !handle.is_empty() || !email.is_empty() {
                    return Some(AccountProfile {
                        name,
                        handle,
                        email,
                        avatar_url,
                    });
                }
            }
            for (_, v) in map {
                if let Some(found) = walk_account_header(v, depth + 1) {
                    return Some(found);
                }
            }
        }
        Value::Array(arr) => {
            for item in arr {
                if let Some(found) = walk_account_header(item, depth + 1) {
                    return Some(found);
                }
            }
        }
        _ => {}
    }
    None
}

pub fn parse_account_menu(json_str: &str) -> Option<AccountProfile> {
    let root: Value = serde_json::from_str(json_str).ok()?;
    walk_account_header(&root, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_account_menu() {
        let sample = r#"{"actions":[{"openPopupAction":{"popup":{"multiPageMenuRenderer":{"header":{"activeAccountHeaderRenderer":{"accountName":{"simpleText":"Nguyễn Kiên"},"channelHandle":{"runs":[{"text":"@nguyenkien"}]},"email":{"simpleText":"kien@example.com"},"accountPhoto":{"thumbnails":[{"url":"//yt3.ggpht.com/s48/photo.jpg"},{"url":"//yt3.ggpht.com/s88/photo.jpg"}]}}}}}}}]}"#;
        let p = parse_account_menu(sample).unwrap();
        assert_eq!(p.name, "Nguyễn Kiên");
        assert_eq!(p.handle, "@nguyenkien");
        assert_eq!(p.email, "kien@example.com");
        assert_eq!(p.avatar_url, "https://yt3.ggpht.com/s88/photo.jpg");
    }

    #[test]
    fn test_invidious_and_suggestions_parsers() {
        let sample = r#"{"videoId":"60ItHLz5WEA","title":"Alan Walker - Faded","author":"Alan Walker","authorThumbnails":[{"url":"https://yt3.ggpht.com/av100","width":100}],"viewCount":3700000000,"lengthSeconds":213,"formatStreams":[{"url":"https://rr1/v18","itag":"18","type":"video/mp4; codecs=\"avc1\"","qualityLabel":"360p","bitrate":"500000"}],"adaptiveFormats":[{"url":"https://rr1/a140","itag":"140","type":"audio/mp4","bitrate":"128000"}],"recommendedVideos":[{"type":"video","videoId":"abcdefghijk","title":"Next","author":"C","authorThumbnails":[{"url":"https://yt3.ggpht.com/av100","width":100}],"lengthSeconds":180}]}"#;
        let d = parse_invidious_video(sample, "60ItHLz5WEA", "http://you.dwyu.tw/", "Invidious").unwrap();
        assert_eq!(d.playability_status, "OK");
        assert_eq!(d.video.duration_text, "3:33");
        assert_eq!(d.video.channel_avatar_url, "https://yt3.ggpht.com/av100");
        assert_eq!(d.streams.len(), 4);
        assert!(d.streams[1].url.contains("local=true"));
        assert_eq!(d.related_videos.len(), 1);
        assert_eq!(d.related_videos[0].channel_avatar_url, "https://yt3.ggpht.com/av100");

        let sug = parse_suggestions(r#"["sơn tùng",["sơn tùng m-tp","sơn tùng live"]]"#);
        assert_eq!(sug.len(), 2);
        assert_eq!(sug[0], "sơn tùng m-tp");

        let hd = r#"{"videoId":"nfWlot6h_JM","title":"Shake It Off","author":"Taylor Swift","lengthSeconds":242,"formatStreams":[{"url":"https://gv/360","itag":"18","type":"video/mp4; codecs=\"avc1\"","qualityLabel":"360p","bitrate":"500000"}],"adaptiveFormats":[{"url":"https://gv/m4a","itag":"140","type":"audio/mp4; codecs=\"mp4a.40.2\"","bitrate":"130517"},{"url":"https://gv/opus","itag":"251","type":"audio/webm; codecs=\"opus\"","bitrate":"135800"},{"url":"https://gv/480","itag":"135","type":"video/mp4; codecs=\"avc1.4D401E\"","qualityLabel":"480p","bitrate":"983000"},{"url":"https://gv/720","itag":"136","type":"video/mp4; codecs=\"avc1.4D401F\"","qualityLabel":"720p","bitrate":"1407000"},{"url":"https://gv/1080","itag":"137","type":"video/mp4; codecs=\"avc1.640028\"","qualityLabel":"1080p","bitrate":"4334000"},{"url":"https://gv/av1","itag":"399","type":"video/mp4; codecs=\"av01.0.08M.08\"","qualityLabel":"1080p","bitrate":"2200000"}]}"#;
        let dh = parse_invidious_video(hd, "nfWlot6h_JM", "http://you.dwyu.tw/", "Invidious").unwrap();
        assert!(dh.streams.iter().any(|s| s.is_adaptive_pair() && s.height == 1080 && s.itag == 137 && s.audio_itag == 140));
        assert!(dh.streams.iter().any(|s| s.is_adaptive_pair() && s.height == 720 && s.audio_itag == 140));
        assert!(dh.streams.iter().any(|s| s.is_adaptive_pair() && s.height == 480));
        assert!(dh.streams.iter().any(|s| s.is_audio_only && s.itag == 251));
    }

    #[test]
    fn test_playlist_extract_and_parse() {
        assert_eq!(
            extract_playlist_id("https://www.youtube.com/playlist?list=PL1234567890ABCDEF").as_deref(),
            Some("PL1234567890ABCDEF")
        );
        assert_eq!(
            extract_playlist_id("https://youtu.be/60ItHLz5WEA?list=OLAK5uy_abc123456").as_deref(),
            Some("OLAK5uy_abc123456")
        );
        assert_eq!(
            extract_playlist_id("PL_ABCDEF1234567").as_deref(),
            Some("PL_ABCDEF1234567")
        );
        assert_eq!(extract_playlist_id("lạc trôi sơn tùng"), None);

        let pl_json = r#"{"playlistId":"PL1234567890","title":"Tay Du Ky 1986","author":"CCTV","videos":[{"type":"video","videoId":"60ItHLz5WEA","title":"Tap 1","author":"CCTV","lengthSeconds":2700}]}"#;
        let pl = parse_invidious_playlist(pl_json, "PL1234567890", "Invidious").unwrap();
        assert_eq!(pl.title, "Tay Du Ky 1986");
        assert_eq!(pl.items.len(), 1);
        assert_eq!(pl.items[0].duration_text, "45:00");
    }
}

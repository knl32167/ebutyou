use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use reqwest::header::{ACCEPT_ENCODING, RANGE, USER_AGENT};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use url::Url;

const MAX_TOKENS: usize = 256;

#[derive(Clone)]
struct StreamEntry {
    target_url: String,
    fallback_url: String,
    user_agent: String,
    content_type: String,
    is_hls: bool,
}

pub fn is_valid_media_head(content_type: &str, bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return false;
    }
    let ct = content_type.trim().to_ascii_lowercase();
    if ct.starts_with("text/html") || ct.starts_with("text/plain") || ct.starts_with("application/json") {
        return false;
    }
    let trimmed = bytes.iter().copied().skip_while(|b| b.is_ascii_whitespace()).take(8).collect::<Vec<u8>>();
    if trimmed.starts_with(b"<html")
        || trimmed.starts_with(b"<!doc")
        || trimmed.starts_with(b"<!DOC")
        || trimmed.starts_with(b"{\"err")
    {
        return false;
    }
    // MP4 / M4A / fMP4 signature
    if bytes.len() >= 8 && &bytes[4..8] == b"ftyp" {
        return true;
    }
    // WebM / Matroska / Opus EBML header
    if bytes.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        return true;
    }
    // HLS playlist
    if trimmed.starts_with(b"#EXTM3U") {
        return true;
    }
    // Reject gzip-encoded payloads mistakenly sent as video/mp4 (e.g. Cloudflare error pages)
    if bytes.starts_with(&[0x1F, 0x8B]) && (ct.starts_with("video/") || ct.starts_with("audio/")) {
        return false;
    }
    ct.starts_with("video/") || ct.starts_with("audio/")
}

pub fn cap_open_range(range_hdr: Option<&str>) -> Option<String> {
    let raw = range_hdr?.trim();
    if !raw.starts_with("bytes=") {
        return Some(raw.to_string());
    }
    let spec = &raw[6..];
    let Some(start_str) = spec.strip_suffix('-') else {
        return Some(raw.to_string());
    };
    let start = start_str.trim().parse::<u64>().ok()?;
    // Cap open-ended Range requests to 2 MB chunks to bypass YouTube stream throttling
    let end = start.saturating_add(2_097_151);
    Some(format!("bytes={start}-{end}"))
}

pub fn normalize_range_status(
    has_range_request: bool,
    status: StatusCode,
    has_content_range: bool,
) -> StatusCode {
    if has_range_request && status == StatusCode::OK && has_content_range {
        StatusCode::PARTIAL_CONTENT
    } else {
        status
    }
}

pub async fn probe_media_url(client: &reqwest::Client, target_url: &str, user_agent: &str) -> bool {
    let mut req = client
        .get(target_url)
        .header(RANGE, "bytes=0-1023")
        .header(ACCEPT_ENCODING, "identity");
    if !user_agent.is_empty() {
        req = req.header(USER_AGENT, user_agent);
    }
    let Ok(Ok(mut resp)) = tokio::time::timeout(Duration::from_secs(5), req.send()).await else {
        return false;
    };
    let status = resp.status();
    if status.as_u16() >= 400 {
        return false;
    }
    let ct = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(4);
    let mut buf = Vec::with_capacity(1024);
    while buf.len() < 16 {
        let rem = deadline.saturating_duration_since(tokio::time::Instant::now());
        if rem.is_zero() {
            break;
        }
        match tokio::time::timeout(rem, resp.chunk()).await {
            Ok(Ok(Some(chunk))) => {
                if !chunk.is_empty() {
                    let take = chunk.len().min(1024 - buf.len());
                    buf.extend_from_slice(&chunk[..take]);
                    if buf.len() >= 16 {
                        break;
                    }
                }
            }
            _ => break,
        }
    }
    is_valid_media_head(&ct, &buf)
}

fn is_bad_upstream_response(resp: &reqwest::Response, is_hls: bool) -> bool {
    if resp.status().as_u16() >= 400 {
        return true;
    }
    if is_hls {
        return false;
    }
    let ct = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    ct.starts_with("text/html") || ct.starts_with("application/json")
}

fn host_of(url: &str) -> String {
    Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_else(|| "unknown".to_string())
}

#[derive(Clone)]
pub struct StreamProxy {
    client: reqwest::Client,
    entries: Arc<Mutex<HashMap<String, StreamEntry>>>,
    order: Arc<Mutex<Vec<String>>>,
    seq: Arc<AtomicU64>,
    prefer_proxy: Arc<AtomicBool>,
    last_error: Arc<Mutex<String>>,
}

impl StreamProxy {
    pub fn new(client: reqwest::Client) -> Self {
        Self {
            client,
            entries: Arc::new(Mutex::new(HashMap::new())),
            order: Arc::new(Mutex::new(Vec::new())),
            seq: Arc::new(AtomicU64::new(1)),
            prefer_proxy: Arc::new(AtomicBool::new(false)),
            last_error: Arc::new(Mutex::new(String::new())),
        }
    }

    pub fn record_error(&self, msg: String) {
        if let Ok(mut e) = self.last_error.lock() {
            *e = msg;
        }
    }

    pub fn last_error(&self) -> String {
        self.last_error.lock().map(|e| e.clone()).unwrap_or_default()
    }

    pub fn prefers_proxy(&self) -> bool {
        self.prefer_proxy.load(Ordering::Relaxed)
    }

    pub fn set_prefers_proxy(&self, val: bool) {
        self.prefer_proxy.store(val, Ordering::Relaxed);
    }

    #[allow(dead_code)]
    pub fn register(&self, target_url: &str, user_agent: &str, content_type: &str, is_hls: bool) -> String {
        self.register_with_fallback(target_url, "", user_agent, content_type, is_hls)
    }

    pub fn register_with_fallback(
        &self,
        target_url: &str,
        fallback_url: &str,
        user_agent: &str,
        content_type: &str,
        is_hls: bool,
    ) -> String {
        let id = self.seq.fetch_add(1, Ordering::Relaxed);
        let token = format!("s{id}");
        if let (Ok(mut map), Ok(mut ord)) = (self.entries.lock(), self.order.lock()) {
            map.insert(
                token.clone(),
                StreamEntry {
                    target_url: target_url.to_string(),
                    fallback_url: fallback_url.to_string(),
                    user_agent: user_agent.to_string(),
                    content_type: content_type.to_string(),
                    is_hls,
                },
            );
            ord.push(token.clone());
            while ord.len() > MAX_TOKENS {
                let oldest = ord.remove(0);
                map.remove(&oldest);
            }
        }
        format!("/api/stream/{token}")
    }

    pub async fn probe_reachable(&self, target_url: &str, user_agent: &str) -> bool {
        probe_media_url(&self.client, target_url, user_agent).await
    }

    async fn send_upstream_headers(
        &self,
        url: &str,
        ua: &str,
        is_hls: bool,
        range_hdr: Option<&str>,
    ) -> Result<reqwest::Response, String> {
        let mut req = self.client.get(url).header(ACCEPT_ENCODING, "identity");
        if !ua.is_empty() {
            req = req.header(USER_AGENT, ua);
        }
        if !is_hls {
            if let Some(rs) = range_hdr {
                req = req.header(RANGE, rs);
            }
        }
        // Timeout applies ONLY to connect + response headers, NEVER killing long streaming bodies!
        match tokio::time::timeout(Duration::from_secs(15), req.send()).await {
            Ok(Ok(r)) => Ok(r),
            Ok(Err(e)) => Err(e.to_string()),
            Err(_) => Err("Upstream header timeout".to_string()),
        }
    }

    pub async fn handle_stream(&self, token: &str, req_headers: &HeaderMap) -> Response {
        let entry = match self.entries.lock() {
            Ok(map) => map.get(token).cloned(),
            Err(_) => None,
        };
        let Some(entry) = entry else {
            return (StatusCode::NOT_FOUND, "Stream token expired").into_response();
        };

        let range_str = req_headers.get(header::RANGE).and_then(|v| v.to_str().ok());
        let eff_range = cap_open_range(range_str);
        let has_fb = !entry.fallback_url.is_empty() && entry.fallback_url != entry.target_url;

        let resp = match self
            .send_upstream_headers(&entry.target_url, &entry.user_agent, entry.is_hls, eff_range.as_deref())
            .await
        {
            Ok(r) if !is_bad_upstream_response(&r, entry.is_hls) => r,
            Ok(r) if has_fb => {
                let first_st = r.status();
                match self
                    .send_upstream_headers(&entry.fallback_url, &entry.user_agent, entry.is_hls, eff_range.as_deref())
                    .await
                {
                    Ok(fb_r) => {
                        if !is_bad_upstream_response(&fb_r, entry.is_hls) {
                            self.set_prefers_proxy(true);
                        } else {
                            self.record_error(format!(
                                "HTTP {} ({}) -> fallback HTTP {} ({})",
                                first_st.as_u16(),
                                host_of(&entry.target_url),
                                fb_r.status().as_u16(),
                                host_of(&entry.fallback_url)
                            ));
                        }
                        fb_r
                    }
                    Err(e) => {
                        self.record_error(format!(
                            "HTTP {} ({}) -> fallback err ({}): {e}",
                            first_st.as_u16(),
                            host_of(&entry.target_url),
                            host_of(&entry.fallback_url)
                        ));
                        return (StatusCode::BAD_GATEWAY, format!("Upstream fallback error: {e}")).into_response();
                    }
                }
            }
            Ok(r) => {
                let st = r.status();
                let ct = r
                    .headers()
                    .get(header::CONTENT_TYPE)
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("");
                self.record_error(format!(
                    "HTTP {} ({}, ct={})",
                    st.as_u16(),
                    host_of(&entry.target_url),
                    ct
                ));
                r
            }
            Err(first_err) if has_fb => {
                match self
                    .send_upstream_headers(&entry.fallback_url, &entry.user_agent, entry.is_hls, eff_range.as_deref())
                    .await
                {
                    Ok(fb_r) => {
                        if !is_bad_upstream_response(&fb_r, entry.is_hls) {
                            self.set_prefers_proxy(true);
                        } else {
                            self.record_error(format!(
                                "err ({}): {first_err} -> fallback HTTP {} ({})",
                                host_of(&entry.target_url),
                                fb_r.status().as_u16(),
                                host_of(&entry.fallback_url)
                            ));
                        }
                        fb_r
                    }
                    Err(e) => {
                        self.record_error(format!(
                            "err ({}): {first_err} -> fallback err ({}): {e}",
                            host_of(&entry.target_url),
                            host_of(&entry.fallback_url)
                        ));
                        return (StatusCode::BAD_GATEWAY, format!("Upstream fallback error: {e}")).into_response();
                    }
                }
            }
            Err(e) => {
                self.record_error(format!("err ({}): {e}", host_of(&entry.target_url)));
                return (StatusCode::BAD_GATEWAY, format!("Upstream error: {e}")).into_response();
            }
        };

        let raw_status = StatusCode::from_u16(resp.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
        let has_content_range = resp.headers().contains_key(header::CONTENT_RANGE);
        let status = normalize_range_status(range_str.is_some(), raw_status, has_content_range);
        if entry.is_hls && status.is_success() {
            let final_url = resp.url().to_string();
            let raw = match resp.text().await {
                Ok(t) => t,
                Err(e) => return (StatusCode::BAD_GATEWAY, format!("HLS read error: {e}")).into_response(),
            };
            let rewritten = self.rewrite_m3u8(&raw, &final_url, &entry.user_agent);
            let mut out = Response::new(Body::from(rewritten));
            *out.status_mut() = StatusCode::OK;
            out.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/vnd.apple.mpegurl"),
            );
            return out;
        }

        let mut out_headers = HeaderMap::new();
        let ctype = if !entry.content_type.is_empty() {
            entry.content_type.as_str()
        } else {
            resp.headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("application/octet-stream")
        };
        if let Ok(v) = HeaderValue::from_str(ctype) {
            out_headers.insert(header::CONTENT_TYPE, v);
        }
        out_headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
        if status == StatusCode::PARTIAL_CONTENT {
            if let Some(cr) = resp.headers().get(header::CONTENT_RANGE) {
                out_headers.insert(header::CONTENT_RANGE, cr.clone());
            }
        }
        let ce = resp
            .headers()
            .get(header::CONTENT_ENCODING)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.trim().to_ascii_lowercase());
        let is_identity_encoding = ce.as_deref().map(|s| s.is_empty() || s == "identity").unwrap_or(true);
        if is_identity_encoding {
            if let Some(cl) = resp.headers().get(header::CONTENT_LENGTH) {
                out_headers.insert(header::CONTENT_LENGTH, cl.clone());
            }
        }

        let body = Body::from_stream(resp.bytes_stream());
        let mut out = Response::new(body);
        *out.status_mut() = status;
        *out.headers_mut() = out_headers;
        out
    }

    fn rewrite_m3u8(&self, manifest: &str, base_url: &str, ua: &str) -> String {
        let Ok(base) = Url::parse(base_url) else {
            return manifest.to_string();
        };
        let mut out = String::with_capacity(manifest.len() + 512);
        for line in manifest.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                out.push('\n');
                continue;
            }
            if trimmed.starts_with('#') {
                if let Some(start) = trimmed.find("URI=\"") {
                    let after = &trimmed[start + 5..];
                    if let Some(end) = after.find('"') {
                        let orig = &after[..end];
                        if let Ok(abs) = base.join(orig) {
                            let is_pl = abs.as_str().contains(".m3u8");
                            let ctype = if is_pl { "application/vnd.apple.mpegurl" } else { "video/mp2t" };
                            let prox = self.register(abs.as_str(), ua, ctype, is_pl);
                            out.push_str(&trimmed[..start + 5]);
                            out.push_str(&prox);
                            out.push_str(&after[end..]);
                            out.push('\n');
                            continue;
                        }
                    }
                }
                out.push_str(line);
                out.push('\n');
            } else if let Ok(abs) = base.join(trimmed) {
                let is_pl = abs.as_str().contains(".m3u8") || abs.as_str().contains("playlist");
                let ctype = if is_pl { "application/vnd.apple.mpegurl" } else { "video/mp2t" };
                out.push_str(&self.register(abs.as_str(), ua, ctype, is_pl));
                out.push('\n');
            } else {
                out.push_str(line);
                out.push('\n');
            }
        }
        out
    }
}

pub async fn stream_handler(
    State(state): State<crate::server::AppState>,
    Path(token): Path<String>,
    headers: HeaderMap,
) -> Response {
    state.stream_proxy.handle_stream(&token, &headers).await
}

pub async fn download_stream_handler(
    State(state): State<crate::server::AppState>,
    Path(token): Path<String>,
    axum::extract::Query(q): axum::extract::Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let mut resp = state.stream_proxy.handle_stream(&token, &headers).await;
    if resp.status().is_success() || resp.status() == StatusCode::PARTIAL_CONTENT {
        let raw_name = q.get("filename").map(|s| s.as_str()).unwrap_or("ebutyou_media.mp4");
        let safe: String = raw_name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' || c == ' ' { c } else { '_' })
            .collect();
        let trimmed = safe.trim();
        let fname = if trimmed.is_empty() { "ebutyou_media.mp4" } else { trimmed };
        if let Ok(val) = HeaderValue::from_str(&format!("attachment; filename=\"{fname}\"")) {
            resp.headers_mut().insert(header::CONTENT_DISPOSITION, val);
        }
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_valid_media_head() {
        assert!(is_valid_media_head("video/mp4", b"\x00\x00\x00\x18ftypmp42\x00\x00\x00\x00"));
        assert!(is_valid_media_head("audio/webm", &[0x1A, 0x45, 0xDF, 0xA3, 0x9F, 0x42]));
        assert!(is_valid_media_head("application/vnd.apple.mpegurl", b"#EXTM3U\n#EXT-X-VERSION:3"));
        assert!(!is_valid_media_head("text/html; charset=utf-8", b"<html><body>403</body></html>"));
        assert!(!is_valid_media_head("video/mp4", b"<!DOCTYPE html><html>"));
        assert!(!is_valid_media_head("application/json", b"{\"error\":\"blocked\"}"));
        assert!(!is_valid_media_head("video/mp4", b"{\"error\":\"blocked\"}"));
        assert!(!is_valid_media_head("video/mp4", &[0x1F, 0x8B, 0x08, 0x00, 0x4A, 0x69]));
        assert!(!is_valid_media_head("video/mp4", b""));
    }

    #[test]
    fn test_normalize_range_status() {
        assert_eq!(
            normalize_range_status(true, StatusCode::OK, true),
            StatusCode::PARTIAL_CONTENT
        );
        assert_eq!(normalize_range_status(false, StatusCode::OK, true), StatusCode::OK);
        assert_eq!(normalize_range_status(true, StatusCode::OK, false), StatusCode::OK);
        assert_eq!(
            normalize_range_status(true, StatusCode::PARTIAL_CONTENT, true),
            StatusCode::PARTIAL_CONTENT
        );
    }

    #[test]
    fn test_cap_open_range() {
        assert_eq!(cap_open_range(Some("bytes=0-")).as_deref(), Some("bytes=0-2097151"));
        assert_eq!(cap_open_range(Some("bytes=1024-")).as_deref(), Some("bytes=1024-2098175"));
        assert_eq!(cap_open_range(Some("bytes=0-1023")).as_deref(), Some("bytes=0-1023"));
        assert_eq!(cap_open_range(None), None);
    }
}

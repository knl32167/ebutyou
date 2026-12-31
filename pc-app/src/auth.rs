use anyhow::{anyhow, Result};
use reqwest::header::HeaderMap;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

pub const ORIGIN_YT: &str = "https://www.youtube.com";
pub const OAUTH_SCOPE_READONLY: &str = "https://www.googleapis.com/auth/youtube.readonly";
pub const DEVICE_CODE_URL: &str = "https://oauth2.googleapis.com/device/code";
pub const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceCodeResult {
    pub device_code: String,
    pub user_code: String,
    pub verification_url: String,
    pub interval_sec: u64,
    pub expires_in_sec: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenResult {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at_epoch_sec: i64,
    pub error: String,
}

pub fn parse_cookie_input(raw: &str) -> String {
    let mut trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.len() >= 7 && trimmed[..7].eq_ignore_ascii_case("cookie:") {
        trimmed = trimmed[7..].trim();
    }

    let mut ordered_keys: Vec<String> = Vec::new();
    let mut map: HashMap<String, String> = HashMap::new();

    if trimmed.contains('\t') {
        for raw_line in trimmed.lines() {
            let mut line = raw_line.trim();
            if line.is_empty() {
                continue;
            }
            if line.starts_with('#') && !line.starts_with("#HttpOnly_") {
                continue;
            }
            if let Some(stripped) = line.strip_prefix("#HttpOnly_") {
                line = stripped;
            }
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() >= 7 {
                let domain = cols[0].to_ascii_lowercase();
                if domain.contains("youtube") || domain.contains("google") {
                    let k = cols[5].trim();
                    let v = cols[6].trim();
                    if !k.is_empty() {
                        if !map.contains_key(k) {
                            ordered_keys.push(k.to_string());
                        }
                        map.insert(k.to_string(), v.to_string());
                    }
                }
            }
        }
    } else {
        for pair in trimmed.split(';') {
            let p = pair.trim();
            if let Some((k, v)) = p.split_once('=') {
                let key = k.trim();
                let val = v.trim();
                if !key.is_empty() {
                    if !map.contains_key(key) {
                        ordered_keys.push(key.to_string());
                    }
                    map.insert(key.to_string(), val.to_string());
                }
            }
        }
    }

    ordered_keys
        .into_iter()
        .filter_map(|k| map.get(&k).map(|v| format!("{k}={v}")))
        .collect::<Vec<_>>()
        .join("; ")
}

pub fn extract_sapisid(cookie_header: &str) -> String {
    let mut fallback = String::new();
    for pair in cookie_header.split(';') {
        if let Some((k, v)) = pair.trim().split_once('=') {
            let key = k.trim();
            let val = v.trim();
            if key == "SAPISID" && !val.is_empty() {
                return val.to_string();
            }
            if (key == "__Secure-3PAPISID" || key == "__Secure-1PAPISID") && !val.is_empty() {
                fallback = val.to_string();
            }
        }
    }
    fallback
}

pub fn has_valid_cookie(raw: &str) -> bool {
    !extract_sapisid(&parse_cookie_input(raw)).is_empty()
}

pub fn build_sapisid_hash(sapisid: &str, origin: &str, epoch_sec: i64) -> String {
    if sapisid.is_empty() {
        return String::new();
    }
    let orig = if origin.is_empty() { ORIGIN_YT } else { origin };
    let input = format!("{epoch_sec} {sapisid} {orig}");
    let mut hasher = Sha1::new();
    hasher.update(input.as_bytes());
    let digest = hex::encode(hasher.finalize());
    format!("SAPISIDHASH {epoch_sec}_{digest}")
}

pub fn apply_cookie_headers(headers: &mut HeaderMap, raw_cookie: &str) {
    let norm = parse_cookie_input(raw_cookie);
    if norm.is_empty() {
        return;
    }
    if let Ok(v) = norm.parse() {
        headers.insert("Cookie", v);
    }
    let sapisid = extract_sapisid(&norm);
    if !sapisid.is_empty() {
        let epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let auth = build_sapisid_hash(&sapisid, ORIGIN_YT, epoch);
        if let Ok(v) = auth.parse() {
            headers.insert("Authorization", v);
        }
        if let Ok(v) = ORIGIN_YT.parse() {
            headers.insert("X-Origin", v);
        }
        if let Ok(v) = ORIGIN_YT.parse() {
            headers.insert("Origin", v);
        }
        if let Ok(v) = "0".parse() {
            headers.insert("X-Goog-AuthUser", v);
        }
    }
}

pub async fn request_device_code(client: &reqwest::Client, client_id: &str) -> Result<DeviceCodeResult> {
    let resp = client
        .post(DEVICE_CODE_URL)
        .form(&[("client_id", client_id.trim()), ("scope", OAUTH_SCOPE_READONLY)])
        .send()
        .await?;
    let status = resp.status();
    let j: serde_json::Value = resp.json().await?;
    if !status.is_success() || j.get("device_code").is_none() {
        let msg = j
            .get("error_description")
            .or_else(|| j.get("error"))
            .and_then(|v| v.as_str())
            .unwrap_or("OAuth device code failed");
        return Err(anyhow!("{msg}"));
    }
    Ok(DeviceCodeResult {
        device_code: j["device_code"].as_str().unwrap_or_default().to_string(),
        user_code: j["user_code"].as_str().unwrap_or_default().to_string(),
        verification_url: j
            .get("verification_url")
            .and_then(|v| v.as_str())
            .unwrap_or("https://www.google.com/device")
            .to_string(),
        interval_sec: j.get("interval").and_then(|v| v.as_u64()).unwrap_or(5).max(3),
        expires_in_sec: j.get("expires_in").and_then(|v| v.as_u64()).unwrap_or(1800),
    })
}

pub async fn poll_device_token(
    client: &reqwest::Client,
    client_id: &str,
    client_secret: &str,
    device_code: &str,
) -> Result<TokenResult> {
    let resp = client
        .post(TOKEN_URL)
        .form(&[
            ("client_id", client_id.trim()),
            ("client_secret", client_secret.trim()),
            ("device_code", device_code.trim()),
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
        ])
        .send()
        .await?;
    let j: serde_json::Value = resp.json().await?;
    if let Some(access) = j.get("access_token").and_then(|v| v.as_str()) {
        let exp_in = j.get("expires_in").and_then(|v| v.as_i64()).unwrap_or(3600);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        return Ok(TokenResult {
            access_token: access.to_string(),
            refresh_token: j
                .get("refresh_token")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
            expires_at_epoch_sec: now + exp_in,
            error: String::new(),
        });
    }
    Ok(TokenResult {
        access_token: String::new(),
        refresh_token: String::new(),
        expires_at_epoch_sec: 0,
        error: j
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("pending")
            .to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_netscape_and_sapisidhash() {
        let netscape = "# Netscape HTTP Cookie File\n\
.youtube.com\tTRUE\t/\tTRUE\t1900000000\tSAPISID\tabc123XYZ\n\
#HttpOnly_.youtube.com\tTRUE\t/\tTRUE\t1900000000\tSID\tsid_val_9\n\
.example.com\tTRUE\t/\tFALSE\t1900000000\tOTHER\tignore\n";
        let parsed = parse_cookie_input(netscape);
        assert!(parsed.contains("SAPISID=abc123XYZ"));
        assert!(parsed.contains("SID=sid_val_9"));
        assert!(!parsed.contains("OTHER="));
        assert_eq!(extract_sapisid(&parsed), "abc123XYZ");
        let h = build_sapisid_hash("abc123XYZ", ORIGIN_YT, 1_700_000_000);
        assert!(h.starts_with("SAPISIDHASH 1700000000_"));
        assert_eq!(h.len(), "SAPISIDHASH 1700000000_".len() + 40);
        assert!(has_valid_cookie("Cookie: __Secure-3PAPISID=tok777; PREF=hl=vi"));
    }
}
